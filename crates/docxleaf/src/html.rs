use std::collections::HashMap;
use std::mem;

use crate::limits::Limits;
use crate::model::Block;
use crate::model::Cell;
use crate::model::ImageTarget;
use crate::model::Inline;
use crate::model::Marker;
use crate::model::Paragraph;
use crate::model::Role;
use crate::model::Row;
use crate::model::Table;
use crate::model::TextStyle;
use crate::model::Vertical;

use self::css::Display;
use self::css::Sheet;
use self::tokens::Tag;
use self::tokens::Token;
use self::tokens::Tokens;

mod css;
mod entities;
pub(crate) mod text;
mod tokens;

const MAX_SPAN: u32 = 1000;
const MAX_LIST_DEPTH: usize = 8;

pub(crate) fn read_chunk(bytes: &[u8], content_type: &str, limits: &Limits) -> Vec<Block> {
    let media = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    match media.as_str() {
        "text/html" | "application/xhtml+xml" => read_html(&text::decode(bytes), limits),
        "message/rfc822" | "multipart/related" => text::first_html_part(bytes)
            .map(|html| read_html(&text::decode(&html), limits))
            .unwrap_or_default(),
        "text/plain" => read_plain(&text::decode(bytes)),
        _ => Vec::new(),
    }
}

fn read_plain(text: &str) -> Vec<Block> {
    text.split('\n')
        .map(|line| line.trim_end_matches('\r'))
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            Block::Paragraph(Paragraph {
                role: Role::Body,
                inlines: vec![Inline::Text {
                    text: line.to_string(),
                    style: TextStyle::default(),
                }],
                ..Default::default()
            })
        })
        .collect()
}

pub(crate) fn read_html(html: &str, limits: &Limits) -> Vec<Block> {
    let mut reader = Reader {
        max_depth: limits.max_depth,
        ..Reader::default()
    };
    reader.containers.push(Container::Blocks(Vec::new()));
    for token in Tokens::new(html) {
        match token {
            Token::Text(text) => reader.text(text),
            Token::Start(tag) => reader.start(tag),
            Token::End(name) => reader.end(&name),
        }
    }
    reader.finish()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Plain,
    Block,
    Heading(u8),
    Pre,
    Quote,
    List { ordered: bool },
    Item,
    Link,
    Table,
    Row,
    Cell,
}

struct Open {
    name: String,
    kind: Kind,
    hidden: bool,
    style: TextStyle,
    scope: Scope,
}

#[derive(Clone, Copy, Default)]
struct Scope {
    role: ScopeRole,
    lists: usize,
    preformatted: bool,
}

#[derive(Clone, Copy, Default)]
enum ScopeRole {
    #[default]
    Body,
    Item,
    Heading(u8),
    Code,
    Quote,
}

impl Scope {
    fn within(self, kind: Kind) -> Self {
        let mut scope = self;
        match kind {
            Kind::Item => scope.role = ScopeRole::Item,
            Kind::Heading(level) => scope.role = ScopeRole::Heading(level),
            Kind::Pre => {
                scope.role = ScopeRole::Code;
                scope.preformatted = true;
            }
            Kind::Quote => scope.role = ScopeRole::Quote,
            Kind::Cell | Kind::Table => {
                scope.role = ScopeRole::Body;
                scope.lists = 0;
            }
            Kind::List { .. } => scope.lists = scope.lists.saturating_add(1),
            Kind::Plain | Kind::Block | Kind::Link | Kind::Row => {}
        }
        scope
    }
}

enum Container {
    Blocks(Vec<Block>),
    Cell { cell: Cell },
    Table { table: Table, row: Option<Row> },
}

struct ListState {
    next: u32,
    ordered: bool,
}

#[derive(Default)]
struct Reader {
    open: Vec<Open>,
    containers: Vec<Container>,
    sheet: Sheet,
    inlines: Vec<Inline>,
    links: Vec<(String, Vec<Inline>)>,
    lists: Vec<ListState>,
    items: Vec<Option<Marker>>,
    last_space: bool,
    positions: HashMap<String, Vec<usize>>,
    skipped: HashMap<String, usize>,
    max_depth: usize,
}

const VOID: [&str; 15] = [
    "br", "img", "hr", "input", "meta", "link", "area", "base", "col", "embed", "param", "source",
    "track", "wbr", "keygen",
];

const IGNORED_TEXT: [&str; 6] = ["script", "title", "noscript", "template", "textarea", "xmp"];

const CLOSES_PARAGRAPH: [&str; 34] = [
    "p",
    "div",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "ul",
    "ol",
    "li",
    "dl",
    "dt",
    "dd",
    "table",
    "pre",
    "blockquote",
    "hr",
    "address",
    "article",
    "aside",
    "center",
    "details",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "header",
    "main",
    "menu",
    "nav",
    "section",
    "summary",
];

fn breaks_paragraph(name: &str) -> bool {
    CLOSES_PARAGRAPH.contains(&name) || matches!(name, "td" | "th" | "tr" | "caption")
}

impl Reader {
    fn top_hidden(&self) -> bool {
        self.open.last().is_some_and(|open| open.hidden)
    }

    fn top_scope(&self) -> Scope {
        self.open.last().map(|open| open.scope).unwrap_or_default()
    }

    fn push_open(&mut self, name: String, kind: Kind, hidden: bool, style: TextStyle) {
        let scope = self.top_scope().within(kind);
        self.positions
            .entry(name.clone())
            .or_default()
            .push(self.open.len());
        self.open.push(Open {
            name,
            kind,
            hidden,
            style,
            scope,
        });
    }

    fn nearest(&self, name: &str, boundaries: &[&str]) -> Option<usize> {
        let last = |name: &str| self.positions.get(name).and_then(|at| at.last()).copied();
        let at = last(name)?;
        let blocked = boundaries
            .iter()
            .filter_map(|boundary| last(boundary))
            .any(|boundary| boundary > at);
        (!blocked).then_some(at)
    }

    fn top_style(&self) -> TextStyle {
        self.open
            .last()
            .map(|open| open.style.clone())
            .unwrap_or_default()
    }

    fn text(&mut self, text: &str) {
        let Some(top) = self.open.last() else {
            self.push_text(text);
            return;
        };
        if top.name == "style" {
            self.sheet.add(text);
            return;
        }
        if IGNORED_TEXT.contains(&top.name.as_str()) || top.hidden {
            return;
        }
        if matches!(top.kind, Kind::Table | Kind::Row) && text.trim().is_empty() {
            return;
        }
        self.push_text(text);
    }

    fn push_text(&mut self, raw: &str) {
        let decoded = tokens::decode_entities(raw);
        let preformatted = self.top_scope().preformatted;
        let style = self.top_style();
        let mut text = String::with_capacity(decoded.len());
        for character in decoded.chars() {
            if preformatted && character == '\n' {
                self.append(mem::take(&mut text), style.clone());
                self.inline(Inline::LineBreak);
                self.last_space = false;
                continue;
            }
            if !preformatted && matches!(character, ' ' | '\t' | '\n' | '\r' | '\u{c}') {
                if !self.last_space && (self.has_content() || !text.is_empty()) {
                    text.push(' ');
                }
                self.last_space = true;
                continue;
            }
            text.push(character);
            self.last_space = false;
        }
        self.append(text, style.clone());
    }

    fn has_content(&self) -> bool {
        !self.inlines.is_empty() || self.links.iter().any(|(_, inlines)| !inlines.is_empty())
    }

    fn sink(&mut self) -> &mut Vec<Inline> {
        match self.links.last_mut() {
            Some((_, inlines)) => inlines,
            None => &mut self.inlines,
        }
    }

    fn append(&mut self, text: String, style: TextStyle) {
        if text.is_empty() {
            return;
        }
        let sink = self.sink();
        if let Some(Inline::Text {
            text: previous,
            style: previous_style,
        }) = sink.last_mut()
            && *previous_style == style
        {
            previous.push_str(&text);
            return;
        }
        sink.push(Inline::Text { text, style });
    }

    fn inline(&mut self, inline: Inline) {
        self.sink().push(inline);
    }

    fn start(&mut self, tag: Tag) {
        let name = tag.name.as_str();
        self.close_implied(name);
        let parent_hidden = self.top_hidden();
        let own = tag
            .attribute("style")
            .and_then(css::display_of)
            .or_else(|| {
                self.sheet
                    .display(name, tag.attribute("class"), tag.attribute("id"))
            });
        let hidden = match own {
            Some(Display::None) => true,
            Some(Display::Shown) => false,
            None => parent_hidden,
        } || name == "head";
        let style = styled(name, &tag, self.top_style());
        if VOID.contains(&name) {
            self.void(&tag, hidden);
            return;
        }
        if self.open.len() >= self.max_depth {
            if breaks_paragraph(name) {
                self.flush();
            }
            *self.skipped.entry(tag.name).or_default() += 1;
            return;
        }
        let kind = self.kind_of(&tag);
        match kind {
            Kind::Block | Kind::Heading(_) | Kind::Pre | Kind::Quote => self.flush(),
            Kind::List { ordered } => {
                self.flush();
                let start = tag
                    .attribute("start")
                    .and_then(|value| value.trim().parse::<u32>().ok())
                    .unwrap_or(1);
                self.lists.push(ListState {
                    next: start,
                    ordered,
                });
            }
            Kind::Item => {
                self.flush();
                let marker = match self.lists.last_mut() {
                    Some(list) => {
                        if let Some(value) = tag
                            .attribute("value")
                            .and_then(|value| value.trim().parse::<u32>().ok())
                        {
                            list.next = value;
                        }
                        let number = list.next;
                        list.next = list.next.saturating_add(1);
                        if list.ordered {
                            Marker::Number(number)
                        } else {
                            Marker::Bullet
                        }
                    }
                    None => Marker::Bullet,
                };
                self.items.push(Some(marker));
            }
            Kind::Link => {
                if let Some(target) = tag.attribute("href").map(str::trim) {
                    self.links.push((target.to_string(), Vec::new()));
                }
            }
            Kind::Table => {
                self.flush();
                self.containers.push(Container::Table {
                    table: Table::default(),
                    row: None,
                });
            }
            Kind::Row => {
                self.flush();
                self.end_row(false);
                if let Some(Container::Table { row, .. }) = self.containers.last_mut() {
                    *row = Some(Row::default());
                }
            }
            Kind::Cell => {
                self.flush();
                if !matches!(self.containers.last(), Some(Container::Table { .. })) {
                    self.push_open(tag.name, Kind::Block, hidden, style);
                    return;
                }
                let span = |name: &str| {
                    tag.attribute(name)
                        .and_then(|value| value.trim().parse::<u32>().ok())
                        .unwrap_or(1)
                        .clamp(1, MAX_SPAN)
                };
                self.containers.push(Container::Cell {
                    cell: Cell {
                        blocks: Vec::new(),
                        columns: span("colspan"),
                        rows: span("rowspan"),
                        ..Default::default()
                    },
                });
            }
            Kind::Plain => {}
        }
        self.push_open(tag.name, kind, hidden, style);
    }

    fn kind_of(&self, tag: &Tag) -> Kind {
        let name = tag.name.as_str();
        match name {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => Kind::Heading(
                name.get(1..)
                    .and_then(|level| level.parse().ok())
                    .unwrap_or(1),
            ),
            "pre" | "listing" | "plaintext" => Kind::Pre,
            "blockquote" => Kind::Quote,
            "ul" | "menu" | "dir" => Kind::List { ordered: false },
            "ol" => Kind::List { ordered: true },
            "li" => Kind::Item,
            "a" if self.links.is_empty() && tag.attribute("href").is_some() => Kind::Link,
            "table" => Kind::Table,
            "tr" => Kind::Row,
            "td" | "th" => Kind::Cell,
            "caption" | "body" | "html" => Kind::Block,
            _ if CLOSES_PARAGRAPH.contains(&name) => Kind::Block,
            _ => Kind::Plain,
        }
    }

    fn void(&mut self, tag: &Tag, hidden: bool) {
        match tag.name.as_str() {
            "br" if !hidden => {
                self.inline(Inline::LineBreak);
                self.last_space = false;
            }
            "hr" => self.flush(),
            "img" if !hidden => {
                let alt = tag.attribute("alt").unwrap_or_default().trim().to_string();
                let target = tag
                    .attribute("src")
                    .map(str::trim)
                    .filter(|source| {
                        source.starts_with("http://") || source.starts_with("https://")
                    })
                    .map(|source| ImageTarget::External(source.to_string()));
                self.inline(Inline::Image { alt, target });
                self.last_space = false;
            }
            _ => {}
        }
    }

    fn close_implied(&mut self, name: &str) {
        if CLOSES_PARAGRAPH.contains(&name) {
            self.close_open("p", &["table", "td", "th", "caption", "html", "button"]);
        }
        match name {
            "li" => self.close_open("li", &["ul", "ol", "menu", "dir", "table", "td", "th"]),
            "dt" | "dd" => {
                self.close_open("dt", &["dl", "table", "td", "th"]);
                self.close_open("dd", &["dl", "table", "td", "th"]);
            }
            "tr" => self.close_open("tr", &["table"]),
            "td" | "th" => {
                self.close_open("td", &["tr", "table"]);
                self.close_open("th", &["tr", "table"]);
            }
            "body" => self.close_open("head", &["html"]),
            _ => {}
        }
    }

    fn close_open(&mut self, name: &str, boundaries: &[&str]) {
        if let Some(index) = self.nearest(name, boundaries) {
            self.pop_to(index);
        }
    }

    fn end(&mut self, name: &str) {
        if let Some(count) = self.skipped.get_mut(name)
            && *count > 0
        {
            *count -= 1;
            if breaks_paragraph(name) {
                self.flush();
            }
            return;
        }
        let boundaries: &[&str] = match name {
            "td" | "th" => &["table"],
            "tr" => &["table"],
            "table" | "html" | "body" => &[],
            _ => &["table", "td", "th", "caption"],
        };
        match self.nearest(name, boundaries) {
            Some(index) => self.pop_to(index),
            None if name == "p" => self.flush(),
            None => {}
        }
    }

    fn pop_to(&mut self, index: usize) {
        while self.open.len() > index {
            let Some((kind, hidden)) = self.open.last().map(|open| (open.kind, open.hidden)) else {
                break;
            };
            self.close(kind, hidden);
            if let Some(open) = self.open.pop()
                && let Some(positions) = self.positions.get_mut(&open.name)
            {
                positions.pop();
            }
        }
    }

    fn close(&mut self, kind: Kind, hidden: bool) {
        match kind {
            Kind::Plain => {}
            Kind::Block | Kind::Heading(_) | Kind::Pre | Kind::Quote => self.flush(),
            Kind::List { .. } => {
                self.flush();
                self.lists.pop();
            }
            Kind::Item => {
                self.flush();
                self.items.pop();
            }
            Kind::Link => {
                if let Some((target, inlines)) = self.links.pop() {
                    self.wrap_link(target, inlines);
                }
            }
            Kind::Table => {
                self.flush();
                self.end_cell();
                self.end_row(false);
                if self.containers.len() > 1
                    && matches!(self.containers.last(), Some(Container::Table { .. }))
                    && let Some(Container::Table { table, .. }) = self.containers.pop()
                    && !table.rows.is_empty()
                    && !hidden
                {
                    self.push_block(Block::Table(table));
                }
            }
            Kind::Row => {
                self.flush();
                self.end_cell();
                self.end_row(hidden);
            }
            Kind::Cell => {
                self.flush();
                self.end_cell();
            }
        }
    }

    fn wrap_link(&mut self, target: String, inlines: Vec<Inline>) {
        let linked = linked(target, inlines);
        self.sink().extend(linked);
    }

    fn end_cell(&mut self) {
        if let Some(Container::Cell { .. }) = self.containers.last()
            && let Some(Container::Cell { cell }) = self.containers.pop()
            && let Some(Container::Table { row, .. }) = self.containers.last_mut()
        {
            row.get_or_insert_with(Row::default).cells.push(cell);
        }
    }

    fn end_row(&mut self, hidden: bool) {
        if let Some(Container::Table { table, row }) = self.containers.last_mut()
            && let Some(row) = row.take()
            && !hidden
            && !row.cells.is_empty()
        {
            table.rows.push(row);
        }
    }

    fn push_block(&mut self, block: Block) {
        for container in self.containers.iter_mut().rev() {
            match container {
                Container::Blocks(blocks) => {
                    blocks.push(block);
                    return;
                }
                Container::Cell { cell } => {
                    cell.blocks.push(block);
                    return;
                }
                Container::Table { .. } => {}
            }
        }
    }

    fn role(&mut self) -> Role {
        let scope = self.top_scope();
        match scope.role {
            ScopeRole::Body => Role::Body,
            ScopeRole::Item => match self.items.last_mut().and_then(Option::take) {
                Some(marker) => Role::ListItem {
                    depth: u8::try_from(scope.lists.saturating_sub(1).min(MAX_LIST_DEPTH))
                        .unwrap_or(0),
                    marker,
                },
                None => Role::Body,
            },
            ScopeRole::Heading(level) => Role::Heading { level, label: None },
            ScopeRole::Code => Role::Code,
            ScopeRole::Quote => Role::Quote,
        }
    }

    fn flush(&mut self) {
        if let Some((target, inlines)) = self.links.last_mut() {
            let taken = mem::take(inlines);
            let target = target.clone();
            self.inlines.extend(linked(target, taken));
        }
        let inlines = mem::take(&mut self.inlines);
        self.flush_inlines(inlines);
    }

    fn flush_inlines(&mut self, inlines: Vec<Inline>) {
        self.last_space = false;
        if !inlines.iter().any(has_content) {
            return;
        }
        let role = self.role();
        if role == Role::Code {
            for line in inlines
                .split(|inline| *inline == Inline::LineBreak)
                .filter(|line| line.iter().any(has_content))
            {
                self.push_block(Block::Paragraph(Paragraph {
                    role: Role::Code,
                    inlines: line.to_vec(),
                    ..Default::default()
                }));
            }
            return;
        }
        self.push_block(Block::Paragraph(Paragraph {
            role,
            inlines,
            ..Default::default()
        }));
    }

    fn finish(mut self) -> Vec<Block> {
        self.pop_to(0);
        self.flush();
        while self.containers.len() > 1 {
            match self.containers.pop() {
                Some(Container::Cell { cell }) => {
                    if let Some(Container::Table { row, .. }) = self.containers.last_mut() {
                        row.get_or_insert_with(Row::default).cells.push(cell);
                    }
                }
                Some(Container::Table { mut table, row }) => {
                    table.rows.extend(row.filter(|row| !row.cells.is_empty()));
                    if !table.rows.is_empty() {
                        self.push_block(Block::Table(table));
                    }
                }
                Some(Container::Blocks(blocks)) => {
                    for block in blocks {
                        self.push_block(block);
                    }
                }
                None => break,
            }
        }
        match self.containers.pop() {
            Some(Container::Blocks(blocks)) => blocks,
            _ => Vec::new(),
        }
    }
}

fn linked(target: String, inlines: Vec<Inline>) -> Vec<Inline> {
    if inlines.is_empty() || target.is_empty() {
        inlines
    } else {
        vec![Inline::Link { target, inlines }]
    }
}

fn has_content(inline: &Inline) -> bool {
    match inline {
        Inline::Text { text, .. } => !text.trim().is_empty(),
        Inline::Link { inlines, .. } => inlines.iter().any(has_content),
        Inline::LineBreak | Inline::Anchor(_) => false,
        _ => true,
    }
}

fn styled(name: &str, tag: &Tag, inherited: TextStyle) -> TextStyle {
    let mut style = inherited;
    match name {
        "b" | "strong" | "th" => style.bold = true,
        "i" | "em" | "cite" | "dfn" | "var" | "address" => style.italic = true,
        "u" | "ins" => style.underline = true,
        "s" | "strike" | "del" => style.strike = true,
        "code" | "kbd" | "samp" | "tt" => style.code = true,
        "sup" => style.vertical = Vertical::Superscript,
        "sub" => style.vertical = Vertical::Subscript,
        "mark" => style.highlight = true,
        _ => {}
    }
    for (property, value) in tag
        .attribute("style")
        .into_iter()
        .flat_map(css::declarations)
    {
        let value = value.to_ascii_lowercase();
        match property.as_str() {
            "font-weight" => {
                style.bold = match value.as_str() {
                    "bold" | "bolder" => true,
                    "normal" | "lighter" => false,
                    number => number
                        .parse::<u32>()
                        .map_or(style.bold, |weight| weight >= 600),
                };
            }
            "font-style" => {
                style.italic = value.starts_with("italic") || value.starts_with("oblique")
            }
            "text-decoration" | "text-decoration-line" => {
                if value.contains("none") {
                    style.underline = false;
                    style.strike = false;
                }
                if value.contains("underline") {
                    style.underline = true;
                }
                if value.contains("line-through") {
                    style.strike = true;
                }
            }
            _ => {}
        }
    }
    style
}

#[cfg(test)]
#[path = "html.test.rs"]
mod tests;
