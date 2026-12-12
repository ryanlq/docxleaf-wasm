use std::collections::HashMap;

use crate::model::Alignment;
use crate::model::Role;
use crate::model::TextStyle;
use crate::model::Vertical;
use crate::numbering::left_indent;
use crate::xml::Element;
use crate::xml::Ns;
use crate::xml::Properties;

const MAX_CHAIN: usize = 64;

/// The paragraph-level format a style chain defines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ParagraphFormat {
    pub(crate) alignment: Option<Alignment>,
    pub(crate) space_before: Option<u32>,
    pub(crate) space_after: Option<u32>,
    pub(crate) line_height: Option<u32>,
    pub(crate) indent_left: Option<u32>,
    pub(crate) indent_right: Option<u32>,
    pub(crate) indent_first_line: Option<i32>,
}

impl ParagraphFormat {
    pub(crate) fn under(&self, parent: &Self) -> Self {
        Self {
            alignment: self.alignment.or(parent.alignment),
            space_before: self.space_before.or(parent.space_before),
            space_after: self.space_after.or(parent.space_after),
            line_height: self.line_height.or(parent.line_height),
            indent_left: self.indent_left.or(parent.indent_left),
            indent_right: self.indent_right.or(parent.indent_right),
            indent_first_line: self.indent_first_line.or(parent.indent_first_line),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Styles {
    by_id: HashMap<String, StyleDef>,
    base_font: Option<String>,
    defaults: RunDef,
    default_paragraph_format: ParagraphFormat,
    default_paragraph: Option<String>,
    default_character: Option<String>,
    default_table: Option<String>,
    cascades: HashMap<String, RunDef>,
    language: Option<String>,
    theme: HashMap<String, String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Toggles {
    bold: bool,
    italic: bool,
    strike: bool,
    caps: bool,
    small_caps: bool,
    vanish: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RunBase {
    pub(crate) style: TextStyle,
    double_strike: bool,
    look: bool,
    defaults: Toggles,
    paragraph: Toggles,
    size: Option<u32>,
    color: Option<String>,
    shading: Option<String>,
    spacing: Option<i32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CharacterRun {
    pub(crate) link: bool,
    toggles: Toggles,
    double_strike: Option<bool>,
    underline: Option<bool>,
    vertical: Option<Vertical>,
    code: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ParagraphFacts {
    pub(crate) heading: Option<Role>,
    pub(crate) numbering: Option<NumberingRef>,
    pub(crate) quote: bool,
    pub(crate) code: bool,
    pub(crate) indent: Option<i64>,
    pub(crate) format: ParagraphFormat,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NumberingRef {
    pub(crate) num_id: String,
    pub(crate) level: u8,
    pub(crate) direct: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct StyleDef {
    numbering_kind: bool,
    name: Option<String>,
    based_on: Option<String>,
    outline_level: Option<u32>,
    num_id: Option<String>,
    num_level: Option<u8>,
    indent: Option<i64>,
    run: RunDef,
    format: ParagraphFormat,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RunDef {
    bold: Option<bool>,
    italic: Option<bool>,
    strike: Option<bool>,
    double_strike: Option<bool>,
    underline: Option<bool>,
    highlight: Option<bool>,
    caps: Option<bool>,
    small_caps: Option<bool>,
    vanish: Option<bool>,
    vertical: Option<Vertical>,
    font: Option<String>,
    size: Option<u32>,
    color: Option<String>,
    shading: Option<String>,
    spacing: Option<i32>,
}

pub(crate) fn toggle_is_on(element: Element<'_>) -> bool {
    !matches!(element.attribute(Ns::W, "val"), Some("false" | "0" | "off"))
}

impl RunDef {
    fn read(run: &Properties<'_>) -> Self {
        Self {
            bold: run.child("b").map(toggle_is_on),
            italic: run.child("i").map(toggle_is_on),
            strike: run.child("strike").map(toggle_is_on),
            double_strike: run.child("dstrike").map(toggle_is_on),
            underline: run.child("u").and_then(underline_of),
            highlight: run.child("highlight").and_then(highlight_of),
            caps: run.child("caps").map(toggle_is_on),
            small_caps: run.child("smallCaps").map(toggle_is_on),
            vanish: run.child("vanish").map(toggle_is_on),
            vertical: run.child("vertAlign").and_then(vertical_of),
            font: font_of(run),
            size: run.child("sz").and_then(size_of),
            color: run.child("color").and_then(color_of),
            shading: run.child("shd").and_then(shading_of),
            spacing: run.child("spacing").and_then(letter_spacing_of),
        }
    }

    fn under(&self, parent: &Self) -> Self {
        Self {
            bold: self.bold.or(parent.bold),
            italic: self.italic.or(parent.italic),
            strike: self.strike.or(parent.strike),
            double_strike: self.double_strike.or(parent.double_strike),
            underline: self.underline.or(parent.underline),
            highlight: self.highlight.or(parent.highlight),
            caps: self.caps.or(parent.caps),
            small_caps: self.small_caps.or(parent.small_caps),
            vanish: self.vanish.or(parent.vanish),
            vertical: self.vertical.or(parent.vertical),
            font: self.font.clone().or_else(|| parent.font.clone()),
            size: self.size.or(parent.size),
            color: self.color.clone().or_else(|| parent.color.clone()),
            shading: self.shading.clone().or_else(|| parent.shading.clone()),
            spacing: self.spacing.or(parent.spacing),
        }
    }

    fn toggles(&self) -> Toggles {
        Toggles {
            bold: self.bold.unwrap_or(false),
            italic: self.italic.unwrap_or(false),
            strike: self.strike.unwrap_or(false),
            caps: self.caps.unwrap_or(false),
            small_caps: self.small_caps.unwrap_or(false),
            vanish: self.vanish.unwrap_or(false),
        }
    }
}

impl Toggles {
    fn without_emphasis(self) -> Self {
        Self {
            caps: self.caps,
            small_caps: self.small_caps,
            vanish: self.vanish,
            ..Self::default()
        }
    }

    fn switched_by(self, other: Self) -> Self {
        Self {
            bold: self.bold != other.bold,
            italic: self.italic != other.italic,
            strike: self.strike != other.strike,
            caps: self.caps != other.caps,
            small_caps: self.small_caps != other.small_caps,
            vanish: self.vanish != other.vanish,
        }
    }

    fn either(self, other: Self) -> Self {
        Self {
            bold: self.bold || other.bold,
            italic: self.italic || other.italic,
            strike: self.strike || other.strike,
            caps: self.caps || other.caps,
            small_caps: self.small_caps || other.small_caps,
            vanish: self.vanish || other.vanish,
        }
    }

    fn toggled_by(self, paragraph: Self, character: Self) -> Self {
        let flip =
            |default: bool, paragraph: bool, character: bool| default || paragraph != character;
        Self {
            bold: flip(self.bold, paragraph.bold, character.bold),
            italic: flip(self.italic, paragraph.italic, character.italic),
            strike: flip(self.strike, paragraph.strike, character.strike),
            caps: flip(self.caps, paragraph.caps, character.caps),
            small_caps: flip(self.small_caps, paragraph.small_caps, character.small_caps),
            vanish: flip(self.vanish, paragraph.vanish, character.vanish),
        }
    }
}

pub(crate) fn conveys_look(role: &Role) -> bool {
    matches!(
        role,
        Role::Heading { .. } | Role::Title | Role::Quote | Role::Code
    )
}

impl RunBase {
    pub(crate) fn in_table(self, table: Toggles) -> Self {
        let mut paragraph = self.paragraph.switched_by(table);
        if self.look {
            paragraph = paragraph.without_emphasis();
        }
        let toggles = self.defaults.either(paragraph);
        let mut style = self.style;
        style.bold = toggles.bold;
        style.italic = toggles.italic;
        style.strike = toggles.strike || self.double_strike;
        style.caps = toggles.caps;
        style.small_caps = toggles.small_caps;
        Self {
            style,
            paragraph,
            ..self
        }
    }

    pub(crate) fn hides(&self, character: &CharacterRun) -> bool {
        self.defaults
            .toggled_by(self.paragraph, character.toggles)
            .vanish
    }

    pub(crate) fn strikes(&self, character: &CharacterRun) -> (bool, bool) {
        let toggles = self.defaults.toggled_by(self.paragraph, character.toggles);
        (
            toggles.strike,
            character.double_strike.unwrap_or(self.double_strike),
        )
    }

    pub(crate) fn apply(&self, character: &CharacterRun) -> TextStyle {
        let toggles = self.defaults.toggled_by(self.paragraph, character.toggles);
        TextStyle {
            bold: toggles.bold,
            italic: toggles.italic,
            strike: toggles.strike || character.double_strike.unwrap_or(self.double_strike),
            caps: toggles.caps,
            small_caps: toggles.small_caps,
            underline: character.underline.unwrap_or(self.style.underline),
            highlight: self.style.highlight,
            vertical: character.vertical.unwrap_or(self.style.vertical),
            code: character.code.unwrap_or(self.style.code),
            font_size: self.size,
            font_family: self.style.font_family.clone(),
            color: self.color.clone(),
            shading: self.shading.clone(),
            letter_spacing: self.spacing,
        }
    }
}

impl StyleDef {
    fn read(style: Element<'_>) -> Self {
        let value_of = |name: &str| {
            style
                .child(Ns::W, name)
                .and_then(|element| element.attribute(Ns::W, "val"))
                .map(str::to_string)
        };
        let mut def = Self {
            name: value_of("name"),
            based_on: value_of("basedOn"),
            ..Self::default()
        };
        {
            let paragraph = style.properties("pPr");
            def.outline_level = paragraph
                .child("outlineLvl")
                .and_then(|element| element.attribute(Ns::W, "val"))
                .and_then(|value| value.trim().parse().ok());
            let numbering = |name: &'static str| {
                paragraph
                    .all("numPr")
                    .filter_map(|numbering| numbering.child(Ns::W, name))
                    .last()
                    .and_then(|element| element.attribute(Ns::W, "val"))
            };
            def.num_id = numbering("numId").map(|value| value.trim().to_string());
            def.num_level = numbering("ilvl").and_then(|value| value.trim().parse().ok());
            def.indent = paragraph.child("ind").and_then(left_indent);
            def.format = paragraph_format_of(&paragraph);
        }
        def.run = RunDef::read(&style.properties("rPr"));
        def
    }

    fn heading_decision(&self) -> Option<Option<Role>> {
        if let Some(role) = self.name.as_deref().and_then(heading_of_name) {
            return Some(Some(role));
        }
        match self.outline_level? {
            level @ 0..=8 => Some(Some(Role::Heading {
                level: u8::try_from(level.saturating_add(1).min(6)).ok()?,
                label: None,
            })),
            9 => Some(None),
            _ => None,
        }
    }
}

/// A half-point size, such as 24 for 12 pt.
pub(crate) fn size_of(element: Element<'_>) -> Option<u32> {
    element
        .attribute(Ns::W, "val")
        .and_then(|value| value.trim().parse::<u32>().ok())
        .filter(|size| *size > 0)
}

/// A color as a hexadecimal string, such as `"FF0000"`.
pub(crate) fn color_of(element: Element<'_>) -> Option<String> {
    element
        .attribute(Ns::W, "val")
        .map(|value| value.trim().to_string())
        .filter(|color| !color.is_empty())
        .map(|color| format!("#{}", color.to_ascii_uppercase()))
}

/// The fill of a shading element, as a hexadecimal string.
pub(crate) fn shading_of(element: Element<'_>) -> Option<String> {
    element
        .attribute(Ns::W, "fill")
        .map(|value| value.trim().to_string())
        .filter(|fill| !fill.is_empty() && fill != "auto")
        .map(|fill| format!("#{}", fill.to_ascii_uppercase()))
}

/// The extra space between letters, in twentieths of a point.
pub(crate) fn letter_spacing_of(element: Element<'_>) -> Option<i32> {
    element
        .attribute(Ns::W, "val")
        .and_then(|value| value.trim().parse::<i32>().ok())
}

pub(crate) fn alignment_of(value: &str) -> Option<crate::model::Alignment> {
    match value.trim() {
        "center" => Some(crate::model::Alignment::Center),
        "right" => Some(crate::model::Alignment::Right),
        "both" => Some(crate::model::Alignment::Justify),
        "distribute" => Some(crate::model::Alignment::Distribute),
        _ => None,
    }
}

/// The vertical alignment of a cell, from `w:vAlign`.
pub(crate) fn vertical_align_of(value: &str) -> Option<crate::model::VerticalAlign> {
    match value.trim() {
        "top" => Some(crate::model::VerticalAlign::Top),
        "center" => Some(crate::model::VerticalAlign::Center),
        "bottom" => Some(crate::model::VerticalAlign::Bottom),
        _ => None,
    }
}

const UNDERLINES: [&str; 17] = [
    "single",
    "words",
    "double",
    "thick",
    "dotted",
    "dottedHeavy",
    "dash",
    "dashedHeavy",
    "dashLong",
    "dashLongHeavy",
    "dotDash",
    "dashDotHeavy",
    "dotDotDash",
    "dashDotDotHeavy",
    "wave",
    "wavyHeavy",
    "wavyDouble",
];

const HIGHLIGHTS: [&str; 16] = [
    "black",
    "blue",
    "cyan",
    "green",
    "magenta",
    "red",
    "yellow",
    "white",
    "darkBlue",
    "darkCyan",
    "darkGreen",
    "darkMagenta",
    "darkRed",
    "darkYellow",
    "darkGray",
    "lightGray",
];

pub(crate) fn underline_of(element: Element<'_>) -> Option<bool> {
    match element.attribute(Ns::W, "val")? {
        value if UNDERLINES.contains(&value) => Some(true),
        "none" | "true" | "false" | "1" | "0" | "on" | "off" => Some(false),
        _ => None,
    }
}

pub(crate) fn highlight_of(element: Element<'_>) -> Option<bool> {
    match element.attribute(Ns::W, "val")? {
        value if HIGHLIGHTS.contains(&value) => Some(true),
        "none" => Some(false),
        _ => None,
    }
}

fn is_link_name(name: &str) -> bool {
    is_named(name, &["hyperlink", "followedhyperlink"])
}

pub(crate) fn vertical_of(element: Element<'_>) -> Option<Vertical> {
    match element.attribute(Ns::W, "val")? {
        "superscript" => Some(Vertical::Superscript),
        "subscript" => Some(Vertical::Subscript),
        "baseline" => Some(Vertical::Baseline),
        _ => None,
    }
}

pub(crate) fn font_of(properties: &Properties<'_>) -> Option<String> {
    let mut ascii_theme = None;
    let mut ascii = None;
    let mut h_ansi_theme = None;
    let mut h_ansi = None;
    for fonts in properties.all("rFonts") {
        ascii_theme = fonts.attribute(Ns::W, "asciiTheme").or(ascii_theme);
        ascii = fonts.attribute(Ns::W, "ascii").or(ascii);
        h_ansi_theme = fonts.attribute(Ns::W, "hAnsiTheme").or(h_ansi_theme);
        h_ansi = fonts.attribute(Ns::W, "hAnsi").or(h_ansi);
    }
    if ascii_theme.is_some() {
        return None;
    }
    let themed = h_ansi_theme.is_some();
    ascii
        .or_else(|| (!themed).then_some(h_ansi).flatten())
        .map(str::trim)
        .filter(|font| !font.is_empty())
        .map(str::to_string)
}

fn is_monospace(font: &str) -> bool {
    font.split(|character: char| !character.is_alphanumeric())
        .map(str::to_lowercase)
        .any(|word| {
            word.ends_with("mono")
                || word.ends_with("coding")
                || MONOSPACE_WORDS.contains(&word.as_str())
        })
}

const MONOSPACE_WORDS: [&str; 14] = [
    "monospace",
    "monospaced",
    "courier",
    "consolas",
    "menlo",
    "monaco",
    "console",
    "typewriter",
    "inconsolata",
    "code",
    "hack",
    "fixedsys",
    "terminal",
    "cousine",
];

const CODE_PARAGRAPH_NAMES: [&str; 6] = [
    "html preformatted",
    "preformatted text",
    "source code",
    "code",
    "code block",
    "macro text",
];

const CODE_RUN_NAMES: [&str; 10] = [
    "html code",
    "html keyboard",
    "html typewriter",
    "html sample",
    "source text",
    "verbatim char",
    "code",
    "code char",
    "inline code",
    "macro text char",
];

fn is_named(name: &str, names: &[&str]) -> bool {
    let lowered = name.trim().to_lowercase();
    names.contains(&lowered.as_str())
}

const QUOTE_NAMES: [&str; 5] = [
    "quote",
    "intense quote",
    "block text",
    "block quotation",
    "quotations",
];

fn is_quote_name(name: &str) -> bool {
    is_named(name, &QUOTE_NAMES)
}

fn is_code_paragraph_name(name: &str) -> bool {
    is_named(name, &CODE_PARAGRAPH_NAMES)
}

fn is_code_run_name(name: &str) -> bool {
    is_named(name, &CODE_RUN_NAMES)
}

fn heading_of_name(name: &str) -> Option<Role> {
    let lowered = name.trim().to_lowercase();
    if lowered == "title" {
        return Some(Role::Title);
    }
    let number = lowered.strip_prefix("heading")?.trim_start();
    let level: u8 = number.parse().ok()?;
    (1..=9).contains(&level).then_some(Role::Heading {
        level: level.min(6),
        label: None,
    })
}

/// The paragraph-level format of a `w:pPr` element, from `w:jc`, `w:spacing`, and `w:ind`.
pub(crate) fn paragraph_format_of(paragraph: &Properties<'_>) -> ParagraphFormat {
    let alignment = paragraph
        .child("jc")
        .and_then(|element| element.attribute(Ns::W, "val"))
        .and_then(alignment_of);
    let spacing = paragraph.child("spacing");
    let line_rule = spacing
        .and_then(|spacing| spacing.attribute(Ns::W, "lineRule"))
        .unwrap_or("auto");
    let line_height = spacing
        .and_then(|spacing| spacing.attribute(Ns::W, "line"))
        .and_then(|value| value.trim().parse::<u32>().ok())
        .filter(|line| *line > 0)
        .map(|line| line);
    let indent = paragraph.child("ind");
    ParagraphFormat {
        alignment,
        space_before: spacing
            .and_then(|spacing| spacing.attribute(Ns::W, "before"))
            .and_then(|value| value.trim().parse::<u32>().ok())
            .filter(|space| *space > 0),
        space_after: spacing
            .and_then(|spacing| spacing.attribute(Ns::W, "after"))
            .and_then(|value| value.trim().parse::<u32>().ok())
            .filter(|space| *space > 0),
        line_height,
        indent_left: indent
            .and_then(|indent| indent.attribute(Ns::W, "left"))
            .and_then(|value| value.trim().parse::<i64>().ok())
            .and_then(|value| u32::try_from(value.max(0)).ok())
            .filter(|space| *space > 0),
        indent_right: indent
            .and_then(|indent| indent.attribute(Ns::W, "right"))
            .and_then(|value| value.trim().parse::<i64>().ok())
            .and_then(|value| u32::try_from(value.max(0)).ok())
            .filter(|space| *space > 0),
        indent_first_line: indent
            .and_then(|indent| indent.attribute(Ns::W, "firstLine"))
            .and_then(|value| value.trim().parse::<i32>().ok())
            .or_else(|| {
                indent
                    .and_then(|indent| indent.attribute(Ns::W, "hanging"))
                    .and_then(|value| value.trim().parse::<i32>().ok())
                    .map(|value| -value)
            })
            .filter(|space| *space != 0),
    }
}

impl Styles {
    pub(crate) fn parse(root: Element<'_>, theme: &HashMap<String, String>) -> Self {
        let mut by_id = HashMap::new();
        for style in root.elements().filter(|element| element.is(Ns::W, "style")) {
            let Some(id) = style.attribute(Ns::W, "styleId") else {
                continue;
            };
            let mut def = StyleDef::read(style);
            def.numbering_kind = style.attribute(Ns::W, "type") == Some("numbering");
            by_id.entry(id.to_string()).or_insert(def);
        }
        let default_of = |kind: &str| {
            root.elements()
                .find(|style| {
                    style.is(Ns::W, "style")
                        && style.attribute(Ns::W, "type") == Some(kind)
                        && style
                            .attribute(Ns::W, "default")
                            .is_some_and(|value| matches!(value, "1" | "true" | "on"))
                })
                .and_then(|style| style.attribute(Ns::W, "styleId"))
                .map(str::to_string)
        };
        let default_run = root
            .child(Ns::W, "docDefaults")
            .and_then(|defaults| defaults.child(Ns::W, "rPrDefault"))
            .map(|default| default.properties("rPr"));
        let defaults = default_run.as_ref().map(RunDef::read).unwrap_or_default();
        let default_paragraph_format = root
            .child(Ns::W, "docDefaults")
            .and_then(|defaults| defaults.child(Ns::W, "pPrDefault"))
            .map(|default| paragraph_format_of(&default.properties("pPr")))
            .unwrap_or_default();
        let language = default_run
            .as_ref()
            .and_then(|properties| properties.child("lang"))
            .and_then(|lang| lang.attribute(Ns::W, "val"))
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let mut styles = Self {
            by_id,
            base_font: None,
            defaults,
            default_paragraph_format,
            default_paragraph: default_of("paragraph"),
            default_character: default_of("character"),
            default_table: default_of("table"),
            cascades: HashMap::new(),
            language,
            theme: theme.clone(),
        };
        styles.cascades = styles.resolve_cascades();
        styles.resolve_theme_colors();
        let normal_font = styles
            .default_paragraph
            .as_deref()
            .and_then(|id| styles.font_of_chain(id));
        styles.base_font = normal_font.or_else(|| styles.defaults.font.clone());
        styles
    }

    fn resolve_theme_colors(&mut self) {
        if self.theme.is_empty() {
            return;
        }
        let theme = self.theme.clone();
        let resolve = |color: &mut Option<String>| {
            if let Some(color) = color
                && let Some(hex) = theme.get(&color.as_str().trim().to_ascii_lowercase())
            {
                *color = hex.clone();
            }
        };
        for def in self.by_id.values_mut() {
            resolve(&mut def.run.color);
        }
        resolve(&mut self.defaults.color);
        for cascade in self.cascades.values_mut() {
            resolve(&mut cascade.color);
        }
    }

    /// The theme color a `w:color` value such as `accent1` names, when the part is present.
    pub(crate) fn theme_color(&self, token: &str) -> Option<&str> {
        self.theme
            .get(&token.trim().to_ascii_lowercase())
            .map(|hex| hex.as_str())
    }

    pub(crate) fn language(&self) -> Option<&str> {
        self.language.as_deref()
    }

    fn resolve_cascades(&self) -> HashMap<String, RunDef> {
        let mut resolved: HashMap<String, RunDef> = HashMap::with_capacity(self.by_id.len());
        for start in self.by_id.keys() {
            if resolved.contains_key(start) {
                continue;
            }
            let mut path: Vec<&str> = Vec::new();
            let mut next = Some(start.as_str());
            while let Some(id) = next {
                if path.len() >= MAX_CHAIN || path.contains(&id) || resolved.contains_key(id) {
                    break;
                }
                let Some((key, def)) = self.by_id.get_key_value(id) else {
                    break;
                };
                path.push(key.as_str());
                next = def.based_on.as_deref();
            }
            let mut below = next
                .and_then(|id| resolved.get(id))
                .cloned()
                .unwrap_or_default();
            for id in path.into_iter().rev() {
                let Some(def) = self.by_id.get(id) else {
                    continue;
                };
                below = def.run.under(&below);
                resolved.insert(id.to_string(), below.clone());
            }
        }
        resolved
    }

    fn cascade(&self, style_id: &str) -> RunDef {
        self.cascades.get(style_id).cloned().unwrap_or_default()
    }

    fn font_of_chain(&self, style_id: &str) -> Option<String> {
        self.chain(style_id)
            .into_iter()
            .find_map(|def| def.run.font.clone())
    }

    pub(crate) fn is_code_font(&self, font: &str) -> bool {
        is_monospace(font)
            && !self
                .base_font
                .as_deref()
                .is_some_and(|base| base.eq_ignore_ascii_case(font))
    }

    fn has_code_font(&self, chain: &[&StyleDef]) -> bool {
        chain
            .iter()
            .find_map(|def| def.run.font.as_deref())
            .is_some_and(|font| self.is_code_font(font))
    }

    fn chain(&self, style_id: &str) -> Vec<&StyleDef> {
        let mut visited: Vec<&str> = Vec::new();
        let mut chain = Vec::new();
        let mut next = Some(style_id);
        while let Some(id) = next {
            if chain.len() >= MAX_CHAIN || visited.contains(&id) {
                break;
            }
            let Some((key, def)) = self.by_id.get_key_value(id) else {
                break;
            };
            visited.push(key.as_str());
            chain.push(def);
            next = def.based_on.as_deref();
        }
        chain
    }

    pub(crate) fn default_paragraph_format(&self) -> ParagraphFormat {
        self.default_paragraph_format.clone()
    }

    pub(crate) fn paragraph(&self, style_id: &str) -> ParagraphFacts {
        let chain = self.chain(style_id);
        let heading = chain
            .iter()
            .find_map(|def| def.heading_decision())
            .flatten();
        let numbering = chain
            .iter()
            .find(|def| def.num_id.is_some())
            .and_then(|def| {
                let num_id = def.num_id.as_deref()?;
                (num_id != "0").then(|| NumberingRef {
                    num_id: num_id.to_string(),
                    level: def.num_level.unwrap_or(0),
                    direct: false,
                })
            });
        let named = |test: fn(&str) -> bool| {
            chain
                .iter()
                .any(|def| def.name.as_deref().is_some_and(test))
        };
        let mut format = self.default_paragraph_format();
        for def in chain.iter().rev() {
            format = def.format.under(&format);
        }
        ParagraphFacts {
            heading,
            numbering,
            quote: named(is_quote_name),
            code: named(is_code_paragraph_name) || self.has_code_font(&chain),
            indent: chain.iter().find_map(|def| def.indent),
            format,
        }
    }

    pub(crate) fn is_link_style(&self, style_id: &str) -> bool {
        is_link_name(style_id)
            || self
                .chain(style_id)
                .iter()
                .any(|def| def.name.as_deref().is_some_and(is_link_name))
    }

    pub(crate) fn character(&self, style_id: Option<&str>) -> CharacterRun {
        let Some(style_id) = style_id.or(self.default_character.as_deref()) else {
            return CharacterRun::default();
        };
        let chain = self.chain(style_id);
        let link = self.is_link_style(style_id);
        let cascade = self.cascade(style_id);
        let code_named = chain
            .iter()
            .any(|def| def.name.as_deref().is_some_and(is_code_run_name));
        let code_font = cascade.font.as_deref().map(|font| self.is_code_font(font));
        CharacterRun {
            link,
            toggles: cascade.toggles(),
            double_strike: cascade.double_strike,
            underline: if link { Some(false) } else { cascade.underline },
            vertical: cascade.vertical,
            code: if code_named { Some(true) } else { code_font },
        }
    }

    pub(crate) fn table_toggles(&self, style_id: Option<&str>) -> Toggles {
        style_id
            .filter(|id| self.by_id.contains_key(*id))
            .or(self.default_table.as_deref())
            .map(|id| self.cascade(id).toggles())
            .unwrap_or_default()
    }

    pub(crate) fn paragraph_run(&self, style_id: Option<&str>, role: &Role) -> RunBase {
        let style_id = style_id
            .filter(|id| self.by_id.contains_key(*id))
            .or(self.default_paragraph.as_deref());
        let paragraph = style_id.map(|id| self.cascade(id)).unwrap_or_default();
        let look = conveys_look(role);
        let (mut defaults, mut own) = (self.defaults.toggles(), paragraph.toggles());
        let (mut underline, mut highlight, mut double_strike) = (
            paragraph.underline.or(self.defaults.underline),
            paragraph.highlight.or(self.defaults.highlight),
            paragraph.double_strike.or(self.defaults.double_strike),
        );
        if look {
            (defaults, own) = (defaults.without_emphasis(), own.without_emphasis());
            (underline, highlight, double_strike) = (None, None, None);
        }
        let toggles = defaults.either(own);
        let double_strike = double_strike.unwrap_or(false);
        let size = paragraph
            .size
            .or(self.defaults.size)
            .filter(|size| *size > 0);
        let color = paragraph
            .color
            .clone()
            .or_else(|| self.defaults.color.clone());
        let shading = paragraph
            .shading
            .clone()
            .or_else(|| self.defaults.shading.clone());
        let spacing = paragraph.spacing.or(self.defaults.spacing);
        RunBase {
            double_strike,
            look,
            style: TextStyle {
                bold: toggles.bold,
                italic: toggles.italic,
                strike: toggles.strike || double_strike,
                caps: toggles.caps,
                small_caps: toggles.small_caps,
                underline: underline.unwrap_or(false),
                highlight: highlight.unwrap_or(false),
                vertical: paragraph
                    .vertical
                    .or(self.defaults.vertical)
                    .unwrap_or_default(),
                code: false,
                font_size: size,
                font_family: paragraph
                    .font
                    .clone()
                    .or_else(|| self.defaults.font.clone()),
                color: color.clone(),
                shading: shading.clone(),
                letter_spacing: spacing,
            },
            defaults,
            paragraph: own,
            size,
            color,
            shading,
            spacing,
        }
    }

    pub(crate) fn numbering_style_num_id(&self, style_id: &str) -> Option<&str> {
        let chain = self.chain(style_id);
        if !chain.first()?.numbering_kind {
            return None;
        }
        chain.into_iter().find_map(|def| def.num_id.as_deref())
    }
}

/// The color scheme of `word/theme/theme1.xml`: a token such as `accent1` to a hex color.
/// The value of a DrawingML attribute, which is usually unprefixed.
fn theme_attribute(element: Element<'_>, name: &str) -> Option<String> {
    element
        .attribute(Ns::A, name)
        .or_else(|| element.attribute(Ns::None, name))
        .map(str::to_string)
}

pub(crate) fn parse_theme(root: Element<'_>) -> HashMap<String, String> {
    let mut theme = HashMap::new();
    let Some(scheme) = root
        .elements()
        .find(|element| element.is(Ns::A, "themeElements"))
        .and_then(|elements| elements.elements().find(|e| e.is(Ns::A, "clrScheme")))
    else {
        return theme;
    };
    for color in scheme.elements() {
        let name = match color.name() {
            "dk1" | "lt1" | "dk2" | "lt2" | "hlink" | "folHlink" => color.name(),
            name if name.starts_with("accent") && name.len() == 7 => name,
            _ => continue,
        };
        let hex = color
            .elements()
            .find_map(|value| {
                if value.is(Ns::A, "srgbClr") {
                    theme_attribute(value, "val")
                } else if value.is(Ns::A, "sysClr") {
                    theme_attribute(value, "lastClr").or_else(|| theme_attribute(value, "val"))
                } else {
                    None
                }
            })
            .map(|hex| hex.to_ascii_uppercase())
            .filter(|hex| hex.len() == 6);
        if let Some(hex) = hex {
            theme.insert(name.to_string(), hex);
        }
    }
    theme
}

#[cfg(test)]
#[path = "styles.test.rs"]
mod tests;
