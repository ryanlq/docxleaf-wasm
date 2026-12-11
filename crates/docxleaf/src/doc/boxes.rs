use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::HashSet;

use super::pictures::Drawings;
use super::u16_at;
use super::u32_at;

const TEXT_BOX_ENTRY: usize = 22;
const REUSABLE: usize = 8;
const SHAPE: usize = 14;
const SHAPE_ENTRY: usize = 26;

#[derive(Default)]
pub(super) struct TextBoxes {
    ranges: Vec<(u32, u32)>,
    by_shape: HashMap<u32, Vec<usize>>,
    anchors: Vec<(u32, u32)>,
    taken: RefCell<HashSet<usize>>,
}

pub(super) struct Places {
    pub(super) texts: (u32, u32),
    pub(super) story: (u32, u32),
    pub(super) shapes: (u32, u32),
    pub(super) anchored: u32,
}

impl TextBoxes {
    pub(super) fn read(table: &[u8], places: &Places, drawings: &Drawings) -> Self {
        let Places {
            texts,
            story,
            shapes,
            anchored,
        } = *places;
        let mut boxes = Self::default();
        let plc = super::slice(table, texts).unwrap_or_default();
        let count = plc.len().saturating_sub(4) / (4 + TEXT_BOX_ENTRY);
        let data = (count + 1) * 4;
        let cps = super::bounds(plc.get(..data).unwrap_or_default(), story);
        for index in 0..count.saturating_sub(1) {
            #[cfg(test)]
            super::worked(1);
            let entry = data + index * TEXT_BOX_ENTRY;
            let (Some(start), Some(end), Some(reusable), Some(shape)) = (
                cps.get(index).copied(),
                cps.get(index + 1).copied(),
                u16_at(plc, entry + REUSABLE),
                u32_at(plc, entry + SHAPE),
            ) else {
                break;
            };
            if reusable & 1 != 0 || start >= end {
                continue;
            }
            let top = drawings.top(shape);
            boxes
                .by_shape
                .entry(top)
                .or_default()
                .push(boxes.ranges.len());
            boxes.ranges.push((start, end));
        }
        let plc = super::slice(table, shapes).unwrap_or_default();
        let count = plc.len().saturating_sub(4) / (4 + SHAPE_ENTRY);
        let data = (count + 1) * 4;
        for index in 0..count {
            #[cfg(test)]
            super::worked(1);
            let (Some(cp), Some(shape)) = (
                u32_at(plc, index * 4),
                u32_at(plc, data + index * SHAPE_ENTRY),
            ) else {
                break;
            };
            boxes.anchors.push((anchored.saturating_add(cp), shape));
        }
        boxes.anchors.sort_by_key(|(cp, _)| *cp);
        boxes
    }

    pub(super) fn anchors(&self) -> &[(u32, u32)] {
        &self.anchors
    }

    pub(super) fn take(&self, shape: u32) -> Vec<(u32, u32)> {
        let Some(indices) = self.by_shape.get(&shape) else {
            return Vec::new();
        };
        let mut taken = self.taken.borrow_mut();
        if indices.first().is_none_or(|index| taken.contains(index)) {
            return Vec::new();
        }
        taken.extend(indices.iter().copied());
        indices
            .iter()
            .map(|index| {
                #[cfg(test)]
                super::worked(1);
                self.ranges[*index]
            })
            .collect()
    }

    pub(super) fn untaken(&self) -> Vec<(u32, u32)> {
        let taken = self.taken.borrow();
        (0..self.ranges.len())
            .filter(|index| !taken.contains(index))
            .map(|index| self.ranges[index])
            .collect()
    }
}
