use std::collections::HashMap;

use crate::model::Section;
use crate::model::SectionStart;
use crate::model::Slots;

use super::properties::Sprms;
use super::slice;
use super::u16_at;
use super::u32_at;

const SED: usize = 12;
const NO_SEPX: u32 = 0xFFFF_FFFF;
const BREAK_KIND: u16 = 0x3009;
const TITLE_PAGE: u16 = 0x300A;

#[derive(Clone, Copy, Default)]
struct Shape {
    start: SectionStart,
    title_page: bool,
}

#[derive(Default)]
pub(super) struct Sections {
    ends: Vec<(u32, Shape)>,
}

impl Sections {
    pub(super) fn read(word: &[u8], table: &[u8], plc: (u32, u32)) -> Self {
        let Some(plc) = slice(table, plc) else {
            return Self::default();
        };
        let count = plc.len().saturating_sub(4) / (4 + SED);
        let mut ends = Vec::with_capacity(count);
        let mut shapes = HashMap::new();
        for index in 0..count {
            #[cfg(test)]
            super::worked(1);
            let (Some(end), Some(sepx)) = (
                u32_at(plc, (index + 1) * 4),
                u32_at(plc, (count + 1) * 4 + index * SED + 2),
            ) else {
                break;
            };
            let shape = *shapes.entry(sepx).or_insert_with(|| shape_of(word, sepx));
            ends.push((end, shape));
        }
        ends.sort_by_key(|(end, _)| *end);
        Self { ends }
    }

    pub(super) fn ending_at(&self, cp: u32) -> Option<Option<SectionStart>> {
        let index = self.ends.partition_point(|(end, _)| *end < cp);
        self.ends
            .get(index)
            .filter(|(end, _)| *end == cp)
            .map(|_| self.ends.get(index + 1).map(|(_, shape)| shape.start))
    }

    pub(super) fn count(&self) -> usize {
        self.ends.len().max(1)
    }

    pub(super) fn model(&self, running: &[RunningSlots]) -> Vec<Section> {
        (0..self.count())
            .map(|index| {
                let shape = self
                    .ends
                    .get(index)
                    .map(|(_, shape)| *shape)
                    .unwrap_or_default();
                let slots = running.get(index).copied().unwrap_or_default();
                Section {
                    start: shape.start,
                    title_page: shape.title_page,
                    headers: slots.headers,
                    footers: slots.footers,
                    ..Section::default()
                }
            })
            .collect()
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct RunningSlots {
    pub(super) headers: Slots,
    pub(super) footers: Slots,
}

fn shape_of(word: &[u8], sepx: u32) -> Shape {
    let grpprl = usize::try_from(sepx)
        .ok()
        .filter(|_| sepx != NO_SEPX)
        .and_then(|at| {
            let size = usize::from(u16_at(word, at)?);
            word.get(at + 2..(at + 2).checked_add(size)?)
        })
        .unwrap_or_default();
    let mut shape = Shape {
        start: SectionStart::NextPage,
        title_page: false,
    };
    for (code, operand) in Sprms::new(grpprl) {
        #[cfg(test)]
        super::worked(1);
        match code {
            BREAK_KIND => {
                shape.start = match operand.first() {
                    Some(0 | 1) => SectionStart::Continuous,
                    Some(3) => SectionStart::EvenPage,
                    Some(4) => SectionStart::OddPage,
                    _ => SectionStart::NextPage,
                };
            }
            TITLE_PAGE => shape.title_page = operand.first().is_some_and(|value| *value != 0),
            _ => {}
        }
    }
    shape
}
