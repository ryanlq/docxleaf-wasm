use std::borrow::Cow;
use std::collections::HashMap;
use std::collections::HashSet;
use std::mem;
use std::slice;

use crate::anchors;
use crate::anchors::is_anchor_name;
use crate::binding;
use crate::binding::Items;
use crate::binding::Stores;
use crate::cfb;
use crate::dates;
use crate::dates::Formatted;
use crate::dates::Moment;
use crate::error::Error;
use crate::error::ErrorKind;
use crate::flat;
use crate::html;
use crate::lists::Lists;
use crate::lists::OpenList;
use crate::lists::default_indent;
use crate::math;
use crate::model::Block;
use crate::model::Cell;
use crate::model::Comment;
use crate::model::Document;
use crate::model::ImageTarget;
use crate::model::Inline;
use crate::model::Marker;
use crate::model::Note;
use crate::model::NoteKind;
use crate::model::PageField;
use crate::model::PageFormat;
use crate::model::PageValue;
use crate::model::Paragraph;
use crate::model::Parity;
use crate::model::Reply;
use crate::model::Role;
use crate::model::Row;
use crate::model::Section;
use crate::model::SectionStart;
use crate::model::Slots;
use crate::model::Table;
use crate::model::TextStyle;
use crate::numbering::Counters;
use crate::numbering::Numbering;
use crate::numbering::left_indent;
use crate::package::Package;
use crate::package::Part;
use crate::package::PartKind;
use crate::rtf;
use crate::styles::CharacterRun;
use crate::styles::NumberingRef;
use crate::styles::ParagraphFacts;
use crate::styles::RunBase;
use crate::styles::Styles;
use crate::styles::Toggles;
use crate::styles::alignment_of;
use crate::styles::color_of;
use crate::styles::conveys_look;
use crate::styles::font_of;
use crate::styles::highlight_of;
use crate::styles::letter_spacing_of;
use crate::styles::shading_of;
use crate::styles::size_of;
use crate::styles::toggle_is_on;
use crate::styles::underline_of;
use crate::styles::vertical_align_of;
use crate::styles::vertical_of;
use crate::symbols;
use crate::xml::Child;
use crate::xml::Element;
use crate::xml::Ns;
use crate::xml::Properties;
use crate::xml::is_document_char;

use self::locate::MainBody;

mod graphics;
mod locate;

const MAX_GRID_COLUMNS: usize = 1024;
const PRIVATE_USE: std::ops::RangeInclusive<u32> = 0xE000..=0xF8FF;
const MAX_PREVIEW_LATEX: usize = 256;

pub(crate) fn read(package: &mut Package<'_>) -> Result<Document, Error> {
    read_as(package, Mode::Main)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Main,
    Chunk,
}

fn read_as(package: &mut Package<'_>, mode: Mode) -> Result<Document, Error> {
    let document = package.main_document()?;
    let theme = package
        .part_named("word/theme/theme1.xml", PartKind::Theme)
        .ok()
        .flatten()
        .map(|part| crate::styles::parse_theme(part.root()))
        .unwrap_or_default();
    let styles = package
        .related_part(PartKind::Styles)?
        .map(|part| Styles::parse(part.root(), &theme))
        .unwrap_or_default();
    let numbering = package
        .related_part(PartKind::Numbering)?
        .map(|part| Numbering::parse(part.root(), &styles))
        .unwrap_or_else(Numbering::word_default);
    let footnotes = package.related_part(PartKind::Footnotes)?;
    let endnotes = package.related_part(PartKind::Endnotes)?;
    let comments = package.related_part(PartKind::Comments)?;
    let comments_extended = package.related_part(PartKind::CommentsExtended)?;
    let even_and_odd_headers = package
        .related_part(PartKind::Settings)?
        .and_then(|part| {
            part.root()
                .child(Ns::W, "evenAndOddHeaders")
                .map(toggle_is_on)
        })
        .unwrap_or(false);
    let main = locate::locate(&document)?;
    let (running_parts, sections) = match mode {
        Mode::Main => load_sections(package, &document, &main)?,
        Mode::Chunk => (Vec::new(), Vec::new()),
    };

    let graphics = load_graphics(
        package,
        [&document]
            .into_iter()
            .chain(footnotes.as_ref())
            .chain(endnotes.as_ref())
            .chain(comments.as_ref())
            .chain(&running_parts),
    )?;

    let equations = load_equations(
        package,
        [&document]
            .into_iter()
            .chain(footnotes.as_ref())
            .chain(endnotes.as_ref())
            .chain(comments.as_ref())
            .chain(&running_parts),
    );

    let chunks = match mode {
        Mode::Main => load_chunks(package, &document)?,
        Mode::Chunk => Chunks::none(&document),
    };
    let bound = [&document]
        .into_iter()
        .chain(footnotes.as_ref())
        .chain(endnotes.as_ref())
        .chain(comments.as_ref())
        .chain(&running_parts)
        .any(|part| part.has_name("dataBinding"));
    let binding = if bound {
        load_binding(package, styles.language())?
    } else {
        None
    };
    let shown_bytes_left = package
        .bytes_read()
        .saturating_mul(SHOWN_PER_INPUT_BYTE)
        .saturating_add(SHOWN_FLOOR);
    let mut reader = Reader {
        part: &document,
        chunks,
        binding,
        shown_bytes_left,
        graphics: &graphics,
        rendered_graphics: HashSet::new(),
        equations,
        styles: &styles,
        numbering: &numbering,
        counters: Counters::default(),
        note_sources: [
            NoteSource::new(NoteKind::Footnote, footnotes.as_ref(), "footnote"),
            NoteSource::new(NoteKind::Endnote, endnotes.as_ref(), "endnote"),
        ],
        notes: Vec::new(),
        note_index: HashMap::new(),
        comment_source: CommentSource::new(comments.as_ref(), comments_extended.as_ref()),
        referenced_comments: Vec::new(),
        comment_index: HashMap::new(),
        fields: Vec::new(),
        lists: Lists::default(),
        ends_sections: mode == Mode::Main,
        drop_cap: Vec::new(),
        leading_breaks: Vec::new(),
        block_depth: 0,
        chapter: None,
        character_runs: HashMap::new(),
        plain_character_run: None,
        paragraph_runs: Default::default(),
        table_toggles: HashMap::new(),
        plain_table_toggles: None,
        table_styles: Vec::new(),
        paragraph_facts: HashMap::new(),
    };
    let mut blocks = reader.blocks(main.elements.iter().copied());
    if mode == Mode::Main {
        blocks = break_sections(blocks, &sections);
    }
    reader.ends_sections = false;
    let mut running: Vec<Vec<Block>> = running_parts
        .iter()
        .map(|part| reader.isolated_blocks(part, part.root()))
        .collect();
    let (mut comments, map) = reader.finish_comments();
    let mut notes = reader.notes;
    if !map.is_empty() {
        remap_comment_references(&mut blocks, &map);
        for note in &mut notes {
            remap_comment_references(&mut note.blocks, &map);
        }
        for blocks in &mut running {
            remap_comment_references(blocks, &map);
        }
        for comment in &mut comments {
            remap_comment_references(&mut comment.blocks, &map);
            for reply in &mut comment.replies {
                remap_comment_references(&mut reply.blocks, &map);
            }
        }
    }
    let mut document = Document {
        blocks,
        notes,
        comments,
        running,
        sections,
        even_and_odd_headers,
        pictures: Vec::new(),
    };
    if mode == Mode::Main {
        anchors::resolve(&mut document);
    }
    Ok(document)
}

fn load_graphics<'p>(
    package: &mut Package<'_>,
    parts: impl Iterator<Item = &'p Part>,
) -> Result<HashMap<String, Part>, Error> {
    let mut loaded: HashMap<String, Part> = HashMap::new();
    for part in parts {
        for kind in [PartKind::DiagramData, PartKind::Chart] {
            for name in part.related_part_names(kind) {
                if loaded.contains_key(&name) {
                    continue;
                }
                if let Some(graphic) = package.part_named(&name, kind)? {
                    loaded.insert(name, graphic);
                }
            }
        }
    }
    Ok(loaded)
}

fn load_equations<'p>(
    package: &mut Package<'_>,
    parts: impl Iterator<Item = &'p Part>,
) -> Equations {
    let max_depth = package.limits().max_depth;
    let mut read = HashMap::new();
    let mut previews = HashMap::new();
    for part in parts {
        if !part.has_name("OLEObject") {
            continue;
        }
        let mut objects = Vec::new();
        collect_ole_objects(part.root(), &mut objects);
        for (holder, object) in objects {
            let Some(name) = equation_part(part, object) else {
                continue;
            };
            if !read.contains_key(&name) {
                let latex = package
                    .part_bytes(&name)
                    .ok()
                    .flatten()
                    .and_then(|bytes| cfb::stream(&bytes, "Equation Native", bytes.len()))
                    .and_then(|native| math::equation(&native, max_depth));
                read.insert(name.clone(), latex);
            }
            let Some(Some(latex)) = read.get(&name) else {
                continue;
            };
            if latex.len() > MAX_PREVIEW_LATEX {
                continue;
            }
            for preview in vml_images(part, holder) {
                if let Inline::Image {
                    target: Some(ImageTarget::Part(image)),
                    ..
                } = preview
                {
                    let preview = previews.entry(image).or_insert_with(|| Some(latex.clone()));
                    if preview.as_ref() != Some(latex) {
                        *preview = None;
                    }
                }
            }
        }
    }
    Equations {
        objects: read
            .into_iter()
            .filter_map(|(name, latex)| Some((name, latex?)))
            .collect(),
        previews: previews
            .into_iter()
            .filter_map(|(image, latex)| Some((image, latex?)))
            .collect(),
    }
}

fn collect_ole_objects<'e>(element: Element<'e>, objects: &mut Vec<(Element<'e>, Element<'e>)>) {
    for child in element.elements() {
        if child.is(Ns::Office, "OLEObject") {
            objects.push((element, child));
        } else {
            collect_ole_objects(child, objects);
        }
    }
}

fn equation_part(part: &Part, object: Element<'_>) -> Option<String> {
    object
        .attribute(Ns::None, "ProgID")
        .filter(|program| program.trim().starts_with("Equation."))?;
    part.embedding(object.attribute(Ns::R, "id")?)
}

struct Equations {
    objects: HashMap<String, String>,
    previews: HashMap<String, String>,
}

#[derive(Default)]
struct ParagraphRuns {
    plain: Option<RunBase>,
    by_id: HashMap<String, RunBase>,
}

#[derive(Default)]
struct Chunk {
    blocks: Vec<Block>,
    notes: Vec<Note>,
}

struct Chunks<'e> {
    part: &'e Part,
    names: HashMap<String, String>,
    loaded: HashMap<String, Chunk>,
}

impl<'e> Chunks<'e> {
    fn none(part: &'e Part) -> Self {
        Self {
            part,
            names: HashMap::new(),
            loaded: HashMap::new(),
        }
    }

    fn take(&mut self, part: &Part, id: &str) -> Chunk {
        if !std::ptr::eq(self.part, part) {
            return Chunk::default();
        }
        self.names
            .get(id)
            .and_then(|name| self.loaded.remove(name))
            .unwrap_or_default()
    }
}

const SHOWN_PER_INPUT_BYTE: u64 = 4;
const SHOWN_FLOOR: u64 = 1024 * 1024;

struct Binding {
    stores: Stores,
    bound: Option<Option<Vec<String>>>,
    repeating: usize,
    language: Option<String>,
}

enum Scope {
    Unbound,
    Bound { outer: Option<Option<Vec<String>>> },
}

fn load_binding(
    package: &mut Package<'_>,
    language: Option<&str>,
) -> Result<Option<Box<Binding>>, Error> {
    let mut stores = Stores::default();
    let limits = package.limits().clone();
    for (id, name) in package.data_store_parts() {
        let Ok(Some(bytes)) = package.part_bytes(&name) else {
            continue;
        };
        let id = match id {
            Some(id) => Some(id.to_string()),
            None => match package.data_store_properties(&name) {
                Some(properties) => match package.part_bytes(&properties) {
                    Ok(Some(properties)) => {
                        Stores::item_id(&properties, &limits, package.budget())?
                    }
                    _ => None,
                },
                None => None,
            },
        };
        let id = id.unwrap_or_else(|| format!("part:{name}"));
        stores.add(&id, &bytes, &limits, package.budget())?;
    }
    if stores.is_empty() {
        return Ok(None);
    }
    Ok(Some(Box::new(Binding {
        stores,
        bound: None,
        repeating: 0,
        language: language.map(str::to_string),
    })))
}

fn load_chunks<'e>(package: &mut Package<'_>, document: &'e Part) -> Result<Chunks<'e>, Error> {
    let mut chunks = Chunks::none(document);
    for (id, name) in document.alt_chunks() {
        if !chunks.loaded.contains_key(&name)
            && let Ok(Some(bytes)) = package.part_bytes(&name)
        {
            let content_type = package
                .content_type(&name)
                .ok()
                .flatten()
                .unwrap_or_default();
            let chunk = match nested_document(package, &bytes)? {
                Some(document) => Chunk {
                    blocks: document.blocks,
                    notes: document.notes,
                },
                None if rtf::is_rtf(&bytes) => {
                    let read = rtf::read(&bytes, package.limits());
                    Chunk {
                        blocks: read.blocks,
                        notes: read.notes,
                    }
                }
                None => Chunk {
                    blocks: html::read_chunk(&bytes, &content_type, package.limits()),
                    notes: Vec::new(),
                },
            };
            chunks.loaded.insert(name.clone(), chunk);
        }
        chunks.names.insert(id, name);
    }
    Ok(chunks)
}

fn nested_document(package: &mut Package<'_>, bytes: &[u8]) -> Result<Option<Document>, Error> {
    let limits = package.nested_limits();
    let mut nested = if bytes.starts_with(b"PK") {
        Package::open(bytes, &limits)
    } else if flat::is_package(bytes) {
        match flat::parts(bytes, &limits) {
            Some(parts) => Package::from_parts(parts, &limits),
            None => return Ok(None),
        }
    } else {
        return Ok(None);
    };
    let read = match &mut nested {
        Ok(nested) => read_as(nested, Mode::Chunk),
        Err(error) => Err(error.clone()),
    };
    if let Ok(nested) = &nested {
        package.absorb(nested)?;
    }
    match read {
        Ok(mut document) => {
            rebase(&mut document.blocks, 0);
            for note in &mut document.notes {
                rebase(&mut note.blocks, 0);
            }
            Ok(Some(document))
        }
        Err(error) if error.kind() == ErrorKind::LimitExceeded => Err(error),
        Err(_) => Ok(None),
    }
}

fn rebase(blocks: &mut [Block], notes: usize) {
    for block in blocks {
        match block {
            Block::Paragraph(paragraph) => rebase_inlines(&mut paragraph.inlines, notes),
            Block::Table(table) => {
                for cell in table.rows.iter_mut().flat_map(|row| &mut row.cells) {
                    rebase(&mut cell.blocks, notes);
                }
            }
            Block::PageBreak
            | Block::ManualPageBreak
            | Block::ParityBreak(_)
            | Block::SectionEnd
            | Block::Chapter { .. }
            | Block::Math(_) => {}
        }
    }
}

fn rebase_inlines(inlines: &mut Vec<Inline>, notes: usize) {
    inlines.retain_mut(|inline| match inline {
        Inline::CommentRef(_) => false,
        Inline::NoteRef(index) => {
            *index = index.saturating_add(notes);
            true
        }
        Inline::Image { target, .. } => {
            if matches!(target, Some(ImageTarget::Part(_))) {
                *target = None;
            }
            true
        }
        Inline::Link { inlines, .. } => {
            rebase_inlines(inlines, notes);
            true
        }
        _ => true,
    });
}

fn load_sections(
    package: &mut Package<'_>,
    document: &Part,
    main: &MainBody<'_>,
) -> Result<(Vec<Part>, Vec<Section>), Error> {
    let mut properties = Vec::new();
    section_properties(main.elements.iter().copied(), &mut properties);
    properties.extend(main.section);
    let mut indices: HashMap<String, usize> = HashMap::new();
    let mut parts: Vec<Part> = Vec::new();
    let mut sections: Vec<Section> = Vec::new();
    for section_properties in properties {
        let page_numbering = section_properties.child(Ns::W, "pgNumType");
        let mut section = Section {
            title_page: section_properties
                .child(Ns::W, "titlePg")
                .is_some_and(toggle_is_on),
            number_format: page_numbering
                .and_then(|numbering| numbering.attribute(Ns::W, "fmt"))
                .map(|format| format.trim().to_string())
                .filter(|format| !format.is_empty()),
            number_start: page_numbering
                .and_then(|numbering| numbering.attribute(Ns::W, "start"))
                .and_then(|start| start.trim().parse().ok()),
            start: section_start(section_properties),
            chapter_level: page_numbering
                .and_then(|numbering| numbering.attribute(Ns::W, "chapStyle"))
                .and_then(|level| level.trim().parse::<u8>().ok())
                .filter(|level| (1..=6).contains(level)),
            chapter_separator: page_numbering
                .and_then(|numbering| numbering.attribute(Ns::W, "chapSep"))
                .and_then(|separator| match separator.trim() {
                    "period" => Some('.'),
                    "colon" => Some(':'),
                    "emDash" => Some('\u{2014}'),
                    "enDash" => Some('\u{2013}'),
                    _ => None,
                }),
            page_width: section_properties
                .child(Ns::W, "pgSz")
                .and_then(|size| size.attribute(Ns::W, "w"))
                .and_then(|value| value.trim().parse::<u32>().ok())
                .filter(|width| *width > 0),
            page_height: section_properties
                .child(Ns::W, "pgSz")
                .and_then(|size| size.attribute(Ns::W, "h"))
                .and_then(|value| value.trim().parse::<u32>().ok())
                .filter(|height| *height > 0),
            orientation: section_properties
                .child(Ns::W, "pgSz")
                .and_then(|size| size.attribute(Ns::W, "orient"))
                .and_then(|orient| match orient.trim() {
                    "landscape" => Some(crate::model::Orientation::Landscape),
                    _ => None,
                }),
            ..Section::default()
        };
        let margins = |name: &str| {
            section_properties
                .child(Ns::W, "pgMar")
                .and_then(|margin| margin.attribute(Ns::W, name))
                .and_then(|value| value.trim().parse::<u32>().ok())
                .filter(|margin| *margin > 0)
        };
        section.margin_top = margins("top");
        section.margin_bottom = margins("bottom");
        section.margin_left = margins("left");
        section.margin_right = margins("right");
        for reference in section_properties.elements() {
            let (slots, kind) = match (reference.ns(), reference.name()) {
                (Ns::W, "headerReference") => (&mut section.headers, PartKind::Header),
                (Ns::W, "footerReference") => (&mut section.footers, PartKind::Footer),
                _ => continue,
            };
            let slot = match reference.attribute(Ns::W, "type") {
                None | Some("default") => &mut slots.default,
                Some("first") => &mut slots.first,
                Some("even") => &mut slots.even,
                Some(_) => continue,
            };
            if slot.is_some() {
                continue;
            }
            let Some(id) = reference.attribute(Ns::R, "id") else {
                continue;
            };
            let Some(name) = document.part_name(id, kind) else {
                continue;
            };
            let index = match indices.get(&name) {
                Some(index) => *index,
                None => {
                    let Some(part) = package.part_named(&name, kind)? else {
                        continue;
                    };
                    let index = parts.len();
                    indices.insert(name, index);
                    parts.push(part);
                    index
                }
            };
            *slot = Some(index);
        }
        if let Some(previous) = sections.last().cloned() {
            section.headers = inherit(section.headers, previous.headers);
            section.footers = inherit(section.footers, previous.footers);
        }
        sections.push(section);
    }
    Ok((parts, sections))
}

fn inherit(slots: Slots, previous: Slots) -> Slots {
    Slots {
        default: slots.default.or(previous.default),
        first: slots.first.or(previous.first),
        even: slots.even.or(previous.even),
    }
}

fn section_properties<'e>(
    elements: impl Iterator<Item = Element<'e>>,
    found: &mut Vec<Element<'e>>,
) {
    for element in elements {
        if element.ns() != Ns::W {
            continue;
        }
        match element.name() {
            "p" => found.extend(element.properties("pPr").child("sectPr")),
            "sdt" => {
                for content in element.children_named(Ns::W, "sdtContent") {
                    section_properties(content.elements(), found);
                }
            }
            "customXml" | "ins" | "moveTo" | "smartTag" => {
                section_properties(element.elements(), found);
            }
            _ => {}
        }
    }
}

fn remap_comment_references(blocks: &mut [Block], map: &[Option<usize>]) {
    for block in blocks {
        match block {
            Block::Paragraph(paragraph) => remap_inlines(&mut paragraph.inlines, map),
            Block::Table(table) => {
                for cell in table.rows.iter_mut().flat_map(|row| &mut row.cells) {
                    remap_comment_references(&mut cell.blocks, map);
                }
            }
            Block::PageBreak
            | Block::ManualPageBreak
            | Block::ParityBreak(_)
            | Block::SectionEnd
            | Block::Chapter { .. }
            | Block::Math(_) => {}
        }
    }
}

fn remap_inlines(inlines: &mut Vec<Inline>, map: &[Option<usize>]) {
    inlines.retain_mut(|inline| match inline {
        Inline::CommentRef(index) => match map.get(*index).copied().flatten() {
            Some(number) => {
                *index = number;
                true
            }
            None => false,
        },
        Inline::Link { inlines, .. } => {
            remap_inlines(inlines, map);
            true
        }
        _ => true,
    });
}

struct NoteSource<'e> {
    kind: NoteKind,
    part: Option<&'e Part>,
    by_id: HashMap<&'e str, Element<'e>>,
}

impl<'e> NoteSource<'e> {
    fn new(kind: NoteKind, part: Option<&'e Part>, name: &str) -> Self {
        let mut by_id = HashMap::new();
        for note in part
            .into_iter()
            .flat_map(|part| part.root().elements())
            .filter(|element| element.is(Ns::W, name))
        {
            if let Some(id) = note.attribute(Ns::W, "id") {
                by_id.entry(id.trim()).or_insert(note);
            }
        }
        Self { kind, part, by_id }
    }

    fn find(&self, id: &str) -> Option<(&'e Part, Element<'e>)> {
        Some((self.part?, self.by_id.get(id).copied()?))
    }
}

struct CommentEntry<'e> {
    element: Element<'e>,
    order: usize,
    author: String,
    parent: Option<String>,
    resolved: bool,
}

struct CommentSource<'e> {
    part: Option<&'e Part>,
    entries: HashMap<String, CommentEntry<'e>>,
}

impl<'e> CommentSource<'e> {
    fn new(part: Option<&'e Part>, extended: Option<&Part>) -> Self {
        let mut extra: HashMap<&str, (Option<&str>, bool)> = HashMap::new();
        for entry in extended
            .into_iter()
            .flat_map(|part| part.root().elements())
            .filter(|element| element.is(Ns::W15, "commentEx"))
        {
            if let Some(para_id) = entry.attribute(Ns::W15, "paraId") {
                let resolved = matches!(entry.attribute(Ns::W15, "done"), Some("1" | "true"));
                extra
                    .entry(para_id)
                    .or_insert((entry.attribute(Ns::W15, "paraIdParent"), resolved));
            }
        }
        let mut found: Vec<(&str, Element<'e>, Option<&str>)> = Vec::new();
        for comment in part
            .into_iter()
            .flat_map(|part| part.root().elements())
            .filter(|element| element.is(Ns::W, "comment"))
        {
            if let Some(id) = comment.attribute(Ns::W, "id") {
                let para_id = comment
                    .elements()
                    .filter(|element| element.is(Ns::W, "p"))
                    .last()
                    .and_then(|last| last.attribute(Ns::W14, "paraId"));
                found.push((id.trim(), comment, para_id));
            }
        }
        let mut id_of_para: HashMap<&str, &str> = HashMap::new();
        for (id, _, para_id) in &found {
            if let Some(para_id) = para_id {
                id_of_para.entry(para_id).or_insert(id);
            }
        }
        let mut entries = HashMap::new();
        for (order, (id, element, para_id)) in found.iter().enumerate() {
            let (parent, resolved) = para_id.and_then(|para_id| extra.get(para_id)).map_or(
                (None, false),
                |(parent, resolved)| {
                    (
                        parent
                            .and_then(|parent| id_of_para.get(parent))
                            .filter(|parent| *parent != id)
                            .map(|parent| (*parent).to_string()),
                        *resolved,
                    )
                },
            );
            entries
                .entry((*id).to_string())
                .or_insert_with(|| CommentEntry {
                    element: *element,
                    order,
                    author: element
                        .attribute(Ns::W, "author")
                        .unwrap_or_default()
                        .to_string(),
                    parent,
                    resolved,
                });
        }
        Self { part, entries }
    }
}

fn topmost_referenced<'a>(
    id: &'a str,
    entries: &'a HashMap<String, CommentEntry<'_>>,
    referenced: &HashMap<String, usize>,
    tops: &mut HashMap<&'a str, Option<usize>>,
) -> Option<usize> {
    let mut path: Vec<&'a str> = Vec::new();
    let mut on_path: HashSet<&'a str> = HashSet::new();
    let mut above = None;
    let mut current = Some(id);
    while let Some(id) = current {
        if let Some(known) = tops.get(id) {
            above = *known;
            break;
        }
        if !on_path.insert(id) {
            break;
        }
        path.push(id);
        current = entries.get(id).and_then(|entry| entry.parent.as_deref());
    }
    for id in path.into_iter().rev() {
        above = above.or_else(|| referenced.get(id).copied());
        tops.insert(id, above);
    }
    above
}

struct ReferencedComment {
    id: String,
    blocks: Vec<Block>,
}

struct Reader<'r, 'e> {
    part: &'e Part,
    chunks: Chunks<'e>,
    binding: Option<Box<Binding>>,
    shown_bytes_left: u64,
    graphics: &'e HashMap<String, Part>,
    rendered_graphics: HashSet<String>,
    equations: Equations,
    styles: &'r Styles,
    numbering: &'r Numbering,
    counters: Counters,
    note_sources: [NoteSource<'e>; 2],
    notes: Vec<Note>,
    note_index: HashMap<(NoteKind, String), usize>,
    comment_source: CommentSource<'e>,
    referenced_comments: Vec<ReferencedComment>,
    comment_index: HashMap<String, usize>,
    fields: Vec<Field>,
    lists: Lists,
    ends_sections: bool,
    drop_cap: Vec<Inline>,
    leading_breaks: Vec<LeadingBreak<'e>>,
    block_depth: usize,
    chapter: Option<(u8, String)>,
    character_runs: HashMap<String, CharacterRun>,
    plain_character_run: Option<CharacterRun>,
    paragraph_runs: [ParagraphRuns; 2],
    table_toggles: HashMap<String, Toggles>,
    plain_table_toggles: Option<Toggles>,
    table_styles: Vec<Toggles>,
    paragraph_facts: HashMap<String, ParagraphFacts>,
}

struct LeadingBreak<'e> {
    element: Element<'e>,
    depth: usize,
}

struct Field {
    instruction: String,
    in_result: bool,
    pieces: Vec<Piece>,
    form: Option<(String, TextStyle)>,
}

enum Piece {
    Inline(Inline),
    Break(Break),
}

#[derive(Clone, Copy)]
enum Break {
    Manual,
    Rendered,
    Paragraph,
}

impl Break {
    fn block(self) -> Option<Block> {
        match self {
            Break::Manual => Some(Block::ManualPageBreak),
            Break::Rendered => Some(Block::PageBreak),
            Break::Paragraph => None,
        }
    }
}

#[derive(Default)]
struct Content {
    pieces: Vec<Piece>,
    floating: Vec<Block>,
}

impl Content {
    fn push(&mut self, fields: &mut [Field], piece: Piece) {
        match fields.last_mut() {
            Some(field) if !field.in_result => {}
            Some(field) => field.pieces.push(piece),
            None => self.pieces.push(piece),
        }
    }

    fn text(&mut self, fields: &mut [Field], text: String, style: TextStyle) {
        if text.is_empty() {
            return;
        }
        let text = if style.caps {
            text.to_uppercase()
        } else {
            text
        };
        let style = TextStyle {
            caps: false,
            small_caps: style.small_caps && !style.caps,
            ..style
        };
        self.push(fields, Piece::Inline(Inline::Text { text, style }));
    }
}

impl<'e> Reader<'_, 'e> {
    fn blocks(&mut self, elements: impl Iterator<Item = Element<'e>>) -> Vec<Block> {
        let outer_drop_cap = mem::take(&mut self.drop_cap);
        self.block_depth += 1;
        let mut blocks = Vec::new();
        for element in elements {
            self.collect_block(element, &mut blocks);
        }
        self.flush_drop_cap(&mut blocks);
        self.drop_cap = outer_drop_cap;
        let depth = self.block_depth;
        self.leading_breaks.retain(|pending| pending.depth < depth);
        self.block_depth -= 1;
        blocks
    }

    fn flush_drop_cap(&mut self, blocks: &mut Vec<Block>) {
        if !self.drop_cap.is_empty() {
            blocks.push(Block::Paragraph(Paragraph {
                role: Role::Body,
                inlines: mem::take(&mut self.drop_cap),
                ..Default::default()
            }));
        }
    }

    fn collect_blocks(&mut self, container: Element<'e>, blocks: &mut Vec<Block>) {
        for element in container.elements() {
            self.collect_block(element, blocks);
        }
    }

    fn collect_block(&mut self, element: Element<'e>, blocks: &mut Vec<Block>) {
        if element.is(Ns::Math, "oMathPara") || element.is(Ns::Math, "oMath") {
            let latex = math::display(element);
            if !latex.is_empty() {
                blocks.push(Block::Math(latex));
            }
            return;
        }
        if element.ns() != Ns::W {
            return;
        }
        match element.name() {
            "p" => self.paragraph(element, blocks),
            "tbl" => {
                self.flush_drop_cap(blocks);
                self.lists.close();
                let mut lead = Content::default();
                let base = self.paragraph_run(None, &Role::Body);
                self.lead_with_breaks(&base, &mut lead);
                for piece in lead.pieces {
                    if let Piece::Break(kind) = piece {
                        blocks.extend(kind.block());
                    }
                }
                let anchors = table_anchors(element);
                if !anchors.is_empty() {
                    blocks.push(anchor_paragraph(anchors));
                }
                blocks.push(Block::Table(self.table(element)));
            }
            "br" => self.leading_breaks.push(LeadingBreak {
                element,
                depth: self.block_depth,
            }),
            "bookmarkStart" => {
                if let Some(anchor) = anchor_of(element) {
                    blocks.push(anchor_paragraph(vec![anchor]));
                }
            }
            "sdt" => {
                let unshown = self.control(element, true, |reader, content| {
                    reader.collect_blocks(content, blocks)
                });
                if let Some(lines) = unshown {
                    let mut inlines = Vec::new();
                    push_lines(&mut inlines, lines, TextStyle::default());
                    blocks.push(Block::Paragraph(Paragraph {
                        role: Role::Body,
                        inlines,
                        ..Default::default()
                    }));
                }
            }
            "altChunk" => {
                if let Some(id) = element.attribute(Ns::R, "id") {
                    let Chunk {
                        blocks: mut chunk,
                        notes,
                    } = self.chunks.take(self.part, id.trim());
                    if !chunk.is_empty() {
                        self.flush_drop_cap(blocks);
                        self.lists.close();
                        if !notes.is_empty() {
                            let offset = self.notes.len();
                            rebase(&mut chunk, offset);
                            for mut note in notes {
                                rebase(&mut note.blocks, offset);
                                self.notes.push(note);
                            }
                        }
                        blocks.extend(chunk);
                    }
                }
            }
            "customXml" | "ins" | "moveTo" | "smartTag" => {
                self.collect_blocks(element, blocks);
            }
            _ => {}
        }
    }

    fn lead_with_breaks(&mut self, base: &RunBase, content: &mut Content) {
        for pending in mem::take(&mut self.leading_breaks) {
            self.run_part(
                pending.element,
                base.apply(&CharacterRun::default()),
                None,
                content,
            );
        }
    }

    fn paragraph(&mut self, paragraph: Element<'e>, blocks: &mut Vec<Block>) {
        let properties = paragraph.properties("pPr");
        let drop_cap = is_drop_cap(&properties);
        let role = if drop_cap {
            Role::Body
        } else {
            self.role(&properties)
        };
        let format = self.paragraph_format(&properties);
        if properties
            .child("pageBreakBefore")
            .is_some_and(toggle_is_on)
        {
            blocks.push(Block::PageBreak);
        }

        let mut content = Content::default();
        let base = self.paragraph_run(paragraph_style_id(&properties), &role);
        self.lead_with_breaks(&base, &mut content);
        self.inlines(paragraph, base, &mut content);
        self.flush_fields(&mut content);
        if drop_cap {
            for piece in content.pieces {
                match piece {
                    Piece::Inline(inline) => self.drop_cap.push(inline),
                    Piece::Break(kind) => blocks.extend(kind.block()),
                }
            }
        } else {
            let has_content = content.pieces.iter().any(
                |piece| matches!(piece, Piece::Inline(inline) if has_text(slice::from_ref(inline))),
            );
            if has_content && !self.drop_cap.is_empty() {
                let cap = mem::take(&mut self.drop_cap);
                content
                    .pieces
                    .splice(0..0, cap.into_iter().map(Piece::Inline));
            }
            if has_content {
                self.lists.end(&role);
            } else {
                self.lists.skip();
            }
            let chapter = self.chapter.take().filter(|_| self.ends_sections);
            split_at_page_breaks(role, chapter, content.pieces, blocks, &format);
        }
        blocks.extend(content.floating);

        if self.ends_sections && properties.child("sectPr").is_some() {
            blocks.push(Block::SectionEnd);
        }
    }

    fn role(&mut self, properties: &Properties<'_>) -> Role {
        self.chapter = None;
        let style = paragraph_style_id(properties)
            .map(|id| self.paragraph_facts(id))
            .unwrap_or_default();
        let direct_heading = properties
            .child("outlineLvl")
            .and_then(|level| level.attribute(Ns::W, "val"))
            .and_then(|level| level.trim().parse::<u8>().ok())
            .map(|level| {
                (level < 9).then(|| Role::Heading {
                    level: level.saturating_add(1).min(6),
                    label: None,
                })
            });
        let heading = direct_heading.unwrap_or(style.heading);
        let plain = if style.code {
            Role::Code
        } else if style.quote {
            Role::Quote
        } else {
            Role::Body
        };
        let numbering = direct_numbering(properties, style.numbering)
            .map(|reference| self.numbering.instance(reference));
        let marker = numbering.and_then(|reference| {
            self.counters
                .next(self.numbering, &reference.num_id, reference.level)
                .map(|marker| (reference, marker))
        });
        let numbered = match (&heading, marker) {
            (None, Some((reference, marker))) => {
                let indent = properties
                    .child("ind")
                    .and_then(left_indent)
                    .or_else(|| self.numbering.indent(&reference.num_id, reference.level))
                    .unwrap_or_else(|| default_indent(reference.level));
                let list = self
                    .numbering
                    .list_of(&reference.num_id)
                    .unwrap_or(reference.num_id.as_str())
                    .to_string();
                Some((
                    marker,
                    OpenList {
                        indent,
                        list,
                        level: reference.level,
                    },
                ))
            }
            (Some(Role::Heading { level, .. }), Some((reference, marker))) => {
                self.chapter = chapter_label(&marker).map(|label| (*level, label));
                Some((
                    marker,
                    OpenList {
                        indent: 0,
                        list: reference.num_id,
                        level: reference.level,
                    },
                ))
            }
            _ => None,
        };
        let indent = properties
            .child("ind")
            .and_then(left_indent)
            .or(style.indent)
            .unwrap_or(0);
        self.lists.role(heading, plain, numbered, indent)
    }

    fn inlines(&mut self, parent: Element<'e>, style: RunBase, content: &mut Content) {
        for element in parent.elements() {
            match (element.ns(), element.name()) {
                (Ns::W, "r") => self.run(element, style.clone(), content),
                (Ns::W, "p") => {
                    self.inlines(element, style.clone(), content);
                    content.push(&mut self.fields, Piece::Break(Break::Paragraph));
                }
                (Ns::W, "hyperlink") => self.hyperlink(element, style.clone(), content),
                (Ns::W, "fldSimple") => self.simple_field(element, style.clone(), content),
                (Ns::W, "sdt") => {
                    let unshown = self.control(element, true, |reader, inner| {
                        reader.inlines(inner, style.clone(), content);
                    });
                    if let Some(lines) = unshown {
                        self.show_lines(lines, style.style.clone(), content);
                    }
                }
                (Ns::W, "ins" | "moveTo" | "smartTag" | "customXml" | "dir" | "bdo") => {
                    self.inlines(element, style.clone(), content);
                }
                (Ns::W, "bookmarkStart") => {
                    if let Some(anchor) = anchor_of(element) {
                        content.push(&mut self.fields, Piece::Inline(anchor));
                    }
                }
                _ => self.run_part(
                    element,
                    style.apply(&CharacterRun::default()),
                    None,
                    content,
                ),
            }
        }
    }

    fn equation(&mut self, element: Element<'_>, content: &mut Content) {
        let display = element.is(Ns::Math, "oMathPara");
        let latex = if display {
            math::display(element)
        } else {
            math::inline(element)
        };
        if !latex.is_empty() {
            content.push(
                &mut self.fields,
                Piece::Inline(Inline::Math { latex, display }),
            );
        }
    }

    fn run(&mut self, run: Element<'e>, inherited: RunBase, content: &mut Content) {
        let properties = run.properties("rPr");
        let id = properties
            .child("rStyle")
            .and_then(|style| style.attribute(Ns::W, "val"));
        let character = self.character_run(id);
        let hidden = properties
            .child("vanish")
            .map_or_else(|| inherited.hides(&character), toggle_is_on);
        if hidden {
            return;
        }
        let style = self.run_style(&properties, &inherited, &character);
        if let Some(bound) = self
            .binding
            .as_deref_mut()
            .and_then(|binding| binding.bound.as_mut())
        {
            if let Some(lines) = bound.take() {
                self.show_lines(lines, style, content);
            }
            return;
        }
        let symbol_font = symbol_font_of(&properties);
        for element in run.elements() {
            self.run_part(element, style.clone(), symbol_font.as_deref(), content);
        }
    }

    fn text_part(
        &mut self,
        element: Element<'e>,
        style: TextStyle,
        symbol_font: Option<&str>,
        content: &mut Content,
    ) {
        for child in element.children() {
            match child {
                Child::Text(chunk) => {
                    let text = match symbol_font {
                        Some(font) => symbols::convert_text(font, chunk),
                        None => symbols::without_private_use(chunk.to_string()),
                    };
                    content.text(&mut self.fields, text, style.clone());
                }
                Child::Element(inner) if inner.is(Ns::W, "t") => {
                    self.text_part(inner, style.clone(), symbol_font, content);
                }
                Child::Element(inner) if inner.is(Ns::W, "br") => {
                    self.run_part(inner, style.clone(), symbol_font, content);
                }
                Child::Element(_) => {}
            }
        }
    }

    fn run_part(
        &mut self,
        element: Element<'e>,
        style: TextStyle,
        symbol_font: Option<&str>,
        content: &mut Content,
    ) {
        if element.is(Ns::W, "t") {
            self.text_part(element, style, symbol_font, content);
            return;
        }
        if let Some(text) = character_text(element, symbol_font) {
            content.text(&mut self.fields, text, style);
            return;
        }
        match (element.ns(), element.name()) {
            (Ns::W, "br") => match element.attribute(Ns::W, "type") {
                Some("page") => content.push(&mut self.fields, Piece::Break(Break::Manual)),
                Some("column") => content.text(&mut self.fields, " ".to_string(), style),
                _ => content.push(&mut self.fields, Piece::Inline(Inline::LineBreak)),
            },
            (Ns::W, "cr") => content.push(&mut self.fields, Piece::Inline(Inline::LineBreak)),
            (Ns::W, "ruby") => {
                let part_text =
                    |name: &str| element.child(Ns::W, name).map(run_text).unwrap_or_default();
                let (base, reading) = (part_text("rubyBase"), part_text("rt"));
                if reading.trim().is_empty() {
                    content.text(&mut self.fields, base, style);
                } else if !base.is_empty() {
                    content.push(
                        &mut self.fields,
                        Piece::Inline(Inline::Ruby { base, reading }),
                    );
                }
            }
            (Ns::W, "lastRenderedPageBreak") => {
                content.push(&mut self.fields, Piece::Break(Break::Rendered));
            }
            (Ns::W, "footnoteReference") => {
                self.note_reference(NoteKind::Footnote, element, content)
            }
            (Ns::W, "endnoteReference") => self.note_reference(NoteKind::Endnote, element, content),
            (Ns::W, "commentReference") => self.comment_reference(element, content),
            (Ns::W, "fldChar") => self.field_char(element, style, content),
            (Ns::W, "instrText") => match self.fields.last_mut() {
                None => self.text_part(element, style.clone(), symbol_font, content),
                Some(field) if !field.in_result => field.instruction.push_str(&element.text()),
                Some(_) => {}
            },
            (Ns::W, "drawing" | "pict" | "object") => self.picture(element, content),
            (Ns::Math, "oMath" | "oMathPara") => self.equation(element, content),
            _ => {}
        }
    }

    fn paragraph_run(&mut self, id: Option<&str>, role: &Role) -> RunBase {
        let base = self.plain_paragraph_run(id, role);
        match self.table_styles.last() {
            Some(table) => base.in_table(*table),
            None => base,
        }
    }

    /// The paragraph format: the style chain's format with the direct `w:pPr` format on top.
    fn paragraph_format(&mut self, properties: &Properties<'_>) -> crate::styles::ParagraphFormat {
        let style = match paragraph_style_id(properties) {
            Some(id) => self.paragraph_facts(id).format,
            None => self.styles.default_paragraph_format(),
        };
        crate::styles::paragraph_format_of(properties).under(&style)
    }

    fn plain_paragraph_run(&mut self, id: Option<&str>, role: &Role) -> RunBase {
        let styles = self.styles;
        let slot = usize::from(conveys_look(role));
        let Some(runs) = self.paragraph_runs.get_mut(slot) else {
            return styles.paragraph_run(id, role);
        };
        match id {
            Some(id) => {
                if let Some(cached) = runs.by_id.get(id) {
                    return cached.clone();
                }
                let resolved = styles.paragraph_run(Some(id), role);
                runs.by_id.insert(id.to_string(), resolved.clone());
                resolved
            }
            None => (*runs
                .plain
                .get_or_insert_with(|| styles.paragraph_run(None, role)))
            .clone(),
        }
    }

    fn table_toggles_of(&mut self, id: Option<&str>) -> Toggles {
        let styles = self.styles;
        match id {
            Some(id) => {
                if let Some(cached) = self.table_toggles.get(id) {
                    return *cached;
                }
                let resolved = styles.table_toggles(Some(id));
                self.table_toggles.insert(id.to_string(), resolved);
                resolved
            }
            None => *self
                .plain_table_toggles
                .get_or_insert_with(|| styles.table_toggles(None)),
        }
    }

    fn paragraph_facts(&mut self, id: &str) -> ParagraphFacts {
        if let Some(cached) = self.paragraph_facts.get(id) {
            return cached.clone();
        }
        let resolved = self.styles.paragraph(id);
        self.paragraph_facts
            .insert(id.to_string(), resolved.clone());
        resolved
    }

    fn character_run(&mut self, id: Option<&str>) -> CharacterRun {
        let Some(id) = id else {
            let styles = self.styles;
            return *self
                .plain_character_run
                .get_or_insert_with(|| styles.character(None));
        };
        if let Some(cached) = self.character_runs.get(id) {
            return *cached;
        }
        let resolved = self.styles.character(Some(id));
        self.character_runs.insert(id.to_string(), resolved);
        resolved
    }

    fn control(
        &mut self,
        sdt: Element<'e>,
        shows_text: bool,
        mut read: impl FnMut(&mut Self, Element<'e>),
    ) -> Option<Vec<String>> {
        let Some(binding) = self.binding.as_deref_mut() else {
            for content in sdt.children_named(Ns::W, "sdtContent") {
                read(self, content);
            }
            return None;
        };
        if let Some(repeat) = expand(binding, &mut self.shown_bytes_left, sdt) {
            for index in 0..repeat.count {
                let binding = self.binding.as_deref_mut()?;
                let Some(item) = binding.stores.item(&repeat.items, index) else {
                    continue;
                };
                let outer = binding.stores.enter(&repeat.items, item);
                for content in repeat.template.children_named(Ns::W, "sdtContent") {
                    read(self, content);
                }
                self.binding
                    .as_deref_mut()?
                    .stores
                    .leave(&repeat.items, outer);
            }
            return None;
        }
        let repeats = usize::from(repeats(sdt));
        binding.repeating += repeats;
        let scope = if shows_text {
            bind(binding, &mut self.shown_bytes_left, sdt)
        } else {
            Scope::Unbound
        };
        for content in sdt.children_named(Ns::W, "sdtContent") {
            read(self, content);
        }
        let binding = self.binding.as_deref_mut()?;
        binding.repeating -= repeats;
        match scope {
            Scope::Unbound => None,
            Scope::Bound { outer } => mem::replace(&mut binding.bound, outer)?,
        }
    }

    fn show_lines(&mut self, lines: Vec<String>, style: TextStyle, content: &mut Content) {
        for (index, line) in lines.into_iter().enumerate() {
            if index > 0 {
                content.push(&mut self.fields, Piece::Inline(Inline::LineBreak));
            }
            content.text(&mut self.fields, line, style.clone());
        }
    }

    fn run_style(
        &mut self,
        properties: &Properties<'_>,
        inherited: &RunBase,
        character: &CharacterRun,
    ) -> TextStyle {
        let mut style = inherited.apply(character);
        let toggle = |name: &'static str| properties.child(name).map(toggle_is_on);
        if let Some(bold) = toggle("b") {
            style.bold = bold;
        }
        if let Some(italic) = toggle("i") {
            style.italic = italic;
        }
        let (single, double) = inherited.strikes(character);
        style.strike = toggle("strike").unwrap_or(single) || toggle("dstrike").unwrap_or(double);
        if !character.link
            && let Some(underline) = properties.child("u").and_then(underline_of)
        {
            style.underline = underline;
        }
        if let Some(highlight) = properties.child("highlight").and_then(highlight_of) {
            style.highlight = highlight;
        }
        if let Some(caps) = toggle("caps") {
            style.caps = caps;
        }
        if let Some(small_caps) = toggle("smallCaps") {
            style.small_caps = small_caps;
        }
        if let Some(vertical) = properties.child("vertAlign").and_then(vertical_of) {
            style.vertical = vertical;
        }
        if let Some(font) = font_of(properties) {
            style.code = self.styles.is_code_font(&font);
            style.font_family = Some(font);
        }
        if let Some(size) = properties.child("sz").and_then(size_of) {
            style.font_size = Some(size);
        }
        if let Some(color) = properties.child("color").and_then(color_of) {
            style.color = Some(color);
        }
        if style.color.is_none() {
            if let Some(theme) = properties
                .child("color")
                .and_then(|color| color.attribute(Ns::W, "themeColor"))
            {
                if let Some(resolved) = self.styles.theme_color(theme) {
                    style.color = Some(format!("#{}", resolved));
                }
            }
        }
        if let Some(shading) = properties.child("shd").and_then(shading_of) {
            style.shading = Some(shading);
        }
        if let Some(spacing) = properties.child("spacing").and_then(letter_spacing_of) {
            style.letter_spacing = Some(spacing);
        }
        style
    }

    fn hyperlink(&mut self, link: Element<'e>, style: RunBase, content: &mut Content) {
        let target = link
            .attribute(Ns::R, "id")
            .and_then(|id| self.part.hyperlink(id))
            .map(str::to_string)
            .or_else(|| {
                link.attribute(Ns::W, "anchor")
                    .map(|anchor| format!("#{anchor}"))
            });
        let mut inner = Content::default();
        let outer_fields = mem::take(&mut self.fields);
        self.inlines(link, style, &mut inner);
        self.flush_fields(&mut inner);
        self.fields = outer_fields;
        content.floating.append(&mut inner.floating);
        self.wrap_link(target, inner.pieces, content);
    }

    fn simple_field(&mut self, field: Element<'e>, style: RunBase, content: &mut Content) {
        let instruction = field.attribute(Ns::W, "instr");
        if let Some(inline) = instruction.and_then(page_field) {
            content.push(&mut self.fields, Piece::Inline(inline));
            return;
        }
        let target = instruction.and_then(link_instruction);
        let mut inner = Content::default();
        let outer_fields = mem::take(&mut self.fields);
        self.inlines(field, style, &mut inner);
        self.flush_fields(&mut inner);
        self.fields = outer_fields;
        content.floating.append(&mut inner.floating);
        self.wrap_link(target, inner.pieces, content);
    }

    fn wrap_link(&mut self, target: Option<String>, pieces: Vec<Piece>, content: &mut Content) {
        let Some(target) = target.filter(|target| !target.is_empty()) else {
            for piece in pieces {
                content.push(&mut self.fields, piece);
            }
            return;
        };
        let mut inlines = Vec::new();
        let mut breaks = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Inline(inline) => inlines.push(inline),
                Piece::Break(kind) => breaks.push(Piece::Break(kind)),
            }
        }
        if target.starts_with('#') {
            drop_page_leader(&mut inlines);
        }
        for inline in &mut inlines {
            if let Inline::Text { style, .. } = inline {
                style.underline = false;
            }
        }
        content.push(
            &mut self.fields,
            Piece::Inline(Inline::Link { target, inlines }),
        );
        for piece in breaks {
            content.push(&mut self.fields, piece);
        }
    }

    fn field_char(&mut self, element: Element<'_>, style: TextStyle, content: &mut Content) {
        match element.attribute(Ns::W, "fldCharType") {
            Some("begin") => self.fields.push(Field {
                instruction: String::new(),
                in_result: false,
                pieces: Vec::new(),
                form: element
                    .child(Ns::W, "ffData")
                    .and_then(form_value)
                    .map(|text| (text, style)),
            }),
            Some("separate") => {
                if let Some(field) = self.fields.last_mut() {
                    field.in_result = true;
                }
            }
            Some("end") => {
                if let Some(field) = self.fields.pop() {
                    if let Some((text, style)) = field.form
                        && is_form_choice(&field.instruction)
                    {
                        content.text(&mut self.fields, text, style);
                        return;
                    }
                    if let Some(inline) = page_field(&field.instruction) {
                        content.push(&mut self.fields, Piece::Inline(inline));
                        return;
                    }
                    let target = link_instruction(&field.instruction);
                    self.wrap_link(target, field.pieces, content);
                }
            }
            _ => {}
        }
    }

    fn flush_fields(&mut self, content: &mut Content) {
        let mut pieces = Vec::new();
        for field in &mut self.fields {
            pieces.append(&mut field.pieces);
        }
        content.pieces.append(&mut pieces);
    }

    fn note_reference(&mut self, kind: NoteKind, reference: Element<'_>, content: &mut Content) {
        let Some(id) = reference.attribute(Ns::W, "id").map(str::trim) else {
            return;
        };
        let key = (kind, id.to_string());
        let index = match self.note_index.get(&key) {
            Some(index) => *index,
            None => {
                let Some((part, note)) = self
                    .note_sources
                    .iter()
                    .find(|source| source.kind == kind)
                    .and_then(|source| source.find(id))
                else {
                    return;
                };
                let index = self.notes.len();
                self.note_index.insert(key, index);
                self.notes.push(Note {
                    kind,
                    blocks: Vec::new(),
                });
                let blocks = self.detached_blocks(part, note);
                if let Some(slot) = self.notes.get_mut(index) {
                    slot.blocks = blocks;
                }
                index
            }
        };
        content.push(&mut self.fields, Piece::Inline(Inline::NoteRef(index)));
    }

    fn comment_reference(&mut self, reference: Element<'_>, content: &mut Content) {
        let Some(id) = reference.attribute(Ns::W, "id").map(str::trim) else {
            return;
        };
        let index = match self.comment_index.get(id) {
            Some(index) => *index,
            None => {
                let Some((part, element)) = self.comment_source.part.zip(
                    self.comment_source
                        .entries
                        .get(id)
                        .map(|entry| entry.element),
                ) else {
                    return;
                };
                let index = self.referenced_comments.len();
                self.comment_index.insert(id.to_string(), index);
                self.referenced_comments.push(ReferencedComment {
                    id: id.to_string(),
                    blocks: Vec::new(),
                });
                let blocks = self.detached_blocks(part, element);
                if let Some(slot) = self.referenced_comments.get_mut(index) {
                    slot.blocks = blocks;
                }
                index
            }
        };
        content.push(&mut self.fields, Piece::Inline(Inline::CommentRef(index)));
    }

    fn finish_comments(&mut self) -> (Vec<Comment>, Vec<Option<usize>>) {
        let entries = &self.comment_source.entries;
        let referenced = mem::take(&mut self.referenced_comments);
        let mut tops: HashMap<&str, Option<usize>> = HashMap::new();
        let settled: Vec<usize> = referenced
            .iter()
            .enumerate()
            .map(|(index, comment)| {
                topmost_referenced(&comment.id, entries, &self.comment_index, &mut tops)
                    .unwrap_or(index)
            })
            .collect();
        let mut comments: Vec<Comment> = Vec::new();
        let mut map: Vec<Option<usize>> = vec![None; referenced.len()];
        let mut replies: HashMap<usize, Vec<(usize, Reply)>> = HashMap::new();
        for (index, (comment, owner)) in referenced.into_iter().zip(&settled).enumerate() {
            let Some(entry) = entries.get(&comment.id) else {
                continue;
            };
            if *owner == index {
                if let Some(slot) = map.get_mut(index) {
                    *slot = Some(comments.len());
                }
                comments.push(Comment {
                    author: entry.author.clone(),
                    blocks: comment.blocks,
                    resolved: entry.resolved,
                    replies: Vec::new(),
                });
            } else {
                replies.entry(*owner).or_default().push((
                    entry.order,
                    Reply {
                        author: entry.author.clone(),
                        blocks: comment.blocks,
                    },
                ));
            }
        }
        for (owner, mut found) in replies {
            found.sort_by_key(|(order, _)| *order);
            let slot = map
                .get(owner)
                .copied()
                .flatten()
                .and_then(|number| comments.get_mut(number));
            if let Some(comment) = slot {
                comment.replies = found.into_iter().map(|(_, reply)| reply).collect();
            }
        }
        (comments, map)
    }

    fn picture(&mut self, element: Element<'e>, content: &mut Content) {
        if element.is(Ns::W, "object")
            && let Some(latex) = self.embedded_equation(element)
        {
            content.push(
                &mut self.fields,
                Piece::Inline(Inline::Math {
                    latex,
                    display: false,
                }),
            );
            return;
        }
        let images = if element.is(Ns::W, "drawing") {
            drawing_images(self.part, element)
        } else {
            vml_images(self.part, element)
        };
        for image in images {
            let shown = self.preview_equation(image);
            content.push(&mut self.fields, Piece::Inline(shown));
        }
        if !element.is(Ns::W, "drawing") {
            for text in text_paths(element) {
                content.floating.push(Block::Paragraph(Paragraph {
                    role: Role::Body,
                    inlines: vec![Inline::Text {
                        text,
                        style: TextStyle::default(),
                    }],
                    ..Default::default()
                }));
            }
        }
        if element.is(Ns::W, "drawing") {
            let mut blocks = self.graphic_blocks(element);
            content.floating.append(&mut blocks);
        }
        self.text_boxes(element, content);
    }

    fn embedded_equation(&mut self, object: Element<'e>) -> Option<String> {
        let ole = object.child(Ns::Office, "OLEObject")?;
        let name = equation_part(self.part, ole)?;
        self.equations.objects.remove(&name)
    }

    fn preview_equation(&mut self, image: Inline) -> Inline {
        let latex = match &image {
            Inline::Image {
                target: Some(ImageTarget::Part(name)),
                ..
            } => self.equations.previews.get(name),
            _ => None,
        };
        let Some(latex) = latex else {
            return image;
        };
        let bytes = u64::try_from(latex.len()).unwrap_or(u64::MAX);
        let Some(left) = self.shown_bytes_left.checked_sub(bytes) else {
            return image;
        };
        self.shown_bytes_left = left;
        Inline::Math {
            latex: latex.clone(),
            display: false,
        }
    }

    fn graphic_blocks(&mut self, drawing: Element<'e>) -> Vec<Block> {
        let mut found = Vec::new();
        find_graphic_data(drawing, &mut found);
        let graphics = self.graphics;
        let mut blocks = Vec::new();
        for data in found {
            let (id, kind) = if let Some(ids) = data.child(Ns::Diagram, "relIds") {
                (ids.attribute(Ns::R, "dm"), PartKind::DiagramData)
            } else if let Some(chart) = data.child(Ns::Chart, "chart") {
                (chart.attribute(Ns::R, "id"), PartKind::Chart)
            } else {
                continue;
            };
            let Some(name) = id.and_then(|id| self.part.part_name(id, kind)) else {
                continue;
            };
            let Some(part) = graphics.get(&name) else {
                continue;
            };
            if !self.rendered_graphics.insert(name) {
                continue;
            }
            blocks.extend(match kind {
                PartKind::DiagramData => graphics::diagram_blocks(part.root()),
                _ => graphics::chart_blocks(part.root()),
            });
        }
        blocks
    }

    fn text_boxes(&mut self, element: Element<'e>, content: &mut Content) {
        let mut found = Vec::new();
        find_text_boxes(element, &mut found);
        for text_box in found {
            let mut blocks = self.isolated_blocks(self.part, text_box);
            content.floating.append(&mut blocks);
        }
    }

    fn detached_blocks(&mut self, part: &'e Part, container: Element<'e>) -> Vec<Block> {
        let outer_breaks = mem::take(&mut self.leading_breaks);
        let blocks = self.isolated_blocks(part, container);
        self.leading_breaks = outer_breaks;
        blocks
    }

    fn isolated_blocks(&mut self, part: &'e Part, container: Element<'e>) -> Vec<Block> {
        let outer_fields = mem::take(&mut self.fields);
        let outer_lists = mem::take(&mut self.lists);
        let outer_part = mem::replace(&mut self.part, part);
        let outer_ends = mem::replace(&mut self.ends_sections, false);
        let blocks = self.blocks(container.elements());
        self.ends_sections = outer_ends;
        self.part = outer_part;
        self.fields = outer_fields;
        self.lists = outer_lists;
        blocks
    }

    fn table(&mut self, table: Element<'e>) -> Table {
        let style = table
            .child(Ns::W, "tblPr")
            .and_then(|properties| properties.child(Ns::W, "tblStyle"))
            .and_then(|style| style.attribute(Ns::W, "val"))
            .map(str::trim);
        let toggles = self.table_toggles_of(style);
        self.table_styles.push(toggles);
        let rows = self.table_rows(table);
        self.table_styles.pop();
        let properties = table.child(Ns::W, "tblPr");
        let width = properties
            .and_then(|properties| properties.child(Ns::W, "tblW"))
            .and_then(|width| width.attribute(Ns::W, "w"))
            .and_then(|value| value.trim().parse::<u32>().ok())
            .filter(|width| *width > 0);
        let alignment = properties
            .and_then(|properties| properties.child(Ns::W, "jc"))
            .and_then(|jc| jc.attribute(Ns::W, "val"))
            .and_then(alignment_of);
        let cell_margin = properties
            .and_then(|properties| properties.child(Ns::W, "tblCellMar"))
            .and_then(|margin| {
                margin
                    .child(Ns::W, "left")
                    .or_else(|| margin.child(Ns::W, "start"))
            })
            .and_then(|left| left.attribute(Ns::W, "w"))
            .and_then(|value| value.trim().parse::<u32>().ok())
            .filter(|margin| *margin > 0);
        Table {
            rows,
            width,
            alignment,
            cell_margin,
        }
    }

    fn table_rows(&mut self, table: Element<'e>) -> Vec<Row> {
        let mut rows = Rows::default();
        self.collect_rows(table, &mut rows);
        rows.rows
    }

    fn collect_rows(&mut self, parent: Element<'e>, rows: &mut Rows) {
        for element in parent.elements() {
            if element.is(Ns::W, "tr") {
                self.row(element, rows);
            } else if element.is(Ns::W, "sdt") {
                self.control(element, false, |reader, content| {
                    reader.collect_rows(content, rows)
                });
            } else if element.is(Ns::W, "customXml") || element.is(Ns::W, "ins") {
                self.collect_rows(element, rows);
            }
        }
    }

    fn row(&mut self, row: Element<'e>, rows: &mut Rows) {
        let Rows { rows, owners } = rows;
        let properties = row.child(Ns::W, "trPr");
        if properties
            .and_then(|properties| properties.child(Ns::W, "del"))
            .is_some()
        {
            return;
        }
        let grid = |name: &str| {
            properties
                .and_then(|properties| properties.child(Ns::W, name))
                .and_then(|grid| grid.attribute(Ns::W, "val"))
                .and_then(|value| value.trim().parse::<u32>().ok())
                .filter(|columns| *columns > 0)
        };
        let row_index = rows.len();
        let mut cells: Vec<Cell> = Vec::new();
        let mut column = 0usize;
        let height = properties
            .and_then(|properties| properties.child(Ns::W, "trHeight"))
            .and_then(|height| height.attribute(Ns::W, "val"))
            .and_then(|value| value.trim().parse::<u32>().ok())
            .filter(|height| *height > 0);
        let is_header = properties
            .and_then(|properties| properties.child(Ns::W, "tblHeader"))
            .is_some_and(toggle_is_on);
        if let Some(columns) = grid("gridBefore") {
            owners.start(&mut cells, row_index, &mut column, empty_cell(columns));
        }
        for cell in wrapped(row, "tc") {
            let Some((cell, continues)) = self.cell(cell) else {
                continue;
            };
            if continues && owners.continue_from(rows, row_index, column) {
                column = column.saturating_add(columns_of(&cell));
            } else {
                owners.start(&mut cells, row_index, &mut column, cell);
            }
        }
        if let Some(columns) = grid("gridAfter") {
            owners.start(&mut cells, row_index, &mut column, empty_cell(columns));
        }
        rows.push(Row {
            cells,
            height,
            is_header,
        });
    }

    fn cell(&mut self, cell: Element<'e>) -> Option<(Cell, bool)> {
        let properties = cell.child(Ns::W, "tcPr");
        let property = |name: &str| properties.and_then(|properties| properties.child(Ns::W, name));
        if property("hMerge").is_some_and(continues_merge) {
            return None;
        }
        let columns = property("gridSpan")
            .and_then(|span| span.attribute(Ns::W, "val"))
            .and_then(|value| value.trim().parse::<u32>().ok())
            .filter(|columns| *columns > 0)
            .unwrap_or(1);
        let continues = property("vMerge").is_some_and(continues_merge);
        let blocks = if continues {
            Vec::new()
        } else {
            self.isolated_blocks(self.part, cell)
        };
        let width = property("tcW")
            .and_then(|width| width.attribute(Ns::W, "w"))
            .and_then(|value| value.trim().parse::<u32>().ok())
            .filter(|width| *width > 0);
        let padding = property("tcMar")
            .and_then(|margin| {
                margin
                    .child(Ns::W, "left")
                    .or_else(|| margin.child(Ns::W, "start"))
            })
            .and_then(|left| left.attribute(Ns::W, "w"))
            .and_then(|value| value.trim().parse::<u32>().ok())
            .filter(|padding| *padding > 0);
        let shading = property("shd").and_then(shading_of);
        let vertical_align = property("vAlign")
            .and_then(|align| align.attribute(Ns::W, "val"))
            .and_then(vertical_align_of);
        Some((
            Cell {
                blocks,
                columns,
                rows: 1,
                width,
                padding,
                shading,
                vertical_align,
            },
            continues,
        ))
    }
}

#[derive(Default)]
struct Rows {
    rows: Vec<Row>,
    owners: MergeOwners,
}

#[derive(Default)]
struct MergeOwners {
    columns: Vec<Option<(usize, usize)>>,
}

impl MergeOwners {
    fn start(&mut self, cells: &mut Vec<Cell>, row: usize, column: &mut usize, cell: Cell) {
        let first = *column;
        let width = columns_of(&cell);
        *column = first.saturating_add(width);
        let end = (*column).min(MAX_GRID_COLUMNS);
        if first < end {
            if self.columns.len() < end {
                self.columns.resize(end, None);
            }
            let owner = Some((row, cells.len()));
            if let Some(slots) = self.columns.get_mut(first..end) {
                slots.fill(owner);
            }
        }
        cells.push(cell);
    }

    fn continue_from(&self, rows: &mut [Row], current: usize, column: usize) -> bool {
        let Some(Some((row, index))) = self.columns.get(column) else {
            return false;
        };
        let Some(origin) = rows.get_mut(*row).and_then(|row| row.cells.get_mut(*index)) else {
            return false;
        };
        let reach = usize::try_from(origin.rows)
            .ok()
            .and_then(|rows| row.checked_add(rows));
        if reach != Some(current) {
            return false;
        }
        origin.rows = origin.rows.saturating_add(1);
        true
    }
}

fn columns_of(cell: &Cell) -> usize {
    usize::try_from(cell.columns).unwrap_or(usize::MAX)
}

fn chapter_label(marker: &Marker) -> Option<String> {
    let label = match marker {
        Marker::Bullet => return None,
        Marker::Number(number) => number.to_string(),
        Marker::Label(label) => label
            .trim_end_matches(|c: char| c == '.' || c.is_whitespace())
            .to_string(),
    };
    (!label.is_empty()).then_some(label)
}

fn split_at_page_breaks(
    role: Role,
    mut chapter: Option<(u8, String)>,
    pieces: Vec<Piece>,
    blocks: &mut Vec<Block>,
    format: &crate::styles::ParagraphFormat,
) {
    let mut push_chapter = |blocks: &mut Vec<Block>| {
        if let Some((level, label)) = chapter.take() {
            blocks.push(Block::Chapter { level, label });
        }
    };
    if !pieces.iter().any(|piece| matches!(piece, Piece::Break(_))) {
        push_chapter(blocks);
        blocks.push(Block::Paragraph(Paragraph {
            role,
            inlines: pieces
                .into_iter()
                .filter_map(|piece| match piece {
                    Piece::Inline(inline) => Some(inline),
                    Piece::Break(_) => None,
                })
                .collect(),
            alignment: format.alignment.unwrap_or_default(),
            space_before: format.space_before,
            space_after: format.space_after,
            line_height: format.line_height,
            indent_left: format.indent_left,
            indent_right: format.indent_right,
            indent_first_line: format.indent_first_line,
        }));
        return;
    }
    let mut role = Some(role);
    let mut inlines = Vec::new();
    for piece in pieces {
        match piece {
            Piece::Inline(inline) => inlines.push(inline),
            Piece::Break(kind) => {
                if has_text(&inlines) {
                    let role = role.take().unwrap_or(Role::Body);
                    push_chapter(blocks);
                    blocks.push(Block::Paragraph(Paragraph {
                        role,
                        inlines: mem::take(&mut inlines),
                        alignment: format.alignment.unwrap_or_default(),
                        space_before: format.space_before,
                        space_after: format.space_after,
                        line_height: format.line_height,
                        indent_left: format.indent_left,
                        indent_right: format.indent_right,
                        indent_first_line: format.indent_first_line,
                    }));
                }
                blocks.extend(kind.block());
            }
        }
    }
    if role.is_some() {
        push_chapter(blocks);
    }
    blocks.push(Block::Paragraph(Paragraph {
        role: role.unwrap_or(Role::Body),
        inlines,
        ..Default::default()
    }));
}

fn has_text(inlines: &[Inline]) -> bool {
    inlines.iter().any(|inline| match inline {
        Inline::Text { text, .. } => !text.trim().is_empty(),
        Inline::Link { inlines, .. } => has_text(inlines),
        Inline::NoteRef(_)
        | Inline::CommentRef(_)
        | Inline::Page(_)
        | Inline::Math { .. }
        | Inline::Ruby { .. }
        | Inline::Image { .. } => true,
        Inline::LineBreak | Inline::Anchor(_) => false,
    })
}

fn direct_numbering(
    properties: &Properties<'_>,
    inherited: Option<NumberingRef>,
) -> Option<NumberingRef> {
    if properties.child("numPr").is_none() {
        return inherited;
    }
    let value = |name: &'static str| {
        properties
            .all("numPr")
            .filter_map(|numbering| numbering.child(Ns::W, name))
            .last()
            .and_then(|element| element.attribute(Ns::W, "val"))
            .map(str::trim)
    };
    let level = value("ilvl").and_then(|level| level.parse::<u8>().ok());
    match value("numId") {
        Some("0") => None,
        Some(num_id) => Some(NumberingRef {
            num_id: num_id.to_string(),
            level: level.unwrap_or(0),
            direct: true,
        }),
        None => inherited.map(|reference| NumberingRef {
            level: level.unwrap_or(reference.level),
            ..reference
        }),
    }
}

fn section_start(section: Element<'_>) -> SectionStart {
    match section
        .child(Ns::W, "type")
        .and_then(|kind| kind.attribute(Ns::W, "val"))
        .map(str::trim)
    {
        Some("continuous" | "nextColumn") => SectionStart::Continuous,
        Some("oddPage") => SectionStart::OddPage,
        Some("evenPage") => SectionStart::EvenPage,
        _ => SectionStart::NextPage,
    }
}

fn break_sections(blocks: Vec<Block>, sections: &[Section]) -> Vec<Block> {
    let mut ended = 0usize;
    let mut out = Vec::with_capacity(blocks.len());
    for block in blocks {
        let ends = matches!(block, Block::SectionEnd);
        out.push(block);
        if ends {
            ended = ended.saturating_add(1);
            let start = sections
                .get(ended)
                .map_or(SectionStart::NextPage, |section| section.start);
            match start {
                SectionStart::NextPage => out.push(Block::PageBreak),
                SectionStart::Continuous => {}
                SectionStart::OddPage => out.push(Block::ParityBreak(Parity::Odd)),
                SectionStart::EvenPage => out.push(Block::ParityBreak(Parity::Even)),
            }
        }
    }
    out
}

fn continues_merge(merge: Element<'_>) -> bool {
    !matches!(merge.attribute(Ns::W, "val"), Some("restart"))
}

fn empty_cell(columns: u32) -> Cell {
    Cell {
        blocks: Vec::new(),
        columns,
        rows: 1,
        ..Default::default()
    }
}

fn run_text(container: Element<'_>) -> String {
    let mut text = String::new();
    for run in wrapped(container, "r") {
        let symbol_font = symbol_font_of(&run.properties("rPr"));
        for part in run.elements() {
            if let Some(part) = character_text(part, symbol_font.as_deref()) {
                text.push_str(&part);
            }
        }
    }
    text
}

fn text_element(element: Element<'_>) -> String {
    let mut text = String::new();
    for child in element.children() {
        match child {
            Child::Text(chunk) => text.push_str(chunk),
            Child::Element(inner) if inner.is(Ns::W, "t") => text.push_str(&text_element(inner)),
            Child::Element(_) => {}
        }
    }
    text
}

fn symbol_font_of(properties: &Properties<'_>) -> Option<String> {
    font_of(properties).filter(|font| symbols::is_symbol_font(font))
}

fn character_text(element: Element<'_>, symbol_font: Option<&str>) -> Option<String> {
    if element.ns() != Ns::W {
        return None;
    }
    match element.name() {
        "t" => {
            let text = text_element(element);
            Some(match symbol_font {
                Some(font) => symbols::convert_text(font, &text),
                None => symbols::without_private_use(text),
            })
        }
        "tab" | "ptab" => Some("\t".to_string()),
        "noBreakHyphen" => Some("-".to_string()),
        "sym" => Some(symbol(element).map(String::from).unwrap_or_default()),
        _ => None,
    }
}

fn is_drop_cap(properties: &Properties<'_>) -> bool {
    properties
        .child("framePr")
        .and_then(|frame| frame.attribute(Ns::W, "dropCap"))
        .is_some_and(|kind| matches!(kind.trim(), "drop" | "margin"))
}

fn anchor_of(element: Element<'_>) -> Option<Inline> {
    element
        .attribute(Ns::W, "name")
        .filter(|name| is_anchor_name(name))
        .map(|name| Inline::Anchor(name.to_string()))
}

fn anchor_paragraph(anchors: Vec<Inline>) -> Block {
    Block::Paragraph(Paragraph {
        role: Role::Body,
        inlines: anchors,
        ..Default::default()
    })
}

fn table_anchors(table: Element<'_>) -> Vec<Inline> {
    let mut anchors: Vec<Inline> = table.elements().filter_map(anchor_of).collect();
    for row in wrapped(table, "tr") {
        anchors.extend(row.elements().filter_map(anchor_of));
    }
    anchors
}

fn bind(binding: &mut Binding, shown_bytes_left: &mut u64, sdt: Element<'_>) -> Scope {
    if binding.repeating > 0 {
        return Scope::Unbound;
    }
    let Some((shown, multiline)) = bound_value(&binding.stores, sdt, binding.language.as_deref())
    else {
        return Scope::Unbound;
    };
    let bytes = u64::try_from(shown.len()).unwrap_or(u64::MAX);
    let Some(left) = shown_bytes_left.checked_sub(bytes) else {
        return Scope::Unbound;
    };
    *shown_bytes_left = left;
    let lines = binding::displayed(&shown, multiline);
    Scope::Bound {
        outer: binding.bound.replace(Some(lines)),
    }
}

#[derive(Clone, Copy)]
enum Control<'e> {
    Text { multiline: bool },
    List(Element<'e>),
    Date(Element<'e>),
    CheckBox(Element<'e>),
}

impl<'e> Control<'e> {
    fn of(properties: Element<'e>) -> Option<Self> {
        for property in properties.elements() {
            match (property.ns(), property.name()) {
                (Ns::W, "text") => {
                    let multiline = property
                        .attribute(Ns::W, "multiLine")
                        .is_some_and(|value| matches!(value, "1" | "true" | "on"));
                    return Some(Self::Text { multiline });
                }
                (Ns::W, "dropDownList" | "comboBox") => return Some(Self::List(property)),
                (Ns::W, "date") => return Some(Self::Date(property)),
                (Ns::W14, "checkbox") => return Some(Self::CheckBox(property)),
                (
                    Ns::W,
                    "picture" | "docPartObj" | "docPartList" | "group" | "citation"
                    | "bibliography" | "equation",
                ) => return None,
                _ => {}
            }
        }
        Some(Self::Text { multiline: false })
    }
}

fn bound_value<'s>(
    stores: &'s Stores,
    sdt: Element<'s>,
    language: Option<&str>,
) -> Option<(Cow<'s, str>, bool)> {
    let properties = sdt.child(Ns::W, "sdtPr")?;
    let binding = properties.child(Ns::W, "dataBinding")?;
    let control = Control::of(properties)?;
    let value = stores.value(
        binding.attribute(Ns::W, "storeItemID"),
        binding
            .attribute(Ns::W, "prefixMappings")
            .unwrap_or_default(),
        binding.attribute(Ns::W, "xpath")?,
    )?;
    if value.trim().is_empty() {
        return None;
    }
    let (shown, multiline): (Cow<'s, str>, bool) = match control {
        Control::Text { multiline } => (value.into(), multiline),
        Control::List(list) => {
            let item = list
                .children_named(Ns::W, "listItem")
                .find(|item| item.attribute(Ns::W, "value") == Some(value))
                .and_then(|item| item.attribute(Ns::W, "displayText"));
            (item.unwrap_or(value).into(), false)
        }
        Control::Date(date) => (bound_date(date, value, language)?, false),
        Control::CheckBox(check) => (check_box_glyph(check, value).to_string().into(), false),
    };
    (!shown.trim().is_empty()).then_some((shown, multiline))
}

fn bound_date<'s>(
    date: Element<'_>,
    value: &'s str,
    language: Option<&str>,
) -> Option<Cow<'s, str>> {
    let Some(moment) = Moment::parse(value) else {
        return Some(value.into());
    };
    let picture = date
        .child(Ns::W, "dateFormat")
        .and_then(|format| format.attribute(Ns::W, "val"))?;
    let language = date
        .child(Ns::W, "lid")
        .and_then(|lid| lid.attribute(Ns::W, "val"))
        .or(language);
    match moment.format(picture, language.is_none_or(dates::is_english)) {
        Formatted::Text(text) => Some(text.into()),
        Formatted::NeedsNames => None,
    }
}

fn check_box_glyph(check: Element<'_>, value: &str) -> char {
    let checked = matches!(value.trim(), "true" | "1");
    let (state, fallback) = if checked {
        ("checkedState", '\u{2612}')
    } else {
        ("uncheckedState", '\u{2610}')
    };
    check
        .child(Ns::W14, state)
        .and_then(|state| {
            let code = u32::from_str_radix(state.attribute(Ns::W14, "val")?.trim(), 16).ok()?;
            match state.attribute(Ns::W14, "font") {
                Some(font) if symbols::is_symbol_font(font) => symbols::to_unicode(font, code),
                _ => char::from_u32(code),
            }
        })
        .filter(|glyph| {
            is_document_char(*glyph) && !glyph.is_whitespace() && !symbols::is_private_use(*glyph)
        })
        .unwrap_or(fallback)
}

struct Repeat<'e> {
    items: Items,
    count: u32,
    template: Element<'e>,
}

fn expand<'e>(
    binding: &mut Binding,
    shown_bytes_left: &mut u64,
    sdt: Element<'e>,
) -> Option<Repeat<'e>> {
    if binding.repeating > 0 {
        return None;
    }
    let properties = sdt.child(Ns::W, "sdtPr")?;
    properties.child(Ns::W15, "repeatingSection")?;
    let data = properties.child(Ns::W15, "dataBinding")?;
    let items = binding.stores.items(
        data.attribute(Ns::W, "storeItemID"),
        data.attribute(Ns::W, "prefixMappings").unwrap_or_default(),
        data.attribute(Ns::W, "xpath")?,
    )?;
    let count = binding.stores.count(&items);
    if count == 0 {
        return None;
    }
    let template = sdt
        .children_named(Ns::W, "sdtContent")
        .flat_map(Element::elements)
        .find(|element| {
            element.is(Ns::W, "sdt")
                && element.child(Ns::W, "sdtPr").is_some_and(|properties| {
                    properties.child(Ns::W15, "repeatingSectionItem").is_some()
                })
        })?;
    let cost = u64::from(count).saturating_mul(weight(template));
    *shown_bytes_left = shown_bytes_left.checked_sub(cost)?;
    Some(Repeat {
        items,
        count,
        template,
    })
}

fn weight(element: Element<'_>) -> u64 {
    let mut total = 0u64;
    let mut pending = vec![element];
    while let Some(element) = pending.pop() {
        #[cfg(test)]
        binding::worked(1);
        total = total.saturating_add(1);
        for child in element.children() {
            match child {
                Child::Element(child) => pending.push(child),
                Child::Text(text) => {
                    total = total.saturating_add(u64::try_from(text.len()).unwrap_or(u64::MAX));
                }
            }
        }
    }
    total
}

fn repeats(sdt: Element<'_>) -> bool {
    sdt.child(Ns::W, "sdtPr").is_some_and(|properties| {
        properties.elements().any(|property| {
            property.is(Ns::W15, "repeatingSection") || property.is(Ns::W15, "repeatingSectionItem")
        })
    })
}

fn push_lines(inlines: &mut Vec<Inline>, lines: Vec<String>, style: TextStyle) {
    for (index, line) in lines.into_iter().enumerate() {
        if index > 0 {
            inlines.push(Inline::LineBreak);
        }
        if !line.is_empty() {
            inlines.push(Inline::Text {
                text: line,
                style: style.clone(),
            });
        }
    }
}

fn wrapped<'e>(parent: Element<'e>, name: &'e str) -> Vec<Element<'e>> {
    let mut found = Vec::new();
    for element in parent.elements() {
        if element.is(Ns::W, name) {
            found.push(element);
        } else if element.is(Ns::W, "sdt") {
            for content in element.children_named(Ns::W, "sdtContent") {
                found.extend(wrapped(content, name));
            }
        } else if element.is(Ns::W, "customXml") || element.is(Ns::W, "ins") {
            found.extend(wrapped(element, name));
        }
    }
    found
}

fn find_graphic_data<'e>(element: Element<'e>, found: &mut Vec<Element<'e>>) {
    for child in element.elements() {
        if child.is(Ns::A, "graphicData") {
            found.push(child);
        } else {
            find_graphic_data(child, found);
        }
    }
}

fn find_text_boxes<'e>(element: Element<'e>, found: &mut Vec<Element<'e>>) {
    let mut contents = Vec::new();
    for child in element.elements() {
        if child.is(Ns::W, "txbxContent") {
            contents.push(child);
        } else {
            find_text_boxes(child, found);
        }
    }
    if element.ns() == Ns::Wps {
        found.extend(contents.pop());
    } else {
        found.extend(contents.into_iter().rev());
    }
}

fn descendant<'e>(
    element: Element<'e>,
    matches: &impl Fn(Element<'_>) -> bool,
) -> Option<Element<'e>> {
    element.elements().find_map(|child| {
        if matches(child) {
            Some(child)
        } else {
            descendant(child, matches)
        }
    })
}

fn non_empty(text: &str) -> Option<String> {
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn drawing_images(part: &Part, drawing: Element<'_>) -> Vec<Inline> {
    let properties = descendant(drawing, &|element| element.is(Ns::Wp, "docPr"));
    if properties.is_some_and(is_decorative) {
        return Vec::new();
    }
    let drawing_alt = properties.and_then(alt_of).unwrap_or_default();
    let mut pictures = Vec::new();
    collect_pictures(drawing, None, &mut pictures);
    let target = |blip: Element<'_>| {
        let id = |name| blip.attribute(Ns::R, name);
        id("embed")
            .or_else(|| id("link"))
            .and_then(|id| part.image(id))
    };
    match pictures.as_slice() {
        [] => image(drawing_alt, None).into_iter().collect(),
        [(own_alt, blip)] => {
            let alt = if drawing_alt.is_empty() {
                own_alt.clone().unwrap_or_default()
            } else {
                drawing_alt
            };
            image(alt, target(*blip)).into_iter().collect()
        }
        several => several
            .iter()
            .filter_map(|(own_alt, blip)| {
                let alt = own_alt.clone().unwrap_or_else(|| drawing_alt.clone());
                image(alt, target(*blip))
            })
            .collect(),
    }
}

fn collect_pictures<'e>(
    element: Element<'e>,
    inherited: Option<&str>,
    pictures: &mut Vec<(Option<String>, Element<'e>)>,
) {
    let own = shape_properties(element);
    if own.is_some_and(is_decorative) {
        return;
    }
    let own_alt = own.and_then(alt_of);
    let alt = own_alt.as_deref().or(inherited);
    for child in element.elements() {
        if child.is(Ns::A, "blip") {
            pictures.push((alt.map(str::to_string), child));
        } else {
            collect_pictures(child, alt, pictures);
        }
    }
}

fn shape_properties(element: Element<'_>) -> Option<Element<'_>> {
    element.elements().find_map(|child| {
        if child.name() == "cNvPr" {
            Some(child)
        } else if child.name().starts_with("nv") {
            child.elements().find(|inner| inner.name() == "cNvPr")
        } else {
            None
        }
    })
}

fn alt_of(properties: Element<'_>) -> Option<String> {
    let attribute = |name| properties.attribute(Ns::None, name).and_then(non_empty);
    attribute("descr").or_else(|| attribute("title"))
}

fn is_decorative(properties: Element<'_>) -> bool {
    descendant(properties, &|element| element.name() == "decorative").is_some_and(|mark| {
        matches!(
            mark.attribute(Ns::None, "val").map(str::trim),
            Some("1" | "true")
        )
    })
}

fn vml_images(part: &Part, picture: Element<'_>) -> Vec<Inline> {
    let mut shapes = Vec::new();
    collect_vml_pictures(picture, &mut shapes);
    if shapes.is_empty() {
        let alt = descendant(picture, &|element| element.ns() == Ns::Vml)
            .and_then(|shape| shape.attribute(Ns::None, "alt"))
            .and_then(non_empty)
            .unwrap_or_default();
        return image(alt, None).into_iter().collect();
    }
    shapes
        .into_iter()
        .filter_map(|(shape, data)| {
            let alt = shape
                .attribute(Ns::None, "alt")
                .and_then(non_empty)
                .or_else(|| data.attribute(Ns::Office, "title").and_then(non_empty))
                .unwrap_or_default();
            let target = data.attribute(Ns::R, "id").and_then(|id| part.image(id));
            image(alt, target)
        })
        .collect()
}

fn collect_vml_pictures<'e>(element: Element<'e>, shapes: &mut Vec<(Element<'e>, Element<'e>)>) {
    for child in element.elements() {
        match child.child(Ns::Vml, "imagedata") {
            Some(data) if child.ns() == Ns::Vml => shapes.push((child, data)),
            _ => collect_vml_pictures(child, shapes),
        }
    }
}

fn text_paths(element: Element<'_>) -> Vec<String> {
    let mut texts = Vec::new();
    collect_text_paths(element, &mut texts);
    texts
}

fn collect_text_paths(element: Element<'_>, texts: &mut Vec<String>) {
    for child in element.elements() {
        if child.is(Ns::W, "txbxContent") {
            continue;
        }
        if child.ns() == Ns::Vml
            && let Some(path) = child.child(Ns::Vml, "textpath")
        {
            texts.extend(path.attribute(Ns::None, "string").and_then(non_empty));
        }
        collect_text_paths(child, texts);
    }
}

fn image(alt: String, target: Option<ImageTarget>) -> Option<Inline> {
    (!alt.is_empty() || target.is_some()).then_some(Inline::Image { alt, target })
}

fn symbol(element: Element<'_>) -> Option<char> {
    let code = element.attribute(Ns::W, "char")?;
    let code = u32::from_str_radix(code.trim(), 16).ok()?;
    if let Some(font) = element.attribute(Ns::W, "font")
        && symbols::is_symbol_font(font)
    {
        return symbols::to_unicode(font, code);
    }
    if PRIVATE_USE.contains(&code) {
        return None;
    }
    char::from_u32(code).filter(|character| is_document_char(*character))
}

fn form_value(data: Element<'_>) -> Option<String> {
    if let Some(check) = data.child(Ns::W, "checkBox") {
        let checked = check
            .child(Ns::W, "checked")
            .or_else(|| check.child(Ns::W, "default"))
            .is_some_and(toggle_is_on);
        return Some(if checked { "\u{2612}" } else { "\u{2610}" }.to_string());
    }
    let list = data.child(Ns::W, "ddList")?;
    let index = |name: &str| {
        list.child(Ns::W, name)
            .and_then(|chosen| chosen.attribute(Ns::W, "val"))
            .and_then(|value| value.trim().parse::<usize>().ok())
    };
    let chosen = index("result").or_else(|| index("default")).unwrap_or(0);
    list.children_named(Ns::W, "listEntry")
        .nth(chosen)
        .and_then(|entry| entry.attribute(Ns::W, "val"))
        .map(str::to_string)
}

fn is_form_choice(instruction: &str) -> bool {
    instruction.split_whitespace().next().is_some_and(|name| {
        name.eq_ignore_ascii_case("FORMCHECKBOX") || name.eq_ignore_ascii_case("FORMDROPDOWN")
    })
}

pub(crate) fn page_field(instruction: &str) -> Option<Inline> {
    let word = instruction.split_whitespace().next()?;
    let (value, default) = if word.eq_ignore_ascii_case("PAGE") {
        (PageValue::Page, PageFormat::Section)
    } else if word.eq_ignore_ascii_case("NUMPAGES") {
        (PageValue::Count, PageFormat::Decimal)
    } else if word.eq_ignore_ascii_case("SECTIONPAGES") {
        (PageValue::SectionPages, PageFormat::Decimal)
    } else {
        return None;
    };
    let rest = instruction.trim_start().get(word.len()..)?;
    let mut tokens = tokenize(rest).into_iter();
    let mut format = None;
    while let Some(token) = tokens.next() {
        if token == "\\*" {
            format = format.or(tokens.next().and_then(|name| format_switch(&name)));
        }
    }
    Some(Inline::Page(PageField {
        value,
        format: format.unwrap_or(default),
    }))
}

fn format_switch(name: &str) -> Option<PageFormat> {
    match name {
        "Arabic" => Some(PageFormat::Decimal),
        "roman" => Some(PageFormat::LowerRoman),
        "ROMAN" | "Roman" => Some(PageFormat::UpperRoman),
        "alphabetic" => Some(PageFormat::LowerLetter),
        "ALPHABETIC" | "Alphabetic" => Some(PageFormat::UpperLetter),
        _ => None,
    }
}

pub(crate) fn link_instruction(instruction: &str) -> Option<String> {
    let name = instruction.split_whitespace().next()?;
    if ["REF", "PAGEREF", "NOTEREF"]
        .iter()
        .any(|field| name.eq_ignore_ascii_case(field))
    {
        return reference_instruction(instruction.trim_start().get(name.len()..)?);
    }
    if !name.eq_ignore_ascii_case("HYPERLINK") {
        return None;
    }
    let rest = instruction.trim_start();
    let rest = rest.get("HYPERLINK".len()..)?;
    let mut target = None;
    let mut anchor = None;
    let mut tokens = tokenize(rest).into_iter();
    while let Some(token) = tokens.next() {
        match token.as_str() {
            "\\l" => anchor = tokens.next(),
            "\\o" | "\\t" => {
                tokens.next();
            }
            switch if switch.starts_with('\\') => {}
            _ if target.is_none() => target = Some(token),
            _ => {}
        }
    }
    match (target, anchor) {
        (Some(target), Some(anchor)) => Some(format!("{target}#{anchor}")),
        (Some(target), None) => Some(target),
        (None, Some(anchor)) => Some(format!("#{anchor}")),
        (None, None) => None,
    }
}

fn reference_instruction(rest: &str) -> Option<String> {
    let tokens = tokenize(rest);
    let bookmark = tokens.iter().find(|token| !token.starts_with('\\'))?;
    tokens
        .iter()
        .any(|token| token.eq_ignore_ascii_case("\\h"))
        .then(|| format!("#{bookmark}"))
}

pub(crate) fn drop_page_leader(inlines: &mut Vec<Inline>) {
    let Some(tab_at) = inlines
        .iter()
        .rposition(|inline| matches!(inline, Inline::Text { text, .. } if text.contains('\t')))
    else {
        return;
    };
    let mut tail = String::new();
    if let Some(Inline::Text { text, .. }) = inlines.get(tab_at) {
        tail.push_str(text.rsplit('\t').next().unwrap_or_default());
    }
    for inline in inlines.get(tab_at.saturating_add(1)..).unwrap_or_default() {
        match inline {
            Inline::Text { text, .. } => tail.push_str(text),
            Inline::Link { inlines, .. } => plain_text_of(inlines, &mut tail),
            Inline::Anchor(_) => {}
            _ => return,
        }
    }
    if !is_page_number(tail.trim()) {
        return;
    }
    inlines.truncate(tab_at.saturating_add(1));
    if let Some(Inline::Text { text, .. }) = inlines.last_mut()
        && let Some(cut) = text.rfind('\t')
    {
        text.truncate(cut);
        let kept = text.trim_end().len();
        text.truncate(kept);
    }
}

fn plain_text_of(inlines: &[Inline], out: &mut String) {
    for inline in inlines {
        match inline {
            Inline::Text { text, .. } => out.push_str(text),
            Inline::Link { inlines, .. } => plain_text_of(inlines, out),
            _ => {}
        }
    }
}

fn is_page_number(text: &str) -> bool {
    !text.is_empty()
        && (text.chars().all(|character| character.is_ascii_digit())
            || text
                .chars()
                .all(|character| "ivxlcdmIVXLCDM".contains(character)))
}

fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut characters = text.chars().peekable();
    while let Some(&next) = characters.peek() {
        if next.is_whitespace() {
            characters.next();
        } else if next == '"' {
            characters.next();
            let mut token = String::new();
            for character in characters.by_ref() {
                if character == '"' {
                    break;
                }
                token.push(character);
            }
            tokens.push(token);
        } else {
            let mut token = String::new();
            while let Some(&character) = characters.peek() {
                if character.is_whitespace() {
                    break;
                }
                token.push(character);
                characters.next();
            }
            tokens.push(token);
        }
    }
    tokens
}

fn paragraph_style_id<'a>(properties: &Properties<'a>) -> Option<&'a str> {
    properties.child("pStyle")?.attribute(Ns::W, "val")
}

#[cfg(test)]
#[path = "body.test.rs"]
mod tests;
