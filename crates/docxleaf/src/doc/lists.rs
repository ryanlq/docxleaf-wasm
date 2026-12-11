use crate::numbering::LEVELS;
use crate::numbering::Level;
use crate::numbering::MAX_LABEL_CHARS;
use crate::numbering::Numbering;
use crate::xml::is_document_char;

use super::properties::Facts;
use super::u16_at;
use super::u32_at;

const LSTF: usize = 28;
const LVLF: usize = 28;
const LFO: usize = 16;
const LFOLVL: usize = 8;
const SIMPLE_LIST: u8 = 0x01;
const LEGAL: u8 = 0x04;
const NO_RESTART: u8 = 0x08;
const START_AT: u32 = 0x10;
const FORMATTING: u32 = 0x20;
const LEVEL_MASK: u32 = 0x0F;

pub(super) fn numbering(table: &[u8], lists: (u32, u32), instances: (u32, u32)) -> Numbering {
    let mut numbering = Numbering::default();
    if let Some(at) = usize::try_from(lists.0).ok().filter(|_| lists.1 > 0) {
        read_lists(table, at, &mut numbering);
    }
    if let Some(at) = usize::try_from(instances.0)
        .ok()
        .filter(|_| instances.1 > 0)
    {
        read_instances(table, at, &mut numbering);
    }
    numbering
}

fn read_lists(table: &[u8], at: usize, numbering: &mut Numbering) {
    let Some(count) = u16_at(table, at).map(usize::from) else {
        return;
    };
    let mut cursor = at + 2 + count * LSTF;
    for index in 0..count {
        #[cfg(test)]
        super::worked(1);
        let header = at + 2 + index * LSTF;
        let (Some(id), Some(flags)) = (u32_at(table, header), table.get(header + 26)) else {
            return;
        };
        let defined = if flags & SIMPLE_LIST != 0 { 1 } else { LEVELS };
        let mut levels: [Option<Level>; LEVELS] = Default::default();
        for slot in levels.iter_mut().take(defined) {
            let Some((level, next)) = level(table, cursor) else {
                return;
            };
            *slot = Some(level);
            cursor = next;
        }
        numbering.add_list(id.to_string(), levels);
    }
}

fn read_instances(table: &[u8], at: usize, numbering: &mut Numbering) {
    let Some(count) = u32_at(table, at).and_then(|count| usize::try_from(count).ok()) else {
        return;
    };
    let count = count.min(table.len() / LFO);
    let mut cursor = at + 4 + count * LFO;
    for index in 0..count {
        #[cfg(test)]
        super::worked(1);
        let header = at + 4 + index * LFO;
        let (Some(list), Some(overridden)) = (u32_at(table, header), table.get(header + 12)) else {
            return;
        };
        cursor += 4;
        let mut overrides = Vec::new();
        for _ in 0..*overridden {
            #[cfg(test)]
            super::worked(1);
            let (Some(start), Some(flags)) = (u32_at(table, cursor), u32_at(table, cursor + 4))
            else {
                return;
            };
            cursor += LFOLVL;
            let replacement = if flags & FORMATTING != 0 {
                let Some((level, next)) = level(table, cursor) else {
                    return;
                };
                cursor = next;
                Some(level)
            } else {
                None
            };
            let start = (flags & START_AT != 0 && replacement.is_none()).then_some(start);
            let index = usize::try_from(flags & LEVEL_MASK).unwrap_or(LEVELS);
            overrides.push((index, start, replacement));
        }
        numbering.add_instance((index + 1).to_string(), list.to_string(), overrides);
    }
}

fn level(table: &[u8], at: usize) -> Option<(Level, usize)> {
    let fixed = table.get(at..at.checked_add(LVLF)?)?;
    let start = u32_at(fixed, 0)?;
    let flags = fixed[5];
    let papx_at = at + LVLF;
    let papx = table.get(papx_at..papx_at + usize::from(fixed[25]))?;
    let text_at = papx_at + papx.len() + usize::from(fixed[24]);
    let length = usize::from(u16_at(table, text_at)?);
    let next = text_at + 2 + length * 2;
    let units = table.get(text_at + 2..next)?;
    let text = units
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take(MAX_LABEL_CHARS)
        .map(|unit| match unit {
            0..=8 => format!("%{}", unit + 1),
            _ => char::from_u32(u32::from(unit))
                .filter(|character| is_document_char(*character))
                .map_or_else(String::new, String::from),
        })
        .collect();
    let mut facts = Facts::default();
    facts.apply(papx, None);
    let level = Level {
        start: start.min(0x7FFF),
        format: format_name(fixed[4]).to_string(),
        text,
        restart: (flags & NO_RESTART != 0).then_some(u32::from(fixed[26])),
        legal: flags & LEGAL != 0,
        indent: facts.indent.map(i64::from),
    };
    Some((level, next))
}

fn format_name(code: u8) -> &'static str {
    match code {
        0x01 => "upperRoman",
        0x02 => "lowerRoman",
        0x03 => "upperLetter",
        0x04 => "lowerLetter",
        0x05 => "ordinal",
        0x12 => "decimalEnclosedCircle",
        0x16 => "decimalZero",
        0x17 => "bullet",
        0x18 => "ganada",
        0x19 => "chosung",
        0x39 => "numberInDash",
        0xFF => "none",
        _ => "decimal",
    }
}
