use std::cell::RefCell;
use std::mem;

use crate::body::drop_page_leader;
use crate::body::link_instruction;
use crate::body::page_field;
use crate::grid::Nest;
use crate::lists::Lists;
use crate::lists::OpenList;
use crate::lists::default_indent;
use crate::model::Block;
use crate::model::ImageTarget;
use crate::model::Inline;
use crate::model::Paragraph;
use crate::model::Parity;
use crate::model::Role;
use crate::model::SectionStart;
use crate::model::TextStyle;
use crate::numbering::Counters;
use crate::numbering::Numbering;
use crate::symbols;
use crate::xml::is_document_char;

use super::boxes::TextBoxes;
use super::characters::Characters;
use super::characters::Look;
use super::fields::FieldKinds;
use super::modifiers::Modifiers;
use super::objects::Objects;
use super::pictures::Drawings;
use super::pictures::Shown;
use super::pictures::object_key;
use super::properties::Facts;
use super::properties::Paragraphs;
use super::properties::Styles;
use super::references::Reference;
use super::references::References;
use super::sections::Sections;
use super::text::Text;

const MAX_HEADING: u8 = 6;
const MAX_LIST_LEVEL: u8 = 8;
const LAST_LIST: u16 = 0x07FE;

pub(super) struct Context<'d> {
    pub(super) text: &'d Text,
    pub(super) data: &'d [u8],
    pub(super) drawings: &'d Drawings,
    pub(super) shown: &'d RefCell<Shown>,
    pub(super) objects: &'d Objects<'d>,
    pub(super) fields: &'d FieldKinds,
    pub(super) fonts: &'d [String],
    pub(super) bookmarks: &'d [(u32, String)],
    pub(super) paragraphs: &'d Paragraphs,
    pub(super) characters: &'d Characters<'d>,
    pub(super) modifiers: &'d Modifiers,
    pub(super) styles: &'d Styles,
    pub(super) numbering: &'d Numbering,
    pub(super) sections: &'d Sections,
    pub(super) deepest: usize,
}

pub(super) struct Story {
    pub(super) blocks: Vec<Block>,
    pub(super) references: Vec<Reference>,
}

pub(super) fn story(
    context: &Context<'_>,
    (start, end): (u32, u32),
    references: Option<&References>,
    boxes: Option<&TextBoxes>,
) -> Story {
    let text = context.text;
    let first = text.cps.partition_point(|cp| *cp < start);
    let last = text.cps.partition_point(|cp| *cp < end).max(first);
    let mut builder = Builder {
        context,
        look: None,
        counters: Counters::default(),
        lists: Lists::default(),
        table_depth: 0,
        blocks: Vec::new(),
        nest: Nest::default(),
        segments: Vec::new(),
        inlines: Vec::new(),
        text: String::new(),
        text_style: TextStyle::default(),
        fields: Vec::new(),
        hidden: 0,
        runs: 0,
        links: 0,
        floating: Vec::new(),
        references: Vec::new(),
        notes: 0,
        comments: 0,
    };
    let references = references.map_or(&[][..], References::at);
    let mut next_reference = 0;
    let anchors = boxes.map_or(&[][..], TextBoxes::anchors);
    let mut next_anchor = 0;
    let bookmarks = context.bookmarks;
    let mut next_bookmark = bookmarks.partition_point(|(at, _)| *at < start);
    let closed = closed_fields(&text.characters[first..last]);
    let (mut begins, mut separators) = (0usize, 0usize);
    let characters = text.characters[first..last]
        .iter()
        .zip(&text.positions[first..last])
        .zip(&text.cps[first..last]);
    for ((character, position), cp) in characters {
        #[cfg(test)]
        super::worked(1);
        while let Some((at, name)) = bookmarks.get(next_bookmark)
            && at <= cp
        {
            if at == cp && builder.hidden == 0 {
                builder.inline(Inline::Anchor(name.clone()));
            }
            next_bookmark += 1;
        }
        while let Some((at, shape)) = anchors.get(next_anchor)
            && at <= cp
        {
            if at == cp {
                let ranges = boxes.map(|boxes| boxes.take(*shape)).unwrap_or_default();
                if builder.hidden == 0 && builder.look_at(*position).shown() {
                    builder.floating_shape(*shape, *position);
                    for range in ranges {
                        let mut blocks = story(context, range, None, None).blocks;
                        builder.floating.append(&mut blocks);
                    }
                }
            }
            next_anchor += 1;
        }
        while references
            .get(next_reference)
            .is_some_and(|(at, _)| at < cp)
        {
            next_reference += 1;
        }
        if let Some((_, reference)) = references.get(next_reference).filter(|(at, _)| at == cp) {
            next_reference += 1;
            if builder.hidden == 0 && builder.look_at(*position).shown() {
                builder.reference(*reference);
            }
            continue;
        }
        match *character {
            '\r' => builder.end_paragraph(*position, false),
            '\u{7}' => builder.end_paragraph(*position, true),
            '\u{c}' => match context.sections.ending_at(cp.saturating_add(1)) {
                Some(next) => {
                    builder.end_paragraph(*position, false);
                    builder.end_section(next);
                }
                None if builder.hidden == 0 => builder.page_break(),
                None => {}
            },
            '\u{13}' => {
                if closed.begins.get(begins).copied().unwrap_or(false) {
                    builder.fields.push(Field {
                        kind: context.fields.kind_at(*cp),
                        ..Field::default()
                    });
                    builder.hidden += 1;
                }
                begins += 1;
            }
            '\u{14}' => {
                if closed.separators.get(separators).copied().unwrap_or(false) {
                    builder.separate(*position);
                }
                separators += 1;
            }
            '\u{15}' => {
                if let Some(mut field) = builder.fields.pop() {
                    if field.instruction.is_some() {
                        builder.decide(&mut field, *position);
                    }
                    if let Some(link) = field.link.take() {
                        builder.close_link(link);
                    }
                    if !field.shown {
                        builder.hidden -= 1;
                    }
                }
            }
            _ if builder.hidden > 0 => {
                if let Some(field) = builder.fields.last_mut()
                    && let Some(instruction) = field.instruction.as_mut()
                    && !character.is_control()
                {
                    instruction.push(*character);
                }
            }
            other => builder.character(other, *position),
        }
    }
    if !builder.text.is_empty() || !builder.inlines.is_empty() {
        builder.end_paragraph(u32::MAX, false);
    }
    builder.nest.reach(0, &mut builder.blocks, &[]);
    Story {
        blocks: builder.blocks,
        references: builder.references,
    }
}

struct Fields {
    begins: Vec<bool>,
    separators: Vec<bool>,
}

fn closed_fields(characters: &[char]) -> Fields {
    let mut begins = Vec::new();
    let mut owners = Vec::new();
    let mut open = Vec::new();
    for character in characters {
        match character {
            '\u{13}' => {
                open.push(begins.len());
                begins.push(false);
            }
            '\u{14}' => owners.push(open.last().copied()),
            '\u{15}' => {
                if let Some(begin) = open.pop() {
                    begins[begin] = true;
                }
            }
            _ => {}
        }
    }
    let separators = owners
        .into_iter()
        .map(|owner| owner.is_some_and(|begin| begins[begin]))
        .collect();
    Fields { begins, separators }
}

type LookKey = (Option<usize>, Option<usize>, u16, bool);

struct Field {
    shown: bool,
    kind: Option<&'static str>,
    instruction: Option<String>,
    link: Option<OpenLink>,
}

struct OpenLink {
    target: String,
    start: usize,
    run: usize,
}

impl Default for Field {
    fn default() -> Self {
        Self {
            shown: false,
            kind: None,
            instruction: Some(String::new()),
            link: None,
        }
    }
}

struct Builder<'c, 'd> {
    context: &'c Context<'d>,
    look: Option<(LookKey, Look)>,
    counters: Counters,
    lists: Lists,
    table_depth: usize,
    blocks: Vec<Block>,
    nest: Nest,
    segments: Vec<Vec<Inline>>,
    inlines: Vec<Inline>,
    text: String,
    text_style: TextStyle,
    fields: Vec<Field>,
    hidden: usize,
    runs: usize,
    links: usize,
    floating: Vec<Block>,
    references: Vec<Reference>,
    notes: usize,
    comments: usize,
}

impl Builder<'_, '_> {
    fn separate(&mut self, position: u32) {
        let Some(mut field) = self.fields.pop() else {
            return;
        };
        if field.instruction.is_some()
            && !self.decide(&mut field, position)
            && !self.equation(position)
        {
            field.shown = true;
            self.hidden -= 1;
        }
        self.fields.push(field);
    }

    fn equation(&mut self, position: u32) -> bool {
        let look = self.look_at(position);
        let Some(id) = look
            .object()
            .filter(|id| self.context.objects.is_equation(*id))
        else {
            return false;
        };
        if self.hidden != 1 || !look.shown() {
            return true;
        }
        let Some(latex) = self.context.objects.equation(id) else {
            return false;
        };
        self.inline(Inline::Math {
            latex,
            display: false,
        });
        true
    }

    fn decide(&mut self, field: &mut Field, position: u32) -> bool {
        let Some(mut instruction) = field.instruction.take() else {
            return false;
        };
        if let Some(kind) = field.kind {
            instruction = named(&instruction, kind);
        }
        if let Some(page) = page_field(&instruction) {
            if self.hidden == 1 && self.look_at(position).shown() {
                self.inline(page);
            }
            return true;
        }
        if self.links == 0
            && let Some(target) = link_instruction(&instruction).filter(|target| !target.is_empty())
        {
            self.flush_text();
            self.links += 1;
            field.link = Some(OpenLink {
                target,
                start: self.inlines.len(),
                run: self.runs,
            });
        }
        false
    }

    fn close_link(&mut self, link: OpenLink) {
        self.flush_text();
        self.links -= 1;
        if link.run != self.runs || link.start >= self.inlines.len() {
            return;
        }
        let mut inlines = self.inlines.split_off(link.start);
        if link.target.starts_with('#') {
            drop_page_leader(&mut inlines);
        }
        for inline in &mut inlines {
            if let Inline::Text { style, .. } = inline {
                style.underline = false;
            }
        }
        self.inlines.push(Inline::Link {
            target: link.target,
            inlines,
        });
    }

    fn reference(&mut self, reference: Reference) {
        let inline = match reference {
            Reference::Note(..) => {
                self.notes += 1;
                Inline::NoteRef(self.notes - 1)
            }
            Reference::Comment(_) => {
                self.comments += 1;
                Inline::CommentRef(self.comments - 1)
            }
        };
        self.inline(inline);
        self.references.push(reference);
    }

    fn flush_text(&mut self) {
        if !self.text.is_empty() {
            self.inlines.push(Inline::Text {
                text: mem::take(&mut self.text),
                style: self.text_style.clone(),
            });
        }
    }

    fn character(&mut self, character: char, position: u32) {
        let look = self.look_at(position);
        if !look.shown() {
            return;
        }
        if character == '\u{1}'
            && let Some(offset) = look.picture()
        {
            let found = self
                .context
                .shown
                .borrow_mut()
                .inline(self.context.data, offset);
            if let Some((alt, blip)) = found {
                self.inline(Inline::Image {
                    alt,
                    target: blip.map(|blip| ImageTarget::Part(blip.key())),
                });
            }
            return;
        }
        if character == '\u{1}'
            && let Some(id) = look.object()
        {
            match self.context.objects.equation(id) {
                Some(latex) => self.inline(Inline::Math {
                    latex,
                    display: false,
                }),
                None => self.inline(Inline::Image {
                    alt: String::new(),
                    target: Some(ImageTarget::Part(object_key(id))),
                }),
            }
            return;
        }
        let style = look.text_style();
        if character == '\u{b}' {
            self.inline(Inline::LineBreak);
            return;
        }
        let character = match look.symbol() {
            Some((font, code)) => match self.symbol(font, code) {
                Some(symbol) => symbol,
                None => return,
            },
            None => character,
        };
        let character = match character {
            '\u{1e}' => '-',
            '\t' => '\t',
            other if other.is_control() => return,
            other => other,
        };
        if style != self.text_style {
            self.flush_text();
            self.text_style = style;
        }
        if look.caps() {
            self.text.extend(character.to_uppercase());
        } else {
            self.text.push(character);
        }
    }

    fn look_at(&mut self, position: u32) -> Look {
        let run = self.context.characters.index_at(position);
        let modifier = self.context.modifiers.at(position);
        let facts = self.facts_at(position);
        let key = (
            run,
            modifier.map(|(group, _)| group),
            facts.style,
            self.heading(&facts).is_some() || self.context.styles.role(facts.style).title,
        );
        if let Some((cached, look)) = self.look
            && cached == key
        {
            return look;
        }
        let styles = self.context.styles;
        let look = self.context.characters.look(
            run,
            modifier.map_or(&[][..], |(_, sprms)| sprms),
            styles.look(facts.style),
            &|character| styles.change(character),
            key.3,
        );
        self.look = Some((key, look));
        look
    }

    fn facts_at(&self, position: u32) -> Facts {
        let mut facts = self
            .context
            .paragraphs
            .at(position)
            .map_or_else(Facts::default, |paragraph| paragraph.facts);
        if let Some((_, sprms)) = self.context.modifiers.at(position) {
            facts.apply(sprms, None);
        }
        facts
    }

    fn symbol(&self, font: u16, code: u16) -> Option<char> {
        let code = u32::from(code);
        let font = self.context.fonts.get(usize::from(font));
        if let Some(found) = font.and_then(|font| symbols::to_unicode(font, code)) {
            return Some(found);
        }
        char::from_u32(code).filter(|character| {
            is_document_char(*character) && !('\u{E000}'..='\u{F8FF}').contains(character)
        })
    }

    fn heading(&self, facts: &Facts) -> Option<u8> {
        facts
            .outline
            .map(|level| level + 1)
            .or(self.context.styles.role(facts.style).heading)
            .map(|level| level.min(MAX_HEADING))
    }

    fn inline(&mut self, inline: Inline) {
        self.flush_text();
        self.inlines.push(inline);
    }

    fn page_break(&mut self) {
        self.flush_text();
        self.runs += 1;
        let inlines = mem::take(&mut self.inlines);
        self.segments.push(inlines);
    }

    fn end_paragraph(&mut self, position: u32, cell_mark: bool) {
        self.flush_text();
        self.runs += 1;
        let last = mem::take(&mut self.inlines);
        let mut segments = mem::take(&mut self.segments);
        segments.push(last);
        let facts = self.facts_at(position);
        let level = if facts.in_table || facts.depth > 0 {
            usize::try_from(facts.depth)
                .unwrap_or(usize::MAX)
                .clamp(1, self.context.deepest)
        } else {
            0
        };
        if level != self.table_depth {
            self.lists.close();
            self.table_depth = level;
        }
        let role = self.role(&facts);
        let page_break = facts
            .page_break
            .unwrap_or(self.context.styles.role(facts.style).page_break);
        if level == 0 {
            if page_break {
                self.nest.place(Block::PageBreak, 0, &mut self.blocks, &[]);
            }
            let mut shown = false;
            for (index, inlines) in segments.into_iter().enumerate() {
                if index > 0 {
                    self.nest
                        .place(Block::ManualPageBreak, 0, &mut self.blocks, &[]);
                }
                shown |= self.place(role.clone(), inlines, 0);
            }
            self.ended(&role, shown);
            return;
        }
        let inlines: Vec<Inline> = segments.into_iter().flatten().collect();
        let (row_end, cell_end) = if level == 1 {
            (cell_mark && facts.row_end, cell_mark && !facts.row_end)
        } else {
            (
                facts.inner_row_end,
                !facts.inner_row_end && (facts.inner_cell || cell_mark),
            )
        };
        let shown = self.place(role.clone(), inlines, level);
        self.ended(&role, shown);
        if row_end {
            let shape = self
                .context
                .paragraphs
                .at(position)
                .and_then(|run| run.shape.as_ref());
            self.nest.end_row(level, &mut self.blocks, &[], shape);
        } else if cell_end {
            self.nest.end_cell(level, &mut self.blocks, &[]);
        }
    }

    fn floating_shape(&mut self, id: u32, position: u32) {
        if !self.look_at(position).shown() {
            return;
        }
        self.drawn_shape(id);
        let drawings = self.context.drawings;
        let members = drawings.members(id);
        if !members.is_empty() && self.context.shown.borrow_mut().first_group(id) {
            for member in members {
                self.drawn_shape(*member);
            }
        }
    }

    fn drawn_shape(&mut self, id: u32) {
        let drawings = self.context.drawings;
        let Some(shape) = drawings.shape(id) else {
            return;
        };
        if let Some(picture) = shape.picture {
            let alt = self.context.shown.borrow_mut().alt(&shape.alt);
            self.inline(Inline::Image {
                alt,
                target: drawings
                    .stored(picture)
                    .map(|blip| ImageTarget::Part(blip.key())),
            });
        }
        let text = self.context.shown.borrow_mut().alt(&shape.text);
        if !text.is_empty() {
            self.floating.push(Block::Paragraph(Paragraph {
                role: Role::Body,
                inlines: vec![Inline::Text {
                    text,
                    style: TextStyle::default(),
                }],
                ..Default::default()
            }));
        }
    }

    fn ended(&mut self, role: &Role, shown: bool) {
        for block in mem::take(&mut self.floating) {
            self.nest
                .place(block, self.table_depth, &mut self.blocks, &[]);
        }
        if shown {
            self.lists.end(role);
        } else {
            self.lists.skip();
        }
    }

    fn place(&mut self, role: Role, inlines: Vec<Inline>, level: usize) -> bool {
        let empty = inlines.iter().all(|inline| match inline {
            Inline::Text { text, .. } => text.trim().is_empty(),
            _ => false,
        });
        if empty {
            self.nest.reach(level, &mut self.blocks, &[]);
            return false;
        }
        let paragraph = Block::Paragraph(Paragraph {
            role,
            inlines,
            ..Default::default()
        });
        self.nest.place(paragraph, level, &mut self.blocks, &[]);
        true
    }

    fn end_section(&mut self, next: Option<SectionStart>) {
        let Some(start) = next else {
            return;
        };
        self.nest.reach(0, &mut self.blocks, &[]);
        self.blocks.push(Block::SectionEnd);
        match start {
            SectionStart::NextPage => self.blocks.push(Block::PageBreak),
            SectionStart::Continuous => {}
            SectionStart::OddPage => self.blocks.push(Block::ParityBreak(Parity::Odd)),
            SectionStart::EvenPage => self.blocks.push(Block::ParityBreak(Parity::Even)),
        }
    }

    fn role(&mut self, facts: &Facts) -> Role {
        let style = self.context.styles.role(facts.style);
        let heading = self
            .heading(facts)
            .map(|level| Role::Heading { level, label: None });
        let plain = if style.title { Role::Title } else { Role::Body };
        let level = facts.level.or(style.level).unwrap_or(0);
        let marker = facts
            .list
            .or(style.list)
            .and_then(list_index)
            .filter(|_| level <= MAX_LIST_LEVEL)
            .map(|list| list.to_string())
            .and_then(|list| {
                let marker = self.counters.next(self.context.numbering, &list, level)?;
                Some((list, marker))
            });
        let own_indent = facts.indent.map(i64::from);
        let style_indent = style.indent.map(i64::from);
        let numbered = marker.map(|(list, marker)| {
            let indent = own_indent
                .or_else(|| self.context.numbering.indent(&list, level))
                .or(style_indent)
                .unwrap_or_else(|| default_indent(level));
            let list = self
                .context
                .numbering
                .list_of(&list)
                .unwrap_or(&list)
                .to_string();
            (
                marker,
                OpenList {
                    indent,
                    list,
                    level,
                },
            )
        });
        let indent = own_indent.or(style_indent).unwrap_or(0);
        self.lists.role(heading, plain, numbered, indent)
    }
}

fn list_index(value: u16) -> Option<u16> {
    let index = if value.cast_signed() < 0 {
        value.wrapping_neg()
    } else {
        value
    };
    (1..=LAST_LIST).contains(&index).then_some(index)
}

fn named(instruction: &str, kind: &str) -> String {
    let trimmed = instruction.trim_start();
    let rest = trimmed
        .find(char::is_whitespace)
        .map_or("", |end| &trimmed[end..]);
    format!("{kind}{rest}")
}
