use std::collections::HashMap;
use std::collections::HashSet;

use crate::model::Marker;
use crate::styles::NumberingRef;
use crate::styles::Styles;
use crate::styles::toggle_is_on;
use crate::xml::Element;
use crate::xml::Ns;

pub(crate) const LEVELS: usize = 9;
const MAX_LINK_STEPS: usize = 16;
const MAX_LETTER_REPEAT: u32 = 26;
pub(crate) const MAX_LABEL_CHARS: usize = 64;
const DEFAULT_LEVEL_INDENT: i64 = 720;
const WORD_DEFAULT: &str = "word default";
const STYLE_INSTANCE: &str = "style";
const DIRECT_INSTANCE: &str = "direct";
const GANADA: [char; 14] = [
    '가', '나', '다', '라', '마', '바', '사', '아', '자', '차', '카', '타', '파', '하',
];
const CHOSUNG: [char; 14] = [
    'ㄱ', 'ㄴ', 'ㄷ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅅ', 'ㅇ', 'ㅈ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ',
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Numbering {
    abstracts: HashMap<String, AbstractNum>,
    nums: HashMap<String, Num>,
    word_default: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct AbstractNum {
    levels: [Option<Level>; LEVELS],
    style_link: Option<String>,
    source: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Level {
    pub(crate) start: u32,
    pub(crate) format: String,
    pub(crate) text: String,
    pub(crate) restart: Option<u32>,
    pub(crate) legal: bool,
    pub(crate) indent: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Num {
    abstract_id: String,
    overrides: Vec<LevelOverride>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct LevelOverride {
    index: usize,
    start: Option<u32>,
    level: Option<Level>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counters {
    states: HashMap<String, [LevelState; LEVELS]>,
    seen: HashSet<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct LevelState {
    value: Option<u32>,
    start_override: Option<u32>,
}

fn value_of<'a>(parent: Element<'a>, name: &str) -> Option<&'a str> {
    parent
        .child(Ns::W, name)
        .and_then(|element| element.attribute(Ns::W, "val"))
}

fn level_index(element: Element<'_>) -> Option<usize> {
    let index: usize = element.attribute(Ns::W, "ilvl")?.trim().parse().ok()?;
    (index < LEVELS).then_some(index)
}

impl Level {
    fn read(element: Element<'_>) -> Self {
        Self {
            start: value_of(element, "start")
                .and_then(|value| value.trim().parse().ok())
                .unwrap_or(0),
            format: value_of(element, "numFmt").unwrap_or("decimal").to_string(),
            text: value_of(element, "lvlText")
                .unwrap_or_default()
                .chars()
                .take(MAX_LABEL_CHARS)
                .collect(),
            restart: value_of(element, "lvlRestart").and_then(|value| value.trim().parse().ok()),
            legal: element.child(Ns::W, "isLgl").is_some_and(toggle_is_on),
            indent: element.properties("pPr").child("ind").and_then(left_indent),
        }
    }
}

impl AbstractNum {
    fn read(element: Element<'_>) -> Self {
        let mut levels: [Option<Level>; LEVELS] = Default::default();
        for level in element.elements().filter(|e| e.is(Ns::W, "lvl")) {
            if let Some(slot) = level_index(level).and_then(|index| levels.get_mut(index))
                && slot.is_none()
            {
                *slot = Some(Level::read(level));
            }
        }
        Self {
            levels,
            style_link: value_of(element, "numStyleLink").map(str::to_string),
            source: String::new(),
        }
    }
}

impl Num {
    fn read(element: Element<'_>) -> Option<Self> {
        let abstract_id = value_of(element, "abstractNumId")?.trim().to_string();
        let overrides = element
            .elements()
            .filter(|e| e.is(Ns::W, "lvlOverride"))
            .filter_map(|over| {
                Some(LevelOverride {
                    index: level_index(over)?,
                    start: value_of(over, "startOverride")
                        .and_then(|value| value.trim().parse().ok()),
                    level: over.child(Ns::W, "lvl").map(Level::read),
                })
            })
            .collect();
        Some(Self {
            abstract_id,
            overrides,
        })
    }

    fn replacement(&self, index: usize) -> Option<&Level> {
        self.overrides
            .iter()
            .find(|over| over.index == index && over.level.is_some())
            .and_then(|over| over.level.as_ref())
    }
}

impl Numbering {
    pub(crate) fn parse(root: Element<'_>, styles: &Styles) -> Self {
        let mut abstracts: HashMap<String, AbstractNum> = HashMap::new();
        let mut nums: HashMap<String, Num> = HashMap::new();
        for element in root.elements() {
            if element.is(Ns::W, "abstractNum") {
                if let Some(id) = element.attribute(Ns::W, "abstractNumId") {
                    abstracts
                        .entry(id.trim().to_string())
                        .or_insert_with(|| AbstractNum::read(element));
                }
            } else if element.is(Ns::W, "num")
                && let Some(id) = element.attribute(Ns::W, "numId")
                && let Some(num) = Num::read(element)
            {
                nums.entry(id.trim().to_string()).or_insert(num);
            }
        }
        let sources: Vec<(String, String)> = abstracts
            .keys()
            .map(|id| (id.clone(), resolve_source(id, &abstracts, &nums, styles)))
            .collect();
        for (id, source) in sources {
            if let Some(abstract_num) = abstracts.get_mut(&id) {
                abstract_num.source = source;
            }
        }
        Self {
            abstracts,
            nums,
            word_default: false,
        }
    }

    pub(crate) fn word_default() -> Self {
        let levels = std::array::from_fn(|index| {
            let position = index.saturating_add(1);
            Some(Level {
                start: 1,
                format: "decimal".to_string(),
                text: format!("%{position}."),
                restart: None,
                legal: false,
                indent: i64::try_from(position)
                    .ok()
                    .map(|position| position.saturating_mul(DEFAULT_LEVEL_INDENT)),
            })
        });
        let list = AbstractNum {
            levels,
            style_link: None,
            source: WORD_DEFAULT.to_string(),
        };
        let restarting = (0..LEVELS)
            .map(|index| LevelOverride {
                index,
                start: Some(1),
                level: None,
            })
            .collect();
        let nums = HashMap::from([
            (
                STYLE_INSTANCE.to_string(),
                Num {
                    abstract_id: WORD_DEFAULT.to_string(),
                    overrides: Vec::new(),
                },
            ),
            (
                DIRECT_INSTANCE.to_string(),
                Num {
                    abstract_id: WORD_DEFAULT.to_string(),
                    overrides: restarting,
                },
            ),
        ]);
        Self {
            abstracts: HashMap::from([(WORD_DEFAULT.to_string(), list)]),
            nums,
            word_default: true,
        }
    }

    pub(crate) fn add_list(&mut self, id: String, levels: [Option<Level>; LEVELS]) {
        self.abstracts.entry(id.clone()).or_insert(AbstractNum {
            levels,
            style_link: None,
            source: id,
        });
    }

    pub(crate) fn add_instance(
        &mut self,
        id: String,
        list: String,
        overrides: Vec<(usize, Option<u32>, Option<Level>)>,
    ) {
        let overrides = overrides
            .into_iter()
            .filter(|(index, _, _)| *index < LEVELS)
            .map(|(index, start, level)| LevelOverride {
                index,
                start,
                level,
            })
            .collect();
        self.nums.entry(id).or_insert(Num {
            abstract_id: list,
            overrides,
        });
    }

    pub(crate) fn instance(&self, reference: NumberingRef) -> NumberingRef {
        if !self.word_default {
            return reference;
        }
        let num_id = if reference.direct {
            DIRECT_INSTANCE
        } else {
            STYLE_INSTANCE
        };
        NumberingRef {
            num_id: num_id.to_string(),
            ..reference
        }
    }

    pub(crate) fn list_of(&self, num_id: &str) -> Option<&str> {
        let num = self.nums.get(num_id.trim())?;
        let declared = self.abstracts.get(&num.abstract_id)?;
        Some(declared.source.as_str())
    }

    pub(crate) fn indent(&self, num_id: &str, level: u8) -> Option<i64> {
        let num = self.nums.get(num_id.trim())?;
        let declared = self.abstracts.get(&num.abstract_id)?;
        let owner = self.abstracts.get(&declared.source)?;
        self.definition(num, owner, usize::from(level))?.indent
    }

    fn definition<'a>(
        &'a self,
        num: &'a Num,
        owner: &'a AbstractNum,
        index: usize,
    ) -> Option<&'a Level> {
        num.replacement(index)
            .or_else(|| owner.levels.get(index)?.as_ref())
    }
}

fn resolve_source(
    id: &str,
    abstracts: &HashMap<String, AbstractNum>,
    nums: &HashMap<String, Num>,
    styles: &Styles,
) -> String {
    let follow = |current: &str| -> Option<String> {
        let link = abstracts.get(current)?.style_link.as_deref()?;
        let num_id = styles.numbering_style_num_id(link)?;
        let num = nums.get(num_id.trim())?;
        abstracts
            .contains_key(&num.abstract_id)
            .then(|| num.abstract_id.clone())
    };
    let mut current = id.to_string();
    let mut visited = vec![current.clone()];
    for _ in 0..MAX_LINK_STEPS {
        let has_link = abstracts
            .get(&current)
            .is_some_and(|a| a.style_link.is_some());
        if !has_link {
            return current;
        }
        match follow(&current) {
            Some(next) if !visited.contains(&next) => {
                visited.push(next.clone());
                current = next;
            }
            _ => return id.to_string(),
        }
    }
    id.to_string()
}

impl Counters {
    pub(crate) fn next(
        &mut self,
        numbering: &Numbering,
        num_id: &str,
        level: u8,
    ) -> Option<Marker> {
        let index = usize::from(level);
        if index >= LEVELS {
            return None;
        }
        let num_id = num_id.trim();
        let num = numbering.nums.get(num_id)?;
        let declared = numbering.abstracts.get(&num.abstract_id)?;
        let owner = numbering.abstracts.get(&declared.source)?;
        let current = numbering.definition(num, owner, index)?;

        let states = self.states.entry(declared.source.clone()).or_default();
        if self.seen.insert(num_id.to_string()) {
            for over in &num.overrides {
                if let (Some(start), Some(state)) = (over.start, states.get_mut(over.index)) {
                    *state = LevelState {
                        value: None,
                        start_override: Some(start),
                    };
                }
            }
        }
        let state = states.get_mut(index)?;
        let value = match state.value {
            None => state.start_override.unwrap_or(current.start),
            Some(previous) => previous.saturating_add(1),
        };
        state.value = Some(value);
        state.start_override = None;
        for shallower in states.iter_mut().take(index) {
            if shallower.value.is_none() {
                shallower.value = shallower.start_override.take();
            }
        }
        for (deeper, state) in states.iter_mut().enumerate().skip(index.saturating_add(1)) {
            let restart = numbering
                .definition(num, owner, deeper)
                .and_then(|definition| definition.restart);
            let restarts = match restart {
                None => true,
                Some(0) => false,
                Some(named) => usize::try_from(named).is_ok_and(|named| index < named),
            };
            if restarts {
                state.value = None;
            }
        }

        let counters: [LevelState; LEVELS] = *states;
        if current.format == "bullet" {
            return Some(Marker::Bullet);
        }
        let own_pattern = format!("%{}.", index.saturating_add(1));
        if current.text == own_pattern && current.format == "decimal" {
            return Some(Marker::Number(value));
        }
        let label = expand(&current.text, |position| {
            let state = counters.get(position)?;
            let definition = numbering.definition(num, owner, position);
            let number = state
                .value
                .or(state.start_override)
                .or_else(|| definition.map(|d| d.start))
                .unwrap_or(0);
            let format = definition.map_or("decimal", |d| d.format.as_str());
            let format = if current.legal && !matches!(format, "decimal" | "decimalZero") {
                "decimal"
            } else {
                format
            };
            Some(format_number(format, number))
        });
        let label: String = label.trim().chars().take(MAX_LABEL_CHARS).collect();
        let label = label.trim_end();
        (!label.is_empty()).then(|| Marker::Label(label.to_string()))
    }
}

pub(crate) fn left_indent(indentation: Element<'_>) -> Option<i64> {
    ["start", "left"]
        .iter()
        .find_map(|name| indentation.attribute(Ns::W, name))
        .and_then(|value| value.trim().parse().ok())
}

fn expand(text: &str, level_text: impl Fn(usize) -> Option<String>) -> String {
    let mut expanded = String::new();
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if character == '%'
            && let Some(digit) = characters.peek().and_then(|next| next.to_digit(10))
            && (1..=9).contains(&digit)
            && let Some(position) = usize::try_from(digit.saturating_sub(1)).ok()
            && let Some(formatted) = level_text(position)
        {
            characters.next();
            expanded.push_str(&formatted);
        } else {
            expanded.push(character);
        }
    }
    expanded
}

pub(crate) fn format_number(format: &str, number: u32) -> String {
    let decimal = || number.to_string();
    match format {
        "decimalZero" if number < 10 => format!("0{number}"),
        "upperRoman" => roman(number).map_or_else(decimal, |text| text.to_uppercase()),
        "lowerRoman" => roman(number).unwrap_or_else(decimal),
        "upperLetter" => letters(number).map_or_else(decimal, |text| text.to_uppercase()),
        "lowerLetter" => letters(number).unwrap_or_else(decimal),
        "ordinal" => format!("{number}{}", ordinal_suffix(number)),
        "decimalEnclosedCircle" => number
            .checked_sub(1)
            .filter(|offset| *offset < 20)
            .and_then(|offset| char::from_u32(0x2460_u32.saturating_add(offset)))
            .map_or_else(decimal, String::from),
        "ganada" => cycle(&GANADA, number).map_or_else(decimal, String::from),
        "chosung" => cycle(&CHOSUNG, number).map_or_else(decimal, String::from),
        "numberInDash" => format!("- {number} -"),
        "none" => String::new(),
        _ => decimal(),
    }
}

fn cycle(table: &[char], number: u32) -> Option<char> {
    let offset = usize::try_from(number.checked_sub(1)?).ok()?;
    table.get(offset.checked_rem(table.len())?).copied()
}

fn roman(number: u32) -> Option<String> {
    if !(1..=3999).contains(&number) {
        return None;
    }
    const TABLE: [(u32, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut remaining = number;
    let mut text = String::new();
    for (value, symbol) in TABLE {
        while remaining >= value {
            text.push_str(symbol);
            remaining = remaining.saturating_sub(value);
        }
    }
    Some(text)
}

fn letters(number: u32) -> Option<String> {
    let offset = number.checked_sub(1)?;
    let repeat = offset.checked_div(26)?.saturating_add(1);
    if repeat > MAX_LETTER_REPEAT {
        return None;
    }
    let letter = char::from_u32(u32::from(b'a').saturating_add(offset.checked_rem(26)?))?;
    Some(std::iter::repeat_n(letter, usize::try_from(repeat).ok()?).collect())
}

fn ordinal_suffix(number: u32) -> &'static str {
    let tens = number.checked_rem(100).unwrap_or(0);
    if (11..=13).contains(&tens) {
        return "th";
    }
    match number.checked_rem(10).unwrap_or(0) {
        1 => "st",
        2 => "nd",
        3 => "rd",
        _ => "th",
    }
}

#[cfg(test)]
#[path = "numbering.test.rs"]
mod tests;
