use crate::model::Block;
use crate::model::Slots;

use super::sections::RunningSlots;

const SEPARATORS: usize = 6;
const PER_SECTION: usize = 6;
const EVEN_HEADER: usize = 0;
const ODD_HEADER: usize = 1;
const EVEN_FOOTER: usize = 2;
const ODD_FOOTER: usize = 3;
const FIRST_HEADER: usize = 4;
const FIRST_FOOTER: usize = 5;

pub(super) fn read(
    table: &[u8],
    plc: (u32, u32),
    story: (u32, u32),
    sections: usize,
    mut build: impl FnMut((u32, u32)) -> Vec<Block>,
) -> (Vec<Vec<Block>>, Vec<RunningSlots>) {
    let cps = super::bounds(super::slice(table, plc).unwrap_or_default(), story);
    let stories = cps.len().saturating_sub(2);
    let mut running = Vec::new();
    let mut current = [None; PER_SECTION];
    let mut slots = Vec::with_capacity(sections);
    for section in 0..sections {
        for (slot, shown) in current.iter_mut().enumerate() {
            #[cfg(test)]
            super::worked(1);
            let index = SEPARATORS + section * PER_SECTION + slot;
            if index >= stories {
                continue;
            }
            let (start, end) = (cps[index], cps[index + 1]);
            if start >= end {
                continue;
            }
            running.push(build((start, end)));
            *shown = Some(running.len() - 1);
        }
        slots.push(RunningSlots {
            headers: Slots {
                default: current[ODD_HEADER],
                first: current[FIRST_HEADER],
                even: current[EVEN_HEADER],
            },
            footers: Slots {
                default: current[ODD_FOOTER],
                first: current[FIRST_FOOTER],
                even: current[EVEN_FOOTER],
            },
        });
    }
    (running, slots)
}
