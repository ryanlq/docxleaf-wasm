use std::borrow::Cow;
use std::collections::HashMap;
use std::mem;

use crate::model::Block;
use crate::model::Cell;
use crate::model::Comment;
use crate::model::Document;
use crate::model::ImageTarget;
use crate::model::Inline;
use crate::model::Marker;
use crate::model::Note;
use crate::model::PageField;
use crate::model::PageFormat;
use crate::model::PageValue;
use crate::model::Paragraph;
use crate::model::Parity;
use crate::model::Role;
use crate::model::Section;
use crate::model::Slots;
use crate::model::Table;
use crate::model::TextStyle;
use crate::model::Vertical;
use crate::numbering::format_number;
use crate::options::ImageStrategy;
use crate::options::RenderFlags;

use self::cell_list::CellList;

mod cell_list;

const REPEAT_ALLOWANCE: usize = 16 * 1024;

const MAX_GRID_COLUMNS: usize = 1024;
const MAX_COLUMNS: usize = 64;
const MAX_CHAPTER_LEVELS: usize = 6;
const MAX_LABEL_CHARS: usize = 64;
const SLOT_BASE: u32 = 0x0E;
const SLOT_KINDS: usize = 18;
const VALUES: [PageValue; 3] = [PageValue::Page, PageValue::Count, PageValue::SectionPages];
const FORMATS: [PageFormat; 6] = [
    PageFormat::Section,
    PageFormat::Decimal,
    PageFormat::LowerRoman,
    PageFormat::UpperRoman,
    PageFormat::LowerLetter,
    PageFormat::UpperLetter,
];
const NOTE_INDENT: &str = "    ";
const PICTURE_OPEN: char = '\u{1}';
const PICTURE_CLOSE: char = '\u{2}';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Block,
    Heading,
    Cell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Body,
    List,
    NestedList,
    Continuation,
    Quote,
    Code,
    Other,
}

#[derive(Clone, Copy, Debug)]
struct Context {
    mode: Mode,
    indent: usize,
    flags: RenderFlags,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece<'t> {
    Text {
        text: Cow<'t, str>,
        style: TextStyle,
    },
    Break,
    Atom(String),
    Math(String),
    Display(String),
}

#[derive(Debug, Default)]
struct Layout {
    open: Vec<(u8, usize)>,
    heading_shift: u8,
}

impl Layout {
    fn for_document(document: &Document) -> Self {
        let has_title = document.blocks.iter().any(|block| {
            matches!(
                block,
                Block::Paragraph(Paragraph {
                    role: Role::Title,
                    ..
                })
            )
        });
        Self {
            open: Vec::new(),
            heading_shift: u8::from(has_title),
        }
    }

    fn column_of(&mut self, depth: u8) -> Option<usize> {
        while self.open.last().is_some_and(|(open, _)| *open > depth) {
            self.open.pop();
        }
        self.open
            .last()
            .filter(|(open, _)| *open == depth)
            .map(|(_, column)| *column)
    }

    fn indent_for(&mut self, depth: u8) -> usize {
        while self.open.last().is_some_and(|(open, _)| *open >= depth) {
            self.open.pop();
        }
        self.open.last().map_or(0, |(_, column)| *column)
    }
}

#[derive(Debug, Default)]
struct Blocks {
    text: String,
    last: Option<Kind>,
    code: Option<CodeRun>,
}

#[derive(Debug)]
struct CodeRun {
    rollback: usize,
    raw: String,
}

impl Blocks {
    fn push(&mut self, block: &str, kind: Kind) {
        if kind == Kind::Code
            && let Some(run) = self.code.as_mut()
        {
            run.raw.push('\n');
            run.raw.push_str(block);
            return;
        }
        self.flush_code();
        let rollback = self.text.len();
        if !self.text.is_empty() {
            let separator = match (self.last, kind) {
                (Some(Kind::List | Kind::NestedList), Kind::List) => "\n",
                (Some(Kind::Quote), Kind::Quote) => "\n>\n",
                _ => "\n\n",
            };
            self.text.push_str(separator);
        }
        if kind == Kind::Code {
            self.code = Some(CodeRun {
                rollback,
                raw: block.to_string(),
            });
        } else {
            self.text.push_str(block);
        }
        self.last = Some(kind);
    }

    fn flush_code(&mut self) {
        let Some(run) = self.code.take() else {
            return;
        };
        let lines = run.raw.trim_matches('\n');
        if lines.is_empty() {
            self.text.truncate(run.rollback);
            return;
        }
        let fence = "`".repeat(longest_backtick_run(lines).saturating_add(1).max(3));
        self.text.push_str(&fence);
        self.text.push('\n');
        self.text.push_str(lines);
        self.text.push('\n');
        self.text.push_str(&fence);
    }

    fn take(&mut self) -> String {
        self.flush_code();
        self.last = None;
        mem::take(&mut self.text)
    }

    fn is_empty(&self) -> bool {
        self.text.is_empty()
            && self
                .code
                .as_ref()
                .is_none_or(|run| run.raw.trim_matches('\n').is_empty())
    }
}

fn longest_backtick_run(text: &str) -> usize {
    let mut longest = 0usize;
    let mut current = 0usize;
    for character in text.chars() {
        if character == '`' {
            current = current.saturating_add(1);
            longest = longest.max(current);
        } else {
            current = 0;
        }
    }
    longest
}

pub(crate) struct Rendered {
    pub(crate) text: String,
    pub(crate) pictures: Vec<usize>,
}

pub(crate) fn render(document: &Document, flags: RenderFlags) -> Rendered {
    number_pictures(render_text(document, flags))
}

fn render_text(document: &Document, flags: RenderFlags) -> String {
    let mut lists = Layout::for_document(document);
    let pages = with_parity_blanks(document, body_pages(document, &mut lists, flags));
    let count = pages.len();
    let infos = page_infos(document, &pages);
    let heading_shift = lists.heading_shift;
    let mut running = Running::new(&document.running, |blocks| {
        render_running(blocks, heading_shift, flags)
    });
    let mut out = Blocks::default();
    let mut body_bytes = 0usize;
    let mut previous_section = None;
    let shown = pages.iter().filter(|page| !page.text.is_empty()).count();
    for (index, (page, info)) in pages.iter().zip(&infos).enumerate() {
        let section = document.sections.get(page.section);
        let first_of_section = previous_section != Some(page.section);
        previous_section = Some(page.section);
        if page.text.is_empty() && (shown > 0 || index > 0) {
            continue;
        }
        body_bytes = body_bytes.saturating_add(page.text.len());
        if shown > 1 {
            out.push(
                &format!("<!-- page {} -->", index.saturating_add(1)),
                Kind::Other,
            );
        }
        let choose = |slots: fn(&Section) -> Slots| {
            let slots = section.map(slots)?;
            if first_of_section && section.is_some_and(|section| section.title_page) {
                slots.first
            } else if document.even_and_odd_headers && info.number.is_multiple_of(2) {
                slots.even
            } else {
                slots.default
            }
        };
        let header = choose(|section| section.headers);
        let footer = choose(|section| section.footers);
        let mut filler = Filler::new(numbers_of(document, page, info, count));
        push_running(
            &mut out,
            &mut running,
            header,
            body_bytes,
            &mut filler,
            "header",
        );
        if !page.text.is_empty() {
            out.push(&filler.fill(&page.text), Kind::Other);
        }
        push_running(
            &mut out,
            &mut running,
            footer,
            body_bytes,
            &mut filler,
            "footer",
        );
    }
    let mut result = out.take();
    let definitions = render_definitions(document, heading_shift, flags);
    if !definitions.is_empty() {
        if !result.is_empty() {
            result.push_str("\n\n");
        }
        let last = pages.last().zip(infos.last());
        let mut filler = match last {
            Some((page, info)) => Filler::new(numbers_of(document, page, info, count)),
            None => Filler::new(Numbers {
                page: 1,
                count,
                section_pages: count,
                format: "decimal",
                chapter: None,
            }),
        };
        result.push_str(&filler.fill(&definitions));
    }
    if !result.is_empty() {
        result.push('\n');
    }
    result
}

fn section_format(section: Option<&Section>) -> &str {
    section
        .and_then(|section| section.number_format.as_deref())
        .unwrap_or("decimal")
}

struct PageInfo {
    number: u32,
    section_pages: usize,
}

fn numbers_of<'a>(
    document: &'a Document,
    page: &'a Page,
    info: &PageInfo,
    count: usize,
) -> Numbers<'a> {
    let section = document.sections.get(page.section);
    Numbers {
        page: info.number,
        count,
        section_pages: info.section_pages,
        format: section_format(section),
        chapter: page.chapter.as_deref().map(|label| {
            let separator = section
                .and_then(|section| section.chapter_separator)
                .unwrap_or('-');
            (label, separator)
        }),
    }
}

#[derive(Default)]
struct Counter {
    previous: Option<(usize, u32)>,
}

impl Counter {
    fn next(&self, document: &Document, section: usize) -> u32 {
        let restart = match self.previous {
            Some((previous, _)) if previous == section => None,
            _ => document
                .sections
                .get(section)
                .and_then(|section| section.number_start),
        };
        restart
            .or_else(|| self.previous.map(|(_, number)| number.saturating_add(1)))
            .unwrap_or(1)
    }

    fn advance(&mut self, section: usize, number: u32) {
        self.previous = Some((section, number));
    }
}

fn with_parity_blanks(document: &Document, pages: Vec<Page>) -> Vec<Page> {
    let mut counter = Counter::default();
    let mut out = Vec::with_capacity(pages.len());
    for page in pages {
        let wanted = counter.next(document, page.section);
        let blank_after = out.last().map(|last: &Page| last.section);
        if let Some(previous) = blank_after
            && page.parity.is_some_and(|parity| !parity.holds_for(wanted))
        {
            let blank = counter.next(document, previous);
            counter.advance(previous, blank);
            out.push(Page {
                section: previous,
                text: String::new(),
                chapter: None,
                parity: None,
            });
        }
        let number = counter.next(document, page.section);
        counter.advance(page.section, number);
        out.push(page);
    }
    out
}

fn page_infos(document: &Document, pages: &[Page]) -> Vec<PageInfo> {
    let mut per_section: HashMap<usize, usize> = HashMap::new();
    for page in pages {
        let pages = per_section.entry(page.section).or_insert(0);
        *pages = pages.saturating_add(1);
    }
    let mut counter = Counter::default();
    pages
        .iter()
        .map(|page| {
            let number = counter.next(document, page.section);
            counter.advance(page.section, number);
            PageInfo {
                number,
                section_pages: per_section.get(&page.section).copied().unwrap_or(1),
            }
        })
        .collect()
}

struct Page {
    section: usize,
    text: String,
    chapter: Option<String>,
    parity: Option<Parity>,
}

fn chapter_of(
    document: &Document,
    section: usize,
    first: &[Option<String>; MAX_CHAPTER_LEVELS],
    latest: &[Option<String>; MAX_CHAPTER_LEVELS],
) -> Option<String> {
    let level = document.sections.get(section)?.chapter_level?;
    let index = usize::from(level.saturating_sub(1));
    first
        .get(index)
        .and_then(Option::as_ref)
        .or_else(|| latest.get(index).and_then(Option::as_ref))
        .cloned()
}

fn body_pages(document: &Document, lists: &mut Layout, flags: RenderFlags) -> Vec<Page> {
    let mut pages = Vec::new();
    let mut current = Blocks::default();
    let mut section = 0usize;
    let mut page_section = 0usize;
    let mut has_content = false;
    let mut page_parity = None;
    let mut latest: [Option<String>; MAX_CHAPTER_LEVELS] = Default::default();
    let mut first: [Option<String>; MAX_CHAPTER_LEVELS] = Default::default();
    for block in &document.blocks {
        let (starts_page, parity) = match block {
            Block::SectionEnd => {
                section = section.saturating_add(1);
                has_content = true;
                continue;
            }
            Block::Chapter { level, label } => {
                let index = usize::from(level.saturating_sub(1));
                if let (Some(latest), Some(first)) = (latest.get_mut(index), first.get_mut(index)) {
                    if first.is_none() {
                        *first = Some(label.clone());
                    }
                    *latest = Some(label.clone());
                }
                continue;
            }
            Block::PageBreak => (has_content, None),
            Block::ParityBreak(parity) => (has_content, Some(*parity)),
            Block::ManualPageBreak => (true, None),
            Block::Paragraph(_) | Block::Table(_) | Block::Math(_) => (false, None),
        };
        if starts_page {
            lists.open.clear();
            let chapter = chapter_of(document, page_section, &first, &latest);
            pages.push(Page {
                section: page_section,
                text: current.take(),
                chapter,
                parity: page_parity,
            });
            current = Blocks::default();
            first = Default::default();
            page_section = section;
            page_parity = parity;
            has_content = false;
            continue;
        }
        let Some((text, kind)) = render_block(block, lists, flags) else {
            continue;
        };
        if !has_content {
            page_section = section;
        }
        current.push(&text, kind);
        has_content = true;
    }
    let chapter = chapter_of(document, page_section, &first, &latest);
    pages.push(Page {
        section: page_section,
        text: current.take(),
        chapter,
        parity: page_parity,
    });
    pages
}

fn push_running(
    out: &mut Blocks,
    running: &mut Running,
    index: Option<usize>,
    body_bytes: usize,
    filler: &mut Filler,
    label: &str,
) {
    let Some(text) = index.and_then(|index| running.showing(index, body_bytes, filler)) else {
        return;
    };
    out.push(&format!("<!-- {label} -->"), Kind::Other);
    out.push(&text, Kind::Other);
    out.push(&format!("<!-- /{label} -->"), Kind::Other);
}

fn slot_of(field: PageField) -> char {
    let value = VALUES.iter().position(|value| *value == field.value);
    let format = FORMATS.iter().position(|format| *format == field.format);
    let index = value
        .unwrap_or(0)
        .saturating_mul(FORMATS.len())
        .saturating_add(format.unwrap_or(0));
    u32::try_from(index)
        .ok()
        .and_then(|index| char::from_u32(SLOT_BASE.saturating_add(index)))
        .unwrap_or(char::REPLACEMENT_CHARACTER)
}

fn slot_index(character: char) -> Option<usize> {
    let index = usize::try_from(u32::from(character).checked_sub(SLOT_BASE)?).ok()?;
    (index < SLOT_KINDS).then_some(index)
}

fn field_at(index: usize) -> Option<PageField> {
    Some(PageField {
        value: *VALUES.get(index.checked_div(FORMATS.len())?)?,
        format: *FORMATS.get(index.checked_rem(FORMATS.len())?)?,
    })
}

struct Numbers<'a> {
    page: u32,
    count: usize,
    section_pages: usize,
    format: &'a str,
    chapter: Option<(&'a str, char)>,
}

impl Numbers<'_> {
    fn format(&self, field: PageField) -> String {
        let number = match field.value {
            PageValue::Page => self.page,
            PageValue::Count => saturate(self.count),
            PageValue::SectionPages => saturate(self.section_pages),
        };
        let format = match field.format {
            PageFormat::Section => self.format,
            PageFormat::Decimal => "decimal",
            PageFormat::LowerRoman => "lowerRoman",
            PageFormat::UpperRoman => "upperRoman",
            PageFormat::LowerLetter => "lowerLetter",
            PageFormat::UpperLetter => "upperLetter",
        };
        let text = format_number(format, number);
        match self.chapter {
            Some((chapter, separator)) if field.value == PageValue::Page => {
                format!("{chapter}{separator}{text}")
            }
            _ => text,
        }
    }
}

fn saturate(number: usize) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}

struct Filler<'a> {
    numbers: Numbers<'a>,
    cache: [Option<String>; SLOT_KINDS],
}

impl<'a> Filler<'a> {
    fn new(numbers: Numbers<'a>) -> Self {
        Self {
            numbers,
            cache: std::array::from_fn(|_| None),
        }
    }

    fn value(&mut self, index: usize) -> &str {
        let Some(slot) = self.cache.get_mut(index) else {
            return "";
        };
        if slot.is_none() {
            *slot = field_at(index).map(|field| self.numbers.format(field));
        }
        slot.as_deref().unwrap_or_default()
    }

    fn fill(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for character in text.chars() {
            match slot_index(character) {
                Some(index) => out.push_str(self.value(index)),
                None => out.push(character),
            }
        }
        out
    }
}

struct RenderedPart {
    text: String,
    fixed_bytes: usize,
    slots: [usize; SLOT_KINDS],
    shown: bool,
}

impl RenderedPart {
    fn new(text: String) -> Self {
        let mut slots = [0usize; SLOT_KINDS];
        for index in text.chars().filter_map(slot_index) {
            if let Some(count) = slots.get_mut(index) {
                *count = count.saturating_add(1);
            }
        }
        let slot_total = slots
            .iter()
            .fold(0usize, |total, count| total.saturating_add(*count));
        Self {
            fixed_bytes: text.len().saturating_sub(slot_total),
            text,
            slots,
            shown: false,
        }
    }

    fn size(&self, filler: &mut Filler) -> usize {
        let mut size = self.fixed_bytes;
        for (index, count) in self.slots.iter().enumerate() {
            if *count > 0 {
                size = size.saturating_add(count.saturating_mul(filler.value(index).len()));
            }
        }
        size
    }
}

struct Running {
    parts: Vec<Option<RenderedPart>>,
    repeated_bytes: usize,
}

impl Running {
    fn new(blocks: &[Vec<Block>], mut render: impl FnMut(&[Block]) -> String) -> Self {
        let parts = blocks
            .iter()
            .map(|blocks| {
                let text = render(blocks);
                (!text.trim().is_empty()).then(|| RenderedPart::new(text))
            })
            .collect();
        Self {
            parts,
            repeated_bytes: 0,
        }
    }

    fn showing(&mut self, index: usize, body_bytes: usize, filler: &mut Filler) -> Option<String> {
        let part = self.parts.get_mut(index)?.as_mut()?;
        if part.shown {
            let repeated = self.repeated_bytes.saturating_add(part.size(filler));
            if repeated > body_bytes.saturating_add(REPEAT_ALLOWANCE) {
                return None;
            }
            self.repeated_bytes = repeated;
        } else {
            part.shown = true;
        }
        Some(filler.fill(&part.text))
    }
}

fn render_running(blocks: &[Block], heading_shift: u8, flags: RenderFlags) -> String {
    let mut lists = Layout {
        open: Vec::new(),
        heading_shift,
    };
    let mut out = Blocks::default();
    for block in blocks {
        if let Some((text, kind)) = render_block(block, &mut lists, flags) {
            out.push(&text, kind);
        }
    }
    out.take()
}

fn render_block(block: &Block, lists: &mut Layout, flags: RenderFlags) -> Option<(String, Kind)> {
    let rendered = match block {
        Block::Paragraph(paragraph) => render_paragraph(paragraph, lists, flags),
        Block::Table(table) => {
            let text = render_table(table, flags);
            (!text.is_empty()).then_some((text, Kind::Other))
        }
        Block::Math(latex) => Some((
            if flags.emit_math_blocks {
                format!("$$\n{latex}\n$$")
            } else {
                latex_to_plain(latex)
            },
            Kind::Other,
        )),
        Block::PageBreak
        | Block::ManualPageBreak
        | Block::ParityBreak(_)
        | Block::SectionEnd
        | Block::Chapter { .. } => None,
    };
    if rendered.as_ref().is_some_and(|(_, kind)| {
        !matches!(kind, Kind::List | Kind::NestedList | Kind::Continuation)
    }) {
        lists.open.clear();
    }
    rendered
}

fn render_paragraph(
    paragraph: &Paragraph,
    lists: &mut Layout,
    flags: RenderFlags,
) -> Option<(String, Kind)> {
    match &paragraph.role {
        Role::Continuation { depth } if let Some(width) = lists.column_of(*depth) => {
            let context = Context {
                mode: Mode::Block,
                indent: width,
                flags,
            };
            let text = inline_text(&paragraph.inlines, context, true);
            (!text.is_empty()).then(|| (format!("{}{text}", " ".repeat(width)), Kind::Continuation))
        }
        Role::Body | Role::Continuation { .. } => {
            let context = Context {
                mode: Mode::Block,
                indent: 0,
                flags,
            };
            let text = inline_text(&paragraph.inlines, context, true);
            (!text.is_empty()).then_some((text, Kind::Body))
        }
        Role::Quote => {
            let context = Context {
                mode: Mode::Block,
                indent: 0,
                flags,
            };
            let text = inline_text(&paragraph.inlines, context, true);
            if text.is_empty() {
                return None;
            }
            let quoted = text
                .split('\n')
                .map(|line| format!("> {line}"))
                .collect::<Vec<_>>()
                .join("\n");
            Some((quoted, Kind::Quote))
        }
        Role::Code => {
            let mut raw = String::new();
            raw_text(&paragraph.inlines, &mut raw);
            Some((raw, Kind::Code))
        }
        Role::Title | Role::Heading { .. } => {
            let context = Context {
                mode: Mode::Heading,
                indent: 0,
                flags,
            };
            let text = labelled(
                &paragraph.role,
                inline_text(&paragraph.inlines, context, false),
                false,
            );
            if text.is_empty() {
                return None;
            }
            let level = match paragraph.role {
                Role::Heading { level, .. } => level.saturating_add(lists.heading_shift),
                _ => 1,
            };
            let hashes = "#".repeat(usize::from(level.clamp(1, 6)));
            Some((
                format!("{hashes} {}", guard_closing_hashes(text)),
                Kind::Other,
            ))
        }
        Role::ListItem { depth, marker } => {
            let below_parent = lists.open.last().is_some_and(|(open, _)| open < depth);
            let indent = " ".repeat(lists.indent_for(*depth));
            let prefix = marker_prefix(marker);
            let width = indent.chars().count() + content_column(marker);
            let context = Context {
                mode: Mode::Block,
                indent: width,
                flags,
            };
            let line_start = !matches!(marker, Marker::Label(label) if !label.is_empty());
            let text = inline_text(&paragraph.inlines, context, line_start);
            if text.is_empty() {
                return None;
            }
            lists.open.push((*depth, width));
            let interrupts =
                below_parent && matches!(marker, Marker::Number(number) if *number != 1);
            let kind = if interrupts {
                Kind::NestedList
            } else {
                Kind::List
            };
            Some((format!("{indent}{prefix}{text}"), kind))
        }
    }
}

fn labelled(role: &Role, text: String, in_table: bool) -> String {
    match role {
        Role::Heading {
            label: Some(label), ..
        } if !text.is_empty() => format!("{} {text}", escape(label, in_table, false)),
        _ => text,
    }
}

fn content_column(marker: &Marker) -> usize {
    match marker {
        Marker::Number(number) => number.to_string().len() + 2,
        Marker::Bullet | Marker::Label(_) => 2,
    }
}

fn marker_prefix(marker: &Marker) -> String {
    match marker {
        Marker::Bullet => "- ".to_string(),
        Marker::Number(number) => format!("{number}. "),
        Marker::Label(label) if label.is_empty() => "- ".to_string(),
        Marker::Label(label) => format!("- {} ", escape(label, false, true)),
    }
}

fn guard_closing_hashes(text: String) -> String {
    let trimmed = text.trim_end_matches('#');
    if trimmed.len() == text.len() {
        return text;
    }
    if !trimmed.is_empty() && !trimmed.ends_with([' ', '\t']) {
        return text;
    }
    let run = text.get(trimmed.len()..).unwrap_or_default();
    format!("{trimmed}\\{run}")
}

struct Placement {
    row: usize,
    column: usize,
    content: usize,
    origin: bool,
}

struct Content {
    text: String,
    label: bool,
}

fn placements(table: &Table, flags: RenderFlags) -> (Vec<Placement>, Vec<Content>) {
    let mut placements = Vec::new();
    let mut contents = Vec::new();
    let mut below: Vec<Option<(usize, usize)>> = Vec::new();
    for (row, cells) in table.rows.iter().enumerate() {
        let occupied: Vec<bool> = below.iter().map(Option::is_some).collect();
        let mut previous = None;
        for (column, slot) in below.iter_mut().enumerate() {
            let owner = slot.map(|(owner, _)| owner);
            if let Some(content) = owner.filter(|owner| previous != Some(*owner)) {
                placements.push(Placement {
                    row,
                    column,
                    content,
                    origin: false,
                });
            }
            previous = owner;
            *slot = slot.and_then(|(owner, left)| {
                left.checked_sub(1)
                    .filter(|left| *left > 0)
                    .map(|left| (owner, left))
            });
        }
        while below.last().is_some_and(Option::is_none) {
            below.pop();
        }
        let mut column = 0usize;
        for cell in &cells.cells {
            while occupied.get(column).copied().unwrap_or(false) {
                column = column.saturating_add(1);
            }
            if column >= MAX_GRID_COLUMNS {
                break;
            }
            let owner = contents.len();
            let text = cell_text(cell, flags);
            contents.push(Content {
                label: is_label(cell, &text),
                text,
            });
            placements.push(Placement {
                row,
                column,
                content: owner,
                origin: true,
            });
            let end = column.saturating_add(span(cell)).min(MAX_GRID_COLUMNS);
            let left = row_span(cell).saturating_sub(1);
            if left > 0 {
                if below.len() < end {
                    below.resize(end, None);
                }
                for slot in below.iter_mut().take(end).skip(column) {
                    if slot.is_none() {
                        *slot = Some((owner, left));
                    }
                }
            }
            column = end;
        }
    }
    placements.sort_by_key(|placement| (placement.row, placement.column));
    (placements, contents)
}

struct Grid {
    rows: Vec<Vec<String>>,
    columns: usize,
}

impl Grid {
    fn of(table: &Table, flags: RenderFlags) -> Self {
        let (placements, mut contents) = placements(table, flags);
        let mut starts: Vec<usize> = placements
            .iter()
            .filter(|placement| placement.origin)
            .map(|placement| placement.column)
            .collect();
        starts.sort_unstable();
        starts.dedup();
        let compact = |column: usize| {
            starts
                .partition_point(|start| *start <= column)
                .saturating_sub(1)
                .min(MAX_COLUMNS - 1)
        };
        let mut rows: Vec<Vec<String>> = vec![Vec::new(); table.rows.len()];
        for placement in &placements {
            let Some(content) = contents.get_mut(placement.content) else {
                continue;
            };
            if content.text.is_empty() || !(placement.origin || content.label) {
                continue;
            }
            let Some(slots) = rows.get_mut(placement.row) else {
                continue;
            };
            let index = compact(placement.column);
            if slots.len() <= index {
                slots.resize(index + 1, String::new());
            }
            if let Some(slot) = slots.get_mut(index) {
                if !slot.is_empty() {
                    slot.push_str("<br>");
                    slot.push_str(&content.text);
                } else if content.label {
                    slot.push_str(&content.text);
                } else {
                    *slot = mem::take(&mut content.text);
                }
            }
        }
        Self {
            rows,
            columns: starts.len().min(MAX_COLUMNS),
        }
    }
}

fn render_table(table: &Table, flags: RenderFlags) -> String {
    let grid = Grid::of(table, flags);
    if grid.columns == 0 {
        return String::new();
    }
    let mut lines = Vec::new();
    for (index, row) in grid.rows.iter().enumerate() {
        let mut cells: Vec<&str> = row.iter().map(String::as_str).collect();
        if index == 0 {
            cells.resize(grid.columns, "");
        } else if cells.is_empty() {
            cells.push("");
        }
        lines.push(format!("| {} |", cells.join(" | ")));
        if index == 0 {
            lines.push(format!("| {} |", vec!["---"; grid.columns].join(" | ")));
        }
    }
    lines.join("\n")
}

fn span(cell: &Cell) -> usize {
    usize::try_from(cell.columns)
        .unwrap_or(MAX_GRID_COLUMNS)
        .clamp(1, MAX_GRID_COLUMNS)
}

fn is_label(cell: &Cell, text: &str) -> bool {
    !text.contains("<br>")
        && text.chars().count() <= MAX_LABEL_CHARS
        && !cell.blocks.iter().any(|block| {
            matches!(
                block,
                Block::Table(_)
                    | Block::Paragraph(Paragraph {
                        role: Role::ListItem { .. },
                        ..
                    })
            )
        })
}

fn row_span(cell: &Cell) -> usize {
    usize::try_from(cell.rows).unwrap_or(usize::MAX).max(1)
}

fn cell_text(cell: &Cell, flags: RenderFlags) -> String {
    let context = Context {
        mode: Mode::Cell,
        indent: 0,
        flags,
    };
    let mut out = String::new();
    let mut list = CellList::default();
    let mut after_list = false;
    for block in &cell.blocks {
        let part = match block {
            Block::Paragraph(paragraph) => match &paragraph.role {
                Role::ListItem { depth, marker } => {
                    let text = inline_text(&paragraph.inlines, context, false);
                    if text.is_empty() {
                        continue;
                    }
                    match marker {
                        Marker::Number(number) => list.push(*depth, Some(*number), &text),
                        Marker::Label(label) if !label.is_empty() => {
                            let label = escape(label, true, false);
                            list.push(*depth, None, &format!("{label} {text}"));
                        }
                        Marker::Bullet | Marker::Label(_) => list.push(*depth, None, &text),
                    }
                    continue;
                }
                Role::Code => {
                    let mut raw = String::new();
                    raw_text(&paragraph.inlines, &mut raw);
                    raw.split('\n')
                        .filter(|line| !line.is_empty())
                        .map(|line| code_span(line, true))
                        .collect::<Vec<_>>()
                        .join("<br>")
                }
                Role::Body
                | Role::Continuation { .. }
                | Role::Quote
                | Role::Title
                | Role::Heading { .. } => labelled(
                    &paragraph.role,
                    inline_text(&paragraph.inlines, context, false),
                    true,
                ),
            },
            Block::Table(table) => nested_table_html(table, flags),
            Block::Math(latex) => math_atom(latex, true),
            Block::PageBreak
            | Block::ManualPageBreak
            | Block::ParityBreak(_)
            | Block::SectionEnd
            | Block::Chapter { .. } => continue,
        };
        if part.is_empty() {
            continue;
        }
        if !list.is_empty() {
            out.push_str(&mem::take(&mut list).finish());
            after_list = true;
        }
        if out.is_empty() {
            out = part;
        } else {
            if !after_list {
                out.push_str("<br>");
            }
            out.push_str(&part);
        }
        after_list = false;
    }
    if !list.is_empty() {
        out.push_str(&list.finish());
    }
    out
}

fn nested_table_html(table: &Table, flags: RenderFlags) -> String {
    let mut html = String::from("<table>");
    let mut has_text = false;
    for (index, row) in table.rows.iter().enumerate() {
        let tag = if index == 0 { "th" } else { "td" };
        let rows_left = table.rows.len().saturating_sub(index);
        html.push_str("<tr>");
        for cell in &row.cells {
            let text = cell_text(cell, flags);
            has_text |= !text.is_empty();
            html.push('<');
            html.push_str(tag);
            let columns = span(cell);
            if columns > 1 {
                html.push_str(&format!(" colspan=\"{columns}\""));
            }
            let rows = row_span(cell).min(rows_left);
            if rows > 1 {
                html.push_str(&format!(" rowspan=\"{rows}\""));
            }
            html.push('>');
            html.push_str(&text);
            html.push_str("</");
            html.push_str(tag);
            html.push('>');
        }
        html.push_str("</tr>");
    }
    html.push_str("</table>");
    if has_text { html } else { String::new() }
}

fn render_definitions(document: &Document, heading_shift: u8, flags: RenderFlags) -> String {
    let notes = document
        .notes
        .iter()
        .enumerate()
        .map(|(index, note)| render_note(index, note, heading_shift, flags));
    let comments = document
        .comments
        .iter()
        .enumerate()
        .map(|(index, comment)| render_comment(index, comment, heading_shift, flags));
    let mut out = String::new();
    let mut previous_spanned_blocks = None;
    for (text, spanned_blocks) in notes.chain(comments) {
        if let Some(previous) = previous_spanned_blocks {
            out.push_str(if previous { "\n\n" } else { "\n" });
        }
        out.push_str(&text);
        previous_spanned_blocks = Some(spanned_blocks);
    }
    out
}

fn render_note(index: usize, note: &Note, heading_shift: u8, flags: RenderFlags) -> (String, bool) {
    let label = format!("[^{}]:", index.saturating_add(1));
    let rendered = render_blocks(&note.blocks, heading_shift, flags);
    definition(&label, rendered, Vec::new())
}

fn render_comment(
    index: usize,
    comment: &Comment,
    heading_shift: u8,
    flags: RenderFlags,
) -> (String, bool) {
    let label = format!("[^c{}]:", index.saturating_add(1));
    let author = if comment.resolved && !comment.author.is_empty() {
        format!("{} (resolved)", escape(&comment.author, false, false))
    } else {
        escape(&comment.author, false, false)
    };
    let rendered = with_author(
        &author,
        render_blocks(&comment.blocks, heading_shift, flags),
    );
    let replies = comment
        .replies
        .iter()
        .filter_map(|reply| {
            let author = escape(&reply.author, false, false);
            let mut parts = Blocks::default();
            for (text, kind) in
                with_author(&author, render_blocks(&reply.blocks, heading_shift, flags))
            {
                parts.push(&text, kind);
            }
            (!parts.is_empty()).then(|| parts.take())
        })
        .collect();
    definition(&label, rendered, replies)
}

fn render_blocks(blocks: &[Block], heading_shift: u8, flags: RenderFlags) -> Vec<(String, Kind)> {
    let mut lists = Layout {
        open: Vec::new(),
        heading_shift,
    };
    blocks
        .iter()
        .filter_map(|block| render_block(block, &mut lists, flags))
        .collect()
}

fn with_author(author: &str, mut rendered: Vec<(String, Kind)>) -> Vec<(String, Kind)> {
    if author.is_empty() {
        return rendered;
    }
    let prefix = format!("**{author}**:");
    match rendered.first_mut() {
        Some((text, Kind::Body)) => *text = format!("{prefix} {text}"),
        _ => rendered.insert(0, (prefix, Kind::Body)),
    }
    rendered
}

fn definition(
    label: &str,
    mut rendered: Vec<(String, Kind)>,
    extra: Vec<String>,
) -> (String, bool) {
    let spanned_blocks = rendered.len() > 1 || !extra.is_empty();
    let first = match rendered.first() {
        Some((_, Kind::Body)) => Some(rendered.remove(0).0),
        _ => None,
    };
    let mut rest = Blocks::default();
    for (text, kind) in &rendered {
        rest.push(text, *kind);
    }
    for text in &extra {
        rest.push(text, Kind::Other);
    }
    let rest_empty = rest.is_empty();
    let rest = rest.take();
    let text = match (first, rest_empty) {
        (Some(first), true) => format!("{label} {}", indent_lines(&first, true)),
        (Some(first), false) => format!(
            "{label} {}\n\n{}",
            indent_lines(&first, true),
            indent_lines(&rest, false)
        ),
        (None, true) => label.to_string(),
        (None, false) => format!("{label}\n{}", indent_lines(&rest, false)),
    };
    (text, spanned_blocks)
}

fn indent_lines(text: &str, skip_first: bool) -> String {
    text.split('\n')
        .enumerate()
        .map(|(index, line)| {
            if (index == 0 && skip_first) || line.is_empty() {
                line.to_string()
            } else {
                format!("{NOTE_INDENT}{line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn raw_text(inlines: &[Inline], out: &mut String) {
    for inline in inlines {
        match inline {
            Inline::Text { text, .. } => {
                out.push_str(&text.replace("\r\n", "\n").replace('\r', "\n"))
            }
            Inline::LineBreak => out.push('\n'),
            Inline::Anchor(_) => {}
            Inline::Ruby { base, .. } => out.push_str(base),
            Inline::NoteRef(index) => out.push_str(&format!("[^{}]", index.saturating_add(1))),
            Inline::CommentRef(index) => {
                out.push_str(&format!("[^c{}]", index.saturating_add(1)));
            }
            Inline::Page(field) => out.push(slot_of(*field)),
            Inline::Math { latex, .. } => out.push_str(latex),
            Inline::Link { inlines, .. } => raw_text(inlines, out),
            Inline::Image { .. } => {}
        }
    }
}

fn code_span(text: &str, in_table: bool) -> String {
    let ticks = "`".repeat(longest_backtick_run(text).saturating_add(1));
    let content = if in_table {
        text.replace('|', "\\|")
    } else {
        text.to_string()
    };
    let pad = if content.starts_with([' ', '`']) || content.ends_with([' ', '`']) {
        " "
    } else {
        ""
    };
    format!("{ticks}{pad}{content}{pad}{ticks}")
}

fn inline_text(inlines: &[Inline], context: Context, line_start: bool) -> String {
    let mut pieces = Vec::new();
    flatten(inlines, context, false, &mut pieces);
    trim_edges(&mut pieces);
    render_pieces(&pieces, context, line_start)
}

fn flatten<'t>(
    inlines: &'t [Inline],
    context: Context,
    in_link: bool,
    pieces: &mut Vec<Piece<'t>>,
) {
    for inline in inlines {
        match inline {
            Inline::Text { text, style } => push_text(text, style.clone(), pieces),
            Inline::LineBreak => pieces.push(Piece::Break),
            Inline::Ruby { base, reading } => {
                let in_table = context.mode == Mode::Cell;
                let flat = |text: &str| escape(&text.replace(['\r', '\n'], " "), in_table, false);
                pieces.push(Piece::Atom(format!(
                    "<ruby>{}<rt>{}</rt></ruby>",
                    flat(base),
                    flat(reading)
                )));
            }
            Inline::Anchor(name) => pieces.push(Piece::Atom(format!("<a id=\"{name}\"></a>"))),
            Inline::NoteRef(index) => {
                pieces.push(Piece::Atom(format!("[^{}]", index.saturating_add(1))));
            }
            Inline::CommentRef(index) => {
                pieces.push(Piece::Atom(format!("[^c{}]", index.saturating_add(1))));
            }
            Inline::Page(field) => pieces.push(Piece::Atom(slot_of(*field).to_string())),
            Inline::Math { latex, display } => {
                if *display && context.mode == Mode::Block && !in_link {
                    pieces.push(Piece::Display(latex.clone()));
                } else {
                    let atom = math_atom(latex, context.mode == Mode::Cell);
                    if matches!(pieces.last(), Some(Piece::Math(_))) {
                        push_text(" ", TextStyle::default(), pieces);
                    }
                    pieces.push(Piece::Math(atom));
                }
            }
            Inline::Image { alt, target } => {
                pieces.push(Piece::Atom(image_atom(alt, target.as_ref(), context)));
            }
            Inline::Link { target, inlines } => {
                if in_link {
                    flatten(inlines, context, true, pieces);
                } else if let Some(atom) = link_atom(target, inlines, context) {
                    pieces.push(Piece::Atom(atom));
                }
            }
        }
    }
}

fn push_text<'t>(text: &'t str, style: TextStyle, pieces: &mut Vec<Piece<'t>>) {
    let style = if style.code {
        TextStyle {
            code: true,
            ..TextStyle::default()
        }
    } else {
        style
    };
    let mut rest = text;
    while let Some(at) = rest.find(['\r', '\n']) {
        push_segment(rest.get(..at).unwrap_or_default(), style.clone(), pieces);
        pieces.push(Piece::Break);
        let after = rest.get(at..).unwrap_or_default();
        let ending = if after.starts_with("\r\n") { 2 } else { 1 };
        rest = after.get(ending..).unwrap_or_default();
    }
    push_segment(rest, style, pieces);
}

fn push_segment<'t>(segment: &'t str, style: TextStyle, pieces: &mut Vec<Piece<'t>>) {
    if segment.is_empty() {
        return;
    }
    if let Some(Piece::Text {
        text,
        style: previous,
    }) = pieces.last_mut()
        && *previous == style
    {
        text.to_mut().push_str(segment);
        return;
    }
    pieces.push(Piece::Text {
        text: Cow::Borrowed(segment),
        style,
    });
}

/// A run of text as inline HTML, when the style carries anything a plain run does not.
/// With no style to write, or when styles are off, this is the text itself, so the
/// default rendering stays byte-for-byte the plain Markdown.
fn style_span(text: &str, style: &TextStyle, in_table: bool) -> String {
    let mut decls = Vec::new();
    if style.bold {
        decls.push("font-weight:bold".to_string());
    }
    if style.italic {
        decls.push("font-style:italic".to_string());
    }
    if style.strike {
        decls.push("text-decoration:line-through".to_string());
    }
    if style.underline {
        decls.push("text-decoration:underline".to_string());
    }
    if let Some(size) = style.font_size {
        decls.push(format!("font-size:{}pt", size / 2));
    }
    if let Some(font) = &style.font_family {
        decls.push(format!(
            "font-family:\"{}\"",
            font.replace('\\', "\\\\").replace('"', "\\\"")
        ));
    }
    if let Some(color) = &style.color {
        decls.push(format!("color:{color}"));
    }
    let background = style
        .shading
        .clone()
        .or_else(|| style.highlight.then(|| "FFFF00".to_string()));
    if let Some(background) = background {
        decls.push(format!("background-color:{background}"));
    }
    if let Some(spacing) = style.letter_spacing {
        decls.push(format!("letter-spacing:{}pt", spacing as f64 / 20.0));
    }
    if decls.is_empty() {
        return escape(text, in_table, false);
    }
    format!(
        "<span style=\"{}\">{}</span>",
        decls.join(";"),
        escape(text, in_table, false)
    )
}

fn is_blank(piece: &Piece) -> bool {
    match piece {
        Piece::Break => true,
        Piece::Text { text, .. } => text.trim().is_empty(),
        Piece::Atom(_) | Piece::Math(_) | Piece::Display(_) => false,
    }
}

fn trim_edges(pieces: &mut Vec<Piece<'_>>) {
    while pieces.last().is_some_and(is_blank) {
        pieces.pop();
    }
    let leading = pieces.iter().take_while(|piece| is_blank(piece)).count();
    pieces.drain(..leading);
    if let Some(Piece::Text { text, .. }) = pieces.first_mut() {
        trim_cow(text, str::trim_start);
    }
    if let Some(Piece::Text { text, .. }) = pieces.last_mut() {
        trim_cow(text, str::trim_end);
    }
}

fn trim_cow(text: &mut Cow<'_, str>, trim: fn(&str) -> &str) {
    match text {
        Cow::Borrowed(borrowed) => *borrowed = trim(borrowed),
        Cow::Owned(owned) => {
            let kept = trim(owned);
            if kept.len() != owned.len() {
                *owned = kept.to_string();
            }
        }
    }
}

fn render_pieces(pieces: &[Piece<'_>], context: Context, line_start: bool) -> String {
    let in_table = context.mode == Mode::Cell;
    let mut out = String::new();
    let mut at_line_start = line_start;
    let mut skip_space = false;
    let mut break_at = None;
    let mut after_display = false;
    let mut pending: Option<(TextStyle, String)> = None;
    for piece in pieces {
        if let Some((style, text)) = pending.take() {
            out.push_str(&style_span(&text, &style, in_table));
        }
        if after_display {
            match piece {
                Piece::Break => continue,
                Piece::Text { text, .. } if text.trim().is_empty() => continue,
                Piece::Text { .. } | Piece::Atom(_) | Piece::Math(_) => {
                    out.push_str("\n\n");
                    out.push_str(&" ".repeat(context.indent));
                    at_line_start = true;
                    after_display = false;
                }
                Piece::Display(_) => {}
            }
        }
        match piece {
            Piece::Text { text, style } => {
                let mut style = style.clone();
                if context.mode == Mode::Heading {
                    // A heading already reads as emphasized through its hashes; bold
                    // inside it only adds noise.
                    style.bold = false;
                }
                let text = if at_line_start || skip_space {
                    text.trim_start()
                } else {
                    text.as_ref()
                };
                if text.is_empty() {
                    continue;
                }
                skip_space = false;
                break_at = None;
                let core = text.trim();
                if core.is_empty() {
                    out.push_str(text);
                    continue;
                }
                if context.flags.include_styles {
                    match &pending {
                        Some((previous, _)) if *previous == style => {
                            pending.as_mut().unwrap().1.push_str(core);
                        }
                        _ => {
                            pending = Some((style, core.to_string()));
                            at_line_start = false;
                        }
                    }
                    continue;
                }
                let lead_length = text.len().saturating_sub(text.trim_start().len());
                let trail_start = lead_length.saturating_add(core.len());
                out.push_str(text.get(..lead_length).unwrap_or_default());
                if style.code {
                    out.push_str(&code_span(core, in_table));
                } else {
                    let (open, close) = delimiters(style);
                    open.iter().for_each(|part| out.push_str(part));
                    let escape_start =
                        at_line_start && open.iter().all(|part| part.is_empty()) && !in_table;
                    escape_into(&mut out, core, in_table, escape_start);
                    close.iter().for_each(|part| out.push_str(part));
                }
                out.push_str(text.get(trail_start..).unwrap_or_default());
                at_line_start = false;
            }
            Piece::Break => {
                if !at_line_start {
                    out.truncate(out.trim_end().len());
                }
                match context.mode {
                    Mode::Block => {
                        break_at = Some(out.len());
                        out.push_str("\\\n");
                        out.push_str(&" ".repeat(context.indent));
                        at_line_start = true;
                    }
                    Mode::Heading => {
                        out.push(' ');
                        skip_space = true;
                    }
                    Mode::Cell => {
                        out.push_str("<br>");
                        skip_space = true;
                    }
                }
            }
            Piece::Atom(atom) | Piece::Math(atom) => {
                if atom.starts_with('[') && out.ends_with('!') {
                    out.pop();
                    out.push_str("\\!");
                }
                out.push_str(atom);
                at_line_start = false;
                skip_space = false;
                break_at = None;
            }
            Piece::Display(latex) => {
                if let Some(at) = break_at.take() {
                    out.truncate(at);
                }
                out.truncate(out.trim_end().len());
                let indent = " ".repeat(context.indent);
                if !out.is_empty() {
                    out.push_str("\n\n");
                    out.push_str(&indent);
                }
                if context.flags.emit_math_blocks {
                    out.push_str("$$\n");
                    out.push_str(&indent);
                    out.push_str(latex);
                    out.push('\n');
                    out.push_str(&indent);
                    out.push_str("$$");
                } else {
                    out.push_str(&latex_to_plain(latex));
                }
                at_line_start = false;
                skip_space = false;
                after_display = true;
            }
        }
    }
    if let Some((style, text)) = pending {
        out.push_str(&style_span(&text, &style, in_table));
    }
    out
}

fn delimiters(style: TextStyle) -> ([&'static str; 6], [&'static str; 6]) {
    let stars = match (style.bold, style.italic) {
        (true, true) => "***",
        (true, false) => "**",
        (false, true) => "*",
        (false, false) => "",
    };
    let strike = if style.strike { "~~" } else { "" };
    let (under, over) = if style.underline {
        ("<u>", "</u>")
    } else {
        ("", "")
    };
    let (mark, unmark) = if style.highlight {
        ("<mark>", "</mark>")
    } else {
        ("", "")
    };
    let (small, large) = if style.small_caps {
        (r#"<span style="font-variant: small-caps">"#, "</span>")
    } else {
        ("", "")
    };
    let (raise, lower) = match style.vertical {
        Vertical::Baseline => ("", ""),
        Vertical::Superscript => ("<sup>", "</sup>"),
        Vertical::Subscript => ("<sub>", "</sub>"),
    };
    (
        [strike, stars, under, mark, small, raise],
        [lower, large, unmark, over, stars, strike],
    )
}

fn link_atom(target: &str, inlines: &[Inline], context: Context) -> Option<String> {
    let mut pieces = Vec::new();
    flatten(inlines, context, true, &mut pieces);
    trim_edges(&mut pieces);
    let mut label = render_pieces(&pieces, context, false);
    if label.is_empty() {
        if target.is_empty() {
            return None;
        }
        let flat = target.replace(['\r', '\n'], " ");
        label = escape(&flat, context.mode == Mode::Cell, false);
    }
    Some(format!(
        "[{label}]({})",
        destination(target, context.mode == Mode::Cell)
    ))
}

fn math_atom(latex: &str, in_table: bool) -> String {
    if in_table {
        format!("${}$", latex.replace('|', "\\|"))
    } else {
        format!("${latex}$")
    }
}

fn image_atom(alt: &str, target: Option<&ImageTarget>, context: Context) -> String {
    if context.flags.image_strategy == ImageStrategy::Omit {
        return String::new();
    }
    let in_table = context.mode == Mode::Cell;
    let flat = alt.replace(['\r', '\n'], " ");
    let alt = escape(&flat, in_table, false);
    match target {
        Some(ImageTarget::Embedded(index)) => {
            format!("![{alt}][{PICTURE_OPEN}{index}{PICTURE_CLOSE}]")
        }
        Some(ImageTarget::External(url) | ImageTarget::Part(url)) => {
            format!("![{alt}]({})", destination(url, in_table))
        }
        None => format!("![{alt}]()"),
    }
}

/// Degrades LaTeX to readable plain text: `\frac{a}{b}` becomes `a/b`, `\cdot` becomes
/// `·`, and a command the reader does not know is dropped while its argument is kept.
fn latex_to_plain(latex: &str) -> String {
    let chars: Vec<char> = latex.chars().collect();
    let mut out = String::with_capacity(latex.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c != '\\' {
            out.push(c);
            i += 1;
            continue;
        }
        i += 1;
        if i >= chars.len() {
            break;
        }
        if chars[i] == '\\' {
            // A LaTeX row break.
            out.push('\n');
            i += 1;
            continue;
        }
        let name: String = chars[i..]
            .iter()
            .take_while(|c| c.is_ascii_alphabetic())
            .collect();
        if name.is_empty() {
            // An escaped single character such as \{ or \%.
            out.push(chars[i]);
            i += 1;
            continue;
        }
        i += name.len();
        match name.as_str() {
            "frac" => {
                let Some(numerator) = take_braced(&chars, &mut i) else {
                    continue;
                };
                out.push_str(&numerator);
                out.push('/');
                if let Some(denominator) = take_braced(&chars, &mut i) {
                    out.push_str(&denominator);
                }
            }
            "sqrt" => {
                out.push('√');
                if let Some(arg) = take_braced(&chars, &mut i) {
                    out.push_str(&arg);
                }
            }
            "cdot" | "cdotp" | "times" => out.push('·'),
            "," | ";" | ":" | "!" | "quad" | "qquad" | " " => out.push(' '),
            "text" | "mathrm" | "mathit" | "mathbf" | "mathsf" | "mathtt" | "hbox" | "mbox"
            | "textbf" | "textit" | "textrm" | "textup" => {
                if let Some(arg) = take_braced(&chars, &mut i) {
                    out.push_str(&arg);
                }
            }
            _ => {
                // An unknown command: drop the name, keep what it governs.
                if chars.get(i) == Some(&'{') {
                    if let Some(arg) = take_braced(&chars, &mut i) {
                        out.push_str(&arg);
                    }
                }
            }
        }
    }
    out.replace('$', "")
}

/// Reads one `{…}` group, with its nesting, leaving the index just after it.
fn take_braced(chars: &[char], i: &mut usize) -> Option<String> {
    if chars.get(*i) != Some(&'{') {
        return None;
    }
    let mut depth = 0;
    let mut text = String::new();
    while *i < chars.len() {
        let c = chars[*i];
        *i += 1;
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(text);
                }
            }
            _ => text.push(c),
        }
    }
    None
}

fn number_pictures(text: String) -> Rendered {
    if !text.contains(PICTURE_OPEN) {
        return Rendered {
            text,
            pictures: Vec::new(),
        };
    }
    let mut out = String::with_capacity(text.len());
    let mut labels: HashMap<usize, usize> = HashMap::new();
    let mut pictures = Vec::new();
    let mut rest = text.as_str();
    while let Some(start) = rest.find(PICTURE_OPEN) {
        out.push_str(rest.get(..start).unwrap_or_default());
        let after = rest
            .get(start.saturating_add(PICTURE_OPEN.len_utf8())..)
            .unwrap_or_default();
        let (digits, tail) = after.split_once(PICTURE_CLOSE).unwrap_or((after, ""));
        rest = tail;
        let Ok(index) = digits.parse::<usize>() else {
            continue;
        };
        let label = *labels.entry(index).or_insert_with(|| {
            pictures.push(index);
            pictures.len()
        });
        out.push_str(&format!("image-{label}"));
    }
    out.push_str(rest);
    Rendered {
        text: out,
        pictures,
    }
}

fn destination(target: &str, in_table: bool) -> String {
    let wrap = target.contains([' ', '(', ')', '<', '>']);
    let mut out = String::new();
    for character in target.chars() {
        match character {
            '<' if wrap => out.push_str("%3C"),
            '>' if wrap => out.push_str("%3E"),
            '\\' => out.push_str("%5C"),
            '\n' => out.push_str("%0A"),
            '\r' => out.push_str("%0D"),
            '\t' => out.push_str("%09"),
            '|' if in_table => out.push_str("\\|"),
            other => out.push(other),
        }
    }
    if wrap { format!("<{out}>") } else { out }
}

fn escape(text: &str, in_table: bool, line_start: bool) -> String {
    let mut out = String::with_capacity(text.len());
    escape_into(&mut out, text, in_table, line_start);
    out
}

fn escape_into(out: &mut String, text: &str, in_table: bool, line_start: bool) {
    out.reserve(text.len());
    let leading_digits = text.bytes().take_while(u8::is_ascii_digit).count();
    for (index, character) in text.char_indices() {
        let rest = text
            .get(index.saturating_add(character.len_utf8())..)
            .unwrap_or_default();
        let needs_escape = match character {
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '~' | '$' => true,
            '|' => in_table,
            '!' => rest.starts_with('['),
            '&' => starts_entity(rest),
            '#' | '+' | '-' | '=' => line_start && index == 0,
            '.' | ')' => {
                line_start
                    && leading_digits > 0
                    && index == leading_digits
                    && rest.chars().next().is_none_or(char::is_whitespace)
            }
            _ => false,
        };
        if needs_escape {
            out.push('\\');
        }
        out.push(character);
    }
}

fn starts_entity(rest: &str) -> bool {
    let body = match rest.strip_prefix('#') {
        Some(numeric) => numeric.strip_prefix(['x', 'X']).unwrap_or(numeric),
        None => {
            if !rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
                return false;
            }
            rest
        }
    };
    let name_length = body
        .find(|c: char| !c.is_ascii_alphanumeric())
        .unwrap_or(body.len());
    name_length > 0
        && body
            .get(name_length..)
            .is_some_and(|tail| tail.starts_with(';'))
}

#[cfg(test)]
#[path = "markdown.test.rs"]
mod tests;
