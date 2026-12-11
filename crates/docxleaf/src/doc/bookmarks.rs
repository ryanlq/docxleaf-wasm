use crate::anchors::is_anchor_name;

use super::u16_at;
use super::u32_at;

const EXTENDED: u16 = 0xFFFF;
const START_ENTRY: usize = 4;

pub(super) fn read(table: &[u8], names: (u32, u32), starts: (u32, u32)) -> Vec<(u32, String)> {
    let names = super::slice(table, names)
        .map(read_names)
        .unwrap_or_default();
    let starts = super::slice(table, starts).unwrap_or_default();
    let count = starts.len().saturating_sub(4) / (4 + START_ENTRY);
    let mut bookmarks: Vec<(u32, String)> = names
        .into_iter()
        .take(count)
        .enumerate()
        .filter(|(_, name)| is_anchor_name(name))
        .filter_map(|(index, name)| Some((u32_at(starts, index * 4)?, name)))
        .collect();
    bookmarks.sort_by_key(|(cp, _)| *cp);
    bookmarks
}

fn read_names(sttb: &[u8]) -> Vec<String> {
    if u16_at(sttb, 0) != Some(EXTENDED) {
        return Vec::new();
    }
    let (Some(count), Some(extra)) = (u16_at(sttb, 2), u16_at(sttb, 4)) else {
        return Vec::new();
    };
    let mut at = 6;
    let mut names = Vec::new();
    for _ in 0..count {
        #[cfg(test)]
        super::worked(1);
        let Some(length) = u16_at(sttb, at) else {
            break;
        };
        let end = at + 2 + usize::from(length) * 2;
        let Some(bytes) = sttb.get(at + 2..end) else {
            break;
        };
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        names.push(String::from_utf16_lossy(&units));
        at = end + usize::from(extra);
    }
    names
}
