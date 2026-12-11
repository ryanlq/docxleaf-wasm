use std::collections::HashMap;

use super::characters::is_character_fact;
use super::properties::Sprms;
use super::properties::is_paragraph_fact;
use super::u16_at;
use super::u32_at;

const PROPERTY_GROUP: u8 = 1;
const PIECE_TABLE: u8 = 2;
const PIECE: usize = 8;
const MODIFIER_AT: usize = 6;
const FC_AT: usize = 2;
const COMPRESSED: u32 = 0x4000_0000;
const FC_MASK: u32 = 0x3FFF_FFFF;
const GROUPED: u16 = 0x0001;
const SINGLES: &[(u8, u16)] = &[
    (0x09, 0x2407),
    (0x0C, 0x260A),
    (0x18, 0x2416),
    (0x19, 0x2417),
    (0x41, 0x0800),
    (0x4B, 0x080A),
    (0x4D, 0x2A0C),
    (0x55, 0x0835),
    (0x56, 0x0836),
    (0x57, 0x0837),
    (0x5A, 0x083A),
    (0x5B, 0x083B),
    (0x5C, 0x083C),
    (0x5E, 0x2A3E),
    (0x68, 0x2A48),
    (0x73, 0x2A53),
    (0x75, 0x0855),
    (0x78, 0x2640),
];

#[derive(Default)]
pub(super) struct Modifiers {
    groups: Vec<Vec<u8>>,
    ranges: Vec<(u32, u32, usize)>,
}

impl Modifiers {
    pub(super) fn read(clx: &[u8]) -> Self {
        let mut groups = Vec::new();
        let mut at = 0;
        while clx.get(at) == Some(&PROPERTY_GROUP) {
            #[cfg(test)]
            super::worked(1);
            let Some(size) = u16_at(clx, at + 1).map(usize::from) else {
                return Self::default();
            };
            let Some(group) = clx.get(at + 3..at + 3 + size) else {
                return Self::default();
            };
            groups.push(compact(group));
            at += 3 + size;
        }
        if clx.get(at) != Some(&PIECE_TABLE) {
            return Self::default();
        }
        let Some(pieces) = u32_at(clx, at + 1)
            .and_then(|length| usize::try_from(length).ok())
            .and_then(|length| clx.get(at + 5..(at + 5).checked_add(length)?))
        else {
            return Self::default();
        };
        let stored = groups.len();
        let count = pieces.len().saturating_sub(4) / (4 + PIECE);
        let mut ranges = Vec::new();
        for index in 0..count {
            #[cfg(test)]
            super::worked(1);
            let entry = (count + 1) * 4 + index * PIECE;
            let (Some(first), Some(last), Some(fc), Some(modifier)) = (
                u32_at(pieces, index * 4),
                u32_at(pieces, (index + 1) * 4),
                u32_at(pieces, entry + FC_AT),
                u16_at(pieces, entry + MODIFIER_AT),
            ) else {
                break;
            };
            let group = if modifier & GROUPED != 0 {
                let group = usize::from(modifier >> 1);
                if group >= stored || groups[group].is_empty() {
                    continue;
                }
                group
            } else {
                let [low, value] = modifier.to_le_bytes();
                let Some((_, sprm)) = SINGLES.iter().find(|(index, _)| *index == low >> 1) else {
                    continue;
                };
                let [first, second] = sprm.to_le_bytes();
                groups.push(vec![first, second, value]);
                groups.len() - 1
            };
            let span = last.saturating_sub(first);
            let (start, end) = if fc & COMPRESSED != 0 {
                let start = (fc & FC_MASK) / 2;
                (start, start.saturating_add(span))
            } else {
                let start = fc & FC_MASK;
                (start, start.saturating_add(span.saturating_mul(2)))
            };
            ranges.push((start, end, group));
        }
        ranges.sort_unstable_by_key(|(start, _, _)| *start);
        Self { groups, ranges }
    }

    pub(super) fn at(&self, position: u32) -> Option<(usize, &[u8])> {
        let index = self
            .ranges
            .partition_point(|(start, _, _)| *start <= position);
        let (_, end, group) = self.ranges.get(index.checked_sub(1)?)?;
        if position >= *end {
            return None;
        }
        Some((*group, self.groups.get(*group)?.as_slice()))
    }
}

fn compact(group: &[u8]) -> Vec<u8> {
    let mut kept: Vec<(u16, &[u8])> = Vec::new();
    let mut last: HashMap<u16, usize> = HashMap::new();
    let mut from = 0;
    for (code, operand) in Sprms::new(group) {
        #[cfg(test)]
        super::worked(1);
        let to = (operand.as_ptr() as usize - group.as_ptr() as usize) + operand.len();
        let sprm = group.get(from..to).unwrap_or_default();
        from = to;
        if is_paragraph_fact(code) || is_character_fact(code) {
            last.insert(code, kept.len());
            kept.push((code, sprm));
        }
    }
    kept.iter()
        .enumerate()
        .filter(|(index, (code, _))| last.get(code) == Some(index))
        .flat_map(|(_, (_, sprm))| sprm.iter().copied())
        .collect()
}
