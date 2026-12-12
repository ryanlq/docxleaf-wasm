use std::collections::HashMap;
use std::mem;

use crate::grid::CellShape;
use crate::grid::Merge;
use crate::grid::Nest;
use crate::grid::RowShape;
use crate::limits::Limits;
use crate::model::Block;
use crate::model::Inline;
use crate::model::Marker;
use crate::model::Note;
use crate::model::NoteKind;
use crate::model::Paragraph;
use crate::model::Role;
use crate::model::TextStyle;
use crate::model::Vertical;
use crate::pages;
use crate::symbols;
use crate::xml::is_document_char;

const MAX_WORD: usize = 32;
const MAX_DIGITS: usize = 10;
const MAX_HEADING: u8 = 6;
const MAX_LEVEL: u8 = 8;
const BODY_OUTLINE: u8 = 9;
const LEVELS_PER_TABLE: usize = 3;

const SKIPPED: &[&[u8]] = &[
    b"colortbl",
    b"info",
    b"listtable",
    b"listoverridetable",
    b"revtbl",
    b"rsidtbl",
    b"header",
    b"headerl",
    b"headerr",
    b"headerf",
    b"footer",
    b"footerl",
    b"footerr",
    b"footerf",
    b"annotation",
    b"atnid",
    b"atnauthor",
    b"atndate",
    b"atnref",
    b"atnparent",
    b"xe",
    b"tc",
    b"tcn",
    b"txe",
    b"pnseclvl",
    b"pntxta",
    b"pntxtb",
    b"template",
    b"filetbl",
    b"docvar",
    b"userprops",
    b"objdata",
    b"objclass",
    b"objname",
    b"nonshppict",
    b"shprslt",
    b"sp",
    b"sn",
    b"sv",
    b"bkmkstart",
    b"bkmkend",
    b"formfield",
    b"datafield",
    b"pgdsctbl",
    b"latentstyles",
    b"themedata",
    b"colorschememapping",
    b"datastore",
    b"xmlnstbl",
    b"generator",
    b"mmathPr",
    b"pict",
];

const KNOWN_STARRED: &[&[u8]] = &[
    b"fldinst",
    b"shpinst",
    b"shppict",
    b"nesttableprops",
    b"listtext",
    b"pntext",
    b"shptxt",
];

pub(crate) struct Chunk {
    pub(crate) blocks: Vec<Block>,
    pub(crate) notes: Vec<Note>,
}

pub(crate) fn is_rtf(bytes: &[u8]) -> bool {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    bytes.trim_ascii_start().starts_with(b"{\\rtf")
}

pub(crate) fn read(bytes: &[u8], limits: &Limits) -> Chunk {
    let mut reader = Reader::new(limits.max_depth);
    reader.run(bytes);
    reader.finish()
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Target {
    #[default]
    Text,
    Skip,
    Instruction,
    Marker,
    Fonts,
    Styles,
    Style,
}

#[derive(Clone, Copy, Default)]
struct Layout {
    style: i32,
    outline: Option<u8>,
    list: bool,
    level: u8,
    in_table: bool,
    nesting: u32,
}

impl Layout {
    fn table_level(&self) -> usize {
        if self.in_table || self.nesting > 0 {
            usize::try_from(self.nesting.max(1)).unwrap_or(usize::MAX)
        } else {
            0
        }
    }
}

#[derive(Clone, Default)]
struct Group {
    target: Target,
    style: TextStyle,
    hidden: bool,
    font: Option<i32>,
    skip_after_unicode: u32,
    layout: Layout,
    nested_rows: bool,
}

#[derive(Default)]
struct Font {
    name: String,
    page: Option<u32>,
}

#[derive(Default)]
struct PendingStyle {
    number: Option<i32>,
    paragraph: bool,
    outline: Option<u8>,
    name: String,
    named: bool,
}

struct StyleInfo {
    name: String,
    outline: Option<u8>,
}

#[derive(Default)]
struct Flow {
    blocks: Vec<Block>,
    inlines: Vec<Inline>,
    text: String,
    text_style: TextStyle,
    marker: String,
    tables: Nest,
    note: Option<usize>,
    depth: usize,
}

impl Flow {
    fn flush_text(&mut self) {
        if !self.text.is_empty() {
            self.inlines.push(Inline::Text {
                text: mem::take(&mut self.text),
                style: self.text_style.clone(),
            });
        }
    }

    fn push_char(&mut self, character: char, style: TextStyle) {
        if style != self.text_style {
            self.flush_text();
            self.text_style = style;
        }
        self.text.push(character);
    }

    fn push_inline(&mut self, inline: Inline) {
        self.flush_text();
        self.inlines.push(inline);
    }
}

struct Field {
    depth: usize,
    instruction: String,
    result: Option<(usize, u64)>,
}

struct Reader {
    max_depth: usize,
    groups: Vec<Group>,
    group: Group,
    overflow: usize,
    starred: bool,
    fallback: u32,
    high_surrogate: Option<u16>,
    default_page: u32,
    default_font: Option<i32>,
    fonts: HashMap<i32, Font>,
    font: Option<(i32, Font)>,
    styles: HashMap<i32, StyleInfo>,
    style: PendingStyle,
    shapes: Vec<RowShape>,
    next_shape: CellShape,
    flows: Vec<Flow>,
    notes: Vec<Note>,
    fields: Vec<Field>,
    paragraphs: u64,
}

impl Reader {
    fn new(max_depth: usize) -> Self {
        Self {
            max_depth,
            groups: Vec::new(),
            group: Group {
                skip_after_unicode: 1,
                ..Group::default()
            },
            overflow: 0,
            starred: false,
            fallback: 0,
            high_surrogate: None,
            default_page: 1252,
            default_font: None,
            fonts: HashMap::new(),
            font: None,
            styles: HashMap::new(),
            style: PendingStyle::default(),
            shapes: Vec::new(),
            next_shape: CellShape::default(),
            flows: vec![Flow::default()],
            notes: Vec::new(),
            fields: Vec::new(),
            paragraphs: 0,
        }
    }

    fn run(&mut self, bytes: &[u8]) {
        let mut at = 0;
        while let Some(&byte) = bytes.get(at) {
            at += 1;
            match byte {
                b'{' => self.open(),
                b'}' => self.close(),
                b'\\' => at = self.escape(bytes, at),
                b'\r' | b'\n' | 0 => {}
                _ => self.byte(byte),
            }
        }
    }

    fn escape(&mut self, bytes: &[u8], mut at: usize) -> usize {
        let Some(&first) = bytes.get(at) else {
            return at;
        };
        if !first.is_ascii_alphabetic() {
            at += 1;
            match first {
                b'\'' => {
                    let hex = bytes.get(at..at + 2).and_then(|pair| {
                        std::str::from_utf8(pair)
                            .ok()
                            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
                    });
                    if let Some(value) = hex {
                        at += 2;
                        self.byte(value);
                    }
                }
                b'*' => self.starred = true,
                b'~' => self.symbol('\u{a0}'),
                b'_' => self.symbol('-'),
                b'\r' | b'\n' => self.control(b"par", None),
                b'\\' | b'{' | b'}' => self.byte(first),
                _ => {}
            }
            return at;
        }
        let start = at;
        while bytes
            .get(at)
            .is_some_and(|byte| byte.is_ascii_alphabetic() && at - start < MAX_WORD)
        {
            at += 1;
        }
        let word = bytes.get(start..at).unwrap_or_default();
        let negative =
            bytes.get(at) == Some(&b'-') && bytes.get(at + 1).is_some_and(u8::is_ascii_digit);
        if negative {
            at += 1;
        }
        let digits = at;
        while bytes
            .get(at)
            .is_some_and(|byte| byte.is_ascii_digit() && at - digits < MAX_DIGITS)
        {
            at += 1;
        }
        let parameter = std::str::from_utf8(bytes.get(digits..at).unwrap_or_default())
            .ok()
            .and_then(|digits| digits.parse::<i64>().ok())
            .map(|value| {
                let value = if negative { -value } else { value };
                i32::try_from(value).unwrap_or(if negative { i32::MIN } else { i32::MAX })
            });
        if bytes.get(at) == Some(&b' ') {
            at += 1;
        }
        if word == b"bin" {
            let length = usize::try_from(parameter.unwrap_or(0).max(0)).unwrap_or(0);
            return at.saturating_add(length).min(bytes.len());
        }
        self.control(word, parameter);
        at
    }

    fn open(&mut self) {
        self.fallback = 0;
        if self.groups.len() >= self.max_depth {
            self.overflow += 1;
            return;
        }
        self.groups.push(self.group.clone());
        if self.group.target == Target::Styles {
            self.group.target = Target::Style;
            self.style = PendingStyle {
                paragraph: true,
                ..PendingStyle::default()
            };
        }
    }

    fn close(&mut self) {
        self.fallback = 0;
        self.starred = false;
        if self.overflow > 0 {
            self.overflow -= 1;
            return;
        }
        let Some(outer) = self.groups.pop() else {
            return;
        };
        if self.group.target == Target::Fonts {
            self.end_font();
        }
        if self.group.target == Target::Style && outer.target == Target::Styles {
            self.end_style();
        }
        let depth = self.groups.len() + 1;
        if self.fields.last().is_some_and(|field| field.depth == depth) {
            self.end_field();
        }
        if self.flows.len() > 1 && self.flows.last().is_some_and(|flow| flow.depth == depth) {
            self.end_note();
        }
        self.group = outer;
    }

    fn control(&mut self, word: &[u8], parameter: Option<i32>) {
        self.fallback = 0;
        if mem::take(&mut self.starred) && !KNOWN_STARRED.contains(&word) {
            self.group.target = Target::Skip;
            return;
        }
        if self.group.target == Target::Skip {
            return;
        }
        if word == b"pict" && self.group.target == Target::Text {
            self.image();
        }
        if SKIPPED.contains(&word) {
            self.group.target = Target::Skip;
            return;
        }
        let on = parameter.is_none_or(|value| value != 0);
        let number = parameter.unwrap_or(0);
        match self.group.target {
            Target::Fonts => return self.font_word(word, number),
            Target::Styles | Target::Style => return self.style_word(word, number),
            _ => {}
        }
        match word {
            b"fonttbl" => self.group.target = Target::Fonts,
            b"stylesheet" => self.group.target = Target::Styles,
            b"ansi" => self.default_page = 1252,
            b"mac" => self.default_page = 10000,
            b"pc" => self.default_page = 437,
            b"pca" => self.default_page = 850,
            b"ansicpg" => self.default_page = u32::try_from(number).unwrap_or(1252),
            b"deff" => self.default_font = Some(number),
            b"f" => self.group.font = Some(number),
            b"uc" => self.group.skip_after_unicode = u32::try_from(number).unwrap_or(1),
            b"u" => self.unicode(number),
            b"plain" => {
                self.group.style = TextStyle::default();
                self.group.hidden = false;
                self.group.font = None;
            }
            b"b" => self.group.style.bold = on,
            b"i" => self.group.style.italic = on,
            b"strike" | b"striked" => self.group.style.strike = on,
            b"ulnone" => self.group.style.underline = false,
            b"ulc" => {}
            b"super" => self.group.style.vertical = Vertical::Superscript,
            b"sub" => self.group.style.vertical = Vertical::Subscript,
            b"nosupersub" => self.group.style.vertical = Vertical::Baseline,
            b"caps" => self.group.style.caps = on,
            b"scaps" => self.group.style.small_caps = on,
            b"highlight" => self.group.style.highlight = number > 0,
            b"v" | b"deleted" => self.group.hidden = on,
            b"pard" => {
                self.group.layout = Layout::default();
            }
            b"s" => self.group.layout.style = number,
            b"outlinelevel" => {
                self.group.layout.outline = u8::try_from(number)
                    .ok()
                    .filter(|level| *level < BODY_OUTLINE);
            }
            b"ls" => self.group.layout.list = number > 0,
            b"ilvl" => self.group.layout.level = u8::try_from(number).unwrap_or(0).min(MAX_LEVEL),
            b"intbl" => self.group.layout.in_table = true,
            b"itap" => {
                let deepest = u32::try_from(self.max_depth / LEVELS_PER_TABLE)
                    .unwrap_or(u32::MAX)
                    .max(1);
                self.group.layout.nesting = u32::try_from(number).unwrap_or(0).min(deepest);
            }
            b"par" => self.end_paragraph(None),
            b"line" => self.inline(Inline::LineBreak),
            b"tab" => self.symbol('\t'),
            b"emdash" => self.symbol('\u{2014}'),
            b"endash" => self.symbol('\u{2013}'),
            b"bullet" => self.symbol('\u{2022}'),
            b"lquote" => self.symbol('\u{2018}'),
            b"rquote" => self.symbol('\u{2019}'),
            b"ldblquote" => self.symbol('\u{201C}'),
            b"rdblquote" => self.symbol('\u{201D}'),
            b"emspace" | b"enspace" | b"qmspace" => self.symbol(' '),
            b"cell" => self.end_cell(1),
            b"nestcell" => self.end_cell(self.group.layout.table_level().max(2)),
            b"row" => self.end_row(1),
            b"nestrow" => self.end_row(self.group.layout.table_level().max(2)),
            b"nesttableprops" => self.group.nested_rows = true,
            b"trowd" => {
                let level = self.shape_level();
                *self.shapes_at(level) = RowShape::default();
                self.next_shape = CellShape::default();
            }
            b"trleft" => {
                let level = self.shape_level();
                self.shapes_at(level).left = number;
            }
            b"clmgf" => self.next_shape.across = Merge::First,
            b"clmrg" => self.next_shape.across = Merge::Continue,
            b"clvmgf" => self.next_shape.down = Merge::First,
            b"clvmrg" => self.next_shape.down = Merge::Continue,
            b"cellx" => {
                let level = self.shape_level();
                let mut shape = mem::take(&mut self.next_shape);
                shape.right = Some(number);
                self.shapes_at(level).cells.push(shape);
            }
            b"field" => self.fields.push(Field {
                depth: self.groups.len(),
                instruction: String::new(),
                result: None,
            }),
            b"fldinst" => self.group.target = Target::Instruction,
            b"fldrslt" => self.start_result(),
            b"listtext" | b"pntext" => {
                if let Some(flow) = self.flows.last_mut() {
                    flow.marker.clear();
                }
                self.group.target = Target::Marker;
            }
            b"footnote" => self.start_note(),
            b"ftnalt" => {
                if let Some(index) = self.flows.last().and_then(|flow| flow.note)
                    && let Some(note) = self.notes.get_mut(index)
                {
                    note.kind = NoteKind::Endnote;
                }
            }
            _ => {
                if word.starts_with(b"ul") {
                    self.group.style.underline = on;
                }
            }
        }
    }

    fn font_word(&mut self, word: &[u8], number: i32) {
        match word {
            b"f" => {
                self.end_font();
                self.font = Some((number, Font::default()));
            }
            b"fcharset" => {
                if let Some((_, font)) = self.font.as_mut() {
                    font.page = font
                        .page
                        .or_else(|| page_of_charset(number, self.default_page));
                }
            }
            b"cpg" => {
                if let Some((_, font)) = self.font.as_mut() {
                    font.page = u32::try_from(number).ok();
                }
            }
            _ => {}
        }
    }

    fn end_font(&mut self) {
        if let Some((number, mut font)) = self.font.take() {
            font.name = font.name.trim().to_string();
            self.fonts.entry(number).or_insert(font);
        }
    }

    fn style_word(&mut self, word: &[u8], number: i32) {
        match word {
            b"s" => {
                self.style.number = Some(number);
                self.style.paragraph = true;
            }
            b"cs" | b"ds" | b"ts" | b"tsrowd" => self.style.paragraph = false,
            b"outlinelevel" => {
                self.style.outline = u8::try_from(number)
                    .ok()
                    .filter(|level| *level < BODY_OUTLINE);
            }
            _ => {}
        }
    }

    fn end_style(&mut self) {
        let style = mem::take(&mut self.style);
        if style.paragraph {
            let number = style.number.unwrap_or(0);
            self.styles.entry(number).or_insert(StyleInfo {
                name: style.name.trim().to_string(),
                outline: style.outline,
            });
        }
    }

    fn shape_level(&self) -> usize {
        if self.group.nested_rows {
            self.group.layout.table_level().max(2)
        } else {
            1
        }
    }

    fn shapes_at(&mut self, level: usize) -> &mut RowShape {
        let index = level.saturating_sub(1);
        if self.shapes.len() <= index {
            self.shapes.resize_with(index + 1, RowShape::default);
        }
        &mut self.shapes[index]
    }

    fn unicode(&mut self, number: i32) {
        let unit = u16::try_from(number.rem_euclid(0x1_0000)).unwrap_or(0);
        let skip = self.group.skip_after_unicode;
        match unit {
            0xD800..=0xDBFF => self.high_surrogate = Some(unit),
            0xDC00..=0xDFFF => {
                if let Some(high) = self.high_surrogate.take() {
                    let code =
                        0x1_0000 + ((u32::from(high) - 0xD800) << 10) + (u32::from(unit) - 0xDC00);
                    if let Some(character) = char::from_u32(code) {
                        self.character(character);
                    }
                }
            }
            _ => {
                self.high_surrogate = None;
                let code = u32::from(unit);
                let character = match self.symbol_font() {
                    Some(font) if (0xF000..=0xF0FF).contains(&code) => {
                        symbols::to_unicode(&font, code)
                    }
                    _ => char::from_u32(code),
                };
                if let Some(character) = character {
                    self.character(character);
                }
            }
        }
        self.fallback = skip;
    }

    fn symbol_font(&self) -> Option<String> {
        let font = self.fonts.get(&self.group.font.or(self.default_font)?)?;
        symbols::is_symbol_font(&font.name).then(|| font.name.clone())
    }

    fn byte(&mut self, byte: u8) {
        if self.fallback > 0 {
            self.fallback -= 1;
            return;
        }
        if matches!(self.group.target, Target::Skip) {
            return;
        }
        let font = self
            .group
            .font
            .or(self.default_font)
            .and_then(|number| self.fonts.get(&number));
        if let Some(font) = font
            && symbols::is_symbol_font(&font.name)
        {
            let character = if byte == b' ' {
                Some(' ')
            } else {
                symbols::to_unicode(&font.name, u32::from(byte))
            };
            if let Some(character) = character {
                self.character(character);
            }
            return;
        }
        if byte < 0x80 {
            self.character(char::from(byte));
            return;
        }
        let page = font.and_then(|font| font.page).unwrap_or(self.default_page);
        let code = pages::table(page)
            .and_then(|table| table.get(usize::from(byte - 0x80)).copied())
            .unwrap_or(0);
        if code != 0
            && let Some(character) = char::from_u32(u32::from(code))
        {
            self.character(character);
        }
    }

    fn symbol(&mut self, character: char) {
        self.fallback = 0;
        self.character(character);
    }

    fn character(&mut self, character: char) {
        if !is_document_char(character) {
            return;
        }
        match self.group.target {
            Target::Text => {
                if self.group.hidden {
                    return;
                }
                let mut style = self.group.style.clone();
                let caps = mem::take(&mut style.caps);
                let Some(flow) = self.flows.last_mut() else {
                    return;
                };
                if caps {
                    for upper in character.to_uppercase() {
                        flow.push_char(upper, style.clone());
                    }
                } else {
                    flow.push_char(character, style);
                }
            }
            Target::Instruction => {
                if let Some(field) = self.fields.last_mut() {
                    field.instruction.push(character);
                }
            }
            Target::Marker => {
                if !self.group.hidden
                    && let Some(flow) = self.flows.last_mut()
                {
                    flow.marker.push(character);
                }
            }
            Target::Fonts => {
                if character == ';' {
                    self.end_font();
                } else if let Some((_, font)) = self.font.as_mut() {
                    font.name.push(character);
                }
            }
            Target::Style => {
                if character == ';' {
                    self.style.named = true;
                } else if !self.style.named {
                    self.style.name.push(character);
                }
            }
            Target::Styles | Target::Skip => {}
        }
    }

    fn inline(&mut self, inline: Inline) {
        if self.group.target == Target::Text
            && !self.group.hidden
            && let Some(flow) = self.flows.last_mut()
        {
            flow.push_inline(inline);
        }
    }

    fn image(&mut self) {
        self.inline(Inline::Image {
            alt: String::new(),
            target: None,
        });
    }

    fn end_paragraph(&mut self, level: Option<usize>) {
        let role = self.role();
        let level = level.unwrap_or_else(|| self.group.layout.table_level());
        let Some(flow) = self.flows.last_mut() else {
            return;
        };
        flow.flush_text();
        flow.marker.clear();
        let inlines = merged(mem::take(&mut flow.inlines));
        self.paragraphs += 1;
        if inlines.is_empty() {
            self.reach(level);
            return;
        }
        self.place(
            Block::Paragraph(Paragraph {
                role,
                inlines,
                ..Default::default()
            }),
            level,
        );
    }

    fn role(&self) -> Role {
        let layout = self.group.layout;
        let marker = self
            .flows
            .last()
            .map(|flow| flow.marker.trim().to_string())
            .unwrap_or_default();
        let style = self.styles.get(&layout.style);
        let name = style
            .map(|style| style.name.to_ascii_lowercase())
            .unwrap_or_default();
        let outline = layout
            .outline
            .or_else(|| style.and_then(|style| style.outline));
        let heading = name
            .strip_prefix("heading ")
            .and_then(|level| level.trim().parse::<u8>().ok())
            .filter(|level| (1..=MAX_HEADING).contains(level))
            .or_else(|| {
                outline
                    .map(|level| level + 1)
                    .filter(|level| *level <= MAX_HEADING)
            });
        if let Some(level) = heading {
            return Role::Heading {
                level,
                label: (!marker.is_empty()).then_some(marker),
            };
        }
        if layout.list || !marker.is_empty() {
            return Role::ListItem {
                depth: layout.level,
                marker: marker_of(&marker),
            };
        }
        match name.as_str() {
            "title" => Role::Title,
            "quote" | "intense quote" => Role::Quote,
            _ => Role::Body,
        }
    }

    fn reach(&mut self, level: usize) {
        if let Some(flow) = self.flows.last_mut() {
            flow.tables.reach(level, &mut flow.blocks, &self.shapes);
        }
    }

    fn place(&mut self, block: Block, level: usize) {
        if let Some(flow) = self.flows.last_mut() {
            flow.tables
                .place(block, level, &mut flow.blocks, &self.shapes);
        }
    }

    fn end_cell(&mut self, level: usize) {
        self.end_paragraph(Some(level));
        if let Some(flow) = self.flows.last_mut() {
            flow.tables.end_cell(level, &mut flow.blocks, &self.shapes);
        }
    }

    fn end_row(&mut self, level: usize) {
        self.end_paragraph(Some(level));
        if let Some(flow) = self.flows.last_mut() {
            flow.tables.end_row(
                level,
                &mut flow.blocks,
                &self.shapes,
                self.shapes.get(level - 1),
            );
        }
    }

    fn start_result(&mut self) {
        let paragraph = self.paragraphs;
        let Some(flow) = self.flows.last_mut() else {
            return;
        };
        flow.flush_text();
        let start = flow.inlines.len();
        if let Some(field) = self.fields.last_mut() {
            field.result = Some((start, paragraph));
        }
    }

    fn end_field(&mut self) {
        let Some(field) = self.fields.pop() else {
            return;
        };
        let Some((start, paragraph)) = field.result else {
            return;
        };
        let Some(target) = hyperlink(&field.instruction) else {
            return;
        };
        if paragraph != self.paragraphs {
            return;
        }
        let Some(flow) = self.flows.last_mut() else {
            return;
        };
        flow.flush_text();
        if start > flow.inlines.len() {
            return;
        }
        let inlines = flow.inlines.split_off(start);
        if !inlines.is_empty() {
            flow.inlines.push(Inline::Link { target, inlines });
        }
    }

    fn start_note(&mut self) {
        if self.group.target != Target::Text || self.group.hidden {
            self.group.target = Target::Skip;
            return;
        }
        let index = self.notes.len();
        self.inline(Inline::NoteRef(index));
        self.notes.push(Note {
            kind: NoteKind::Footnote,
            blocks: Vec::new(),
        });
        self.flows.push(Flow {
            note: Some(index),
            depth: self.groups.len(),
            ..Flow::default()
        });
        self.group.layout = Layout::default();
    }

    fn end_note(&mut self) {
        self.end_paragraph(Some(0));
        let Some(flow) = self.flows.pop() else {
            return;
        };
        if let Some(note) = flow.note.and_then(|index| self.notes.get_mut(index)) {
            note.blocks = flow.blocks;
        }
    }

    fn finish(mut self) -> Chunk {
        while self.flows.len() > 1 {
            self.end_note();
        }
        self.end_paragraph(Some(0));
        let blocks = self.flows.pop().map(|flow| flow.blocks).unwrap_or_default();
        Chunk {
            blocks,
            notes: self.notes,
        }
    }
}

fn merged(inlines: Vec<Inline>) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::with_capacity(inlines.len());
    for inline in inlines {
        if let Inline::Text { text, style } = &inline
            && let Some(Inline::Text {
                text: last,
                style: last_style,
            }) = out.last_mut()
            && last_style == style
        {
            last.push_str(text);
            continue;
        }
        out.push(inline);
    }
    out
}

fn page_of_charset(charset: i32, default_page: u32) -> Option<u32> {
    Some(match charset {
        0 => 1252,
        1 => default_page,
        77 => 10000,
        161 => 1253,
        162 => 1254,
        163 => 1258,
        177 => 1255,
        178 => 1256,
        186 => 1257,
        204 => 1251,
        222 => 874,
        238 => 1250,
        255 => 437,
        _ => return None,
    })
}

fn marker_of(label: &str) -> Marker {
    if !label.chars().any(char::is_alphanumeric) {
        return Marker::Bullet;
    }
    if let Some(number) = label
        .strip_suffix('.')
        .and_then(|digits| digits.parse::<u32>().ok())
    {
        return Marker::Number(number);
    }
    Marker::Label(label.to_string())
}

fn hyperlink(instruction: &str) -> Option<String> {
    let mut words = Vec::new();
    let mut rest = instruction.trim();
    while !rest.is_empty() {
        if let Some(quoted) = rest.strip_prefix('"') {
            let end = quoted.find('"').unwrap_or(quoted.len());
            words.push(quoted.get(..end).unwrap_or_default().to_string());
            rest = quoted.get(end + 1..).unwrap_or_default().trim_start();
        } else {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            words.push(rest.get(..end).unwrap_or_default().to_string());
            rest = rest.get(end..).unwrap_or_default().trim_start();
        }
    }
    let mut words = words.into_iter();
    if !words.next()?.eq_ignore_ascii_case("HYPERLINK") {
        return None;
    }
    let mut address = None;
    let mut anchor = None;
    while let Some(word) = words.next() {
        match word.as_str() {
            "\\l" => anchor = words.next(),
            "\\o" | "\\t" => {
                words.next();
            }
            switch if switch.starts_with('\\') => {}
            _ => {
                if address.is_none() {
                    address = Some(word);
                }
            }
        }
    }
    let address = address.unwrap_or_default();
    let target = match anchor {
        Some(anchor) if address.is_empty() => format!("#{anchor}"),
        Some(anchor) => format!("{address}#{anchor}"),
        None => address,
    };
    (!target.is_empty()).then_some(target)
}

#[cfg(test)]
fn work() -> usize {
    crate::grid::work()
}

#[cfg(test)]
#[path = "rtf.test.rs"]
mod tests;
