use crate::pages;

use super::Fib;
use super::u32_at;

const COMPRESSED: u32 = 0x4000_0000;
const FC_MASK: u32 = 0x3FFF_FFFF;
const PIECE: usize = 8;
const WINDOWS_LATIN: u32 = 1252;

pub(super) struct Text {
    pub(super) characters: Vec<char>,
    pub(super) positions: Vec<u32>,
    pub(super) cps: Vec<u32>,
}

impl Text {
    fn push(&mut self, character: char, position: usize, cp: usize) {
        self.characters.push(character);
        self.positions
            .push(u32::try_from(position).unwrap_or(u32::MAX));
        self.cps.push(u32::try_from(cp).unwrap_or(u32::MAX));
    }
}

pub(super) fn read(word: &[u8], table: &[u8], fib: &Fib) -> Option<Text> {
    let clx = super::slice(table, fib.pair(super::CLX))?;
    let mut at = 0;
    while clx.get(at) == Some(&1) {
        let size = usize::from(super::u16_at(clx, at + 1)?);
        at = at.checked_add(3)?.checked_add(size)?;
    }
    if clx.get(at) != Some(&2) {
        return None;
    }
    let length = usize::try_from(u32_at(clx, at + 1)?).ok()?;
    let pieces = clx.get(at + 5..at.checked_add(5)?.checked_add(length)?)?;
    let count = length.checked_sub(4)? / (4 + PIECE);
    let wanted = usize::try_from(fib.total_length()).ok()?.min(word.len());
    let mut text = Text {
        characters: Vec::with_capacity(wanted),
        positions: Vec::with_capacity(wanted),
        cps: Vec::with_capacity(wanted),
    };
    let mut cp = 0usize;
    for index in 0..count {
        #[cfg(test)]
        super::worked(1);
        if cp >= wanted {
            break;
        }
        let first = u32_at(pieces, index * 4)?;
        let last = u32_at(pieces, (index + 1) * 4)?;
        let span = usize::try_from(last.checked_sub(first)?)
            .ok()?
            .min(wanted - cp);
        let fc = u32_at(pieces, (count + 1) * 4 + index * PIECE + 2)?;
        let offset = usize::try_from(fc & FC_MASK).ok()?;
        if fc & COMPRESSED != 0 {
            let start = offset / 2;
            let bytes = word.get(start..start.checked_add(span)?)?;
            for (step, byte) in bytes.iter().enumerate() {
                text.push(ansi(*byte), start + step, cp + step);
            }
        } else {
            let bytes = word.get(offset..offset.checked_add(span.checked_mul(2)?)?)?;
            let units: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .collect();
            let mut step = 0;
            while let Some(unit) = units.get(step).copied() {
                let low = units.get(step + 1).copied().filter(|low| {
                    (0xD800..0xDC00).contains(&unit) && (0xDC00..0xE000).contains(low)
                });
                let character = match low {
                    Some(low) => char::from_u32(
                        0x10000 + ((u32::from(unit) - 0xD800) << 10) + (u32::from(low) - 0xDC00),
                    ),
                    None => char::from_u32(u32::from(unit)),
                };
                text.push(
                    character.unwrap_or('\u{FFFD}'),
                    offset + step * 2,
                    cp + step,
                );
                step += if low.is_some() { 2 } else { 1 };
            }
        }
        cp += span;
    }
    Some(text)
}

fn ansi(byte: u8) -> char {
    let high = byte
        .checked_sub(0x80)
        .zip(pages::table(WINDOWS_LATIN))
        .and_then(|(index, table)| table.get(usize::from(index)).copied())
        .filter(|unit| *unit != 0)
        .and_then(|unit| char::from_u32(u32::from(unit)));
    high.unwrap_or(char::from(byte))
}
