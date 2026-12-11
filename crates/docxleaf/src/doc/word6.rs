use crate::pages;
use crate::symbols;

use super::Fib;
use super::STORIES;
use super::u16_at;
use super::u32_at;

#[cfg(test)]
#[path = "word6.test.rs"]
mod tests;

const FIRST_VERSION: u16 = 101;
const FIRST_TABLE_VERSION: u16 = 0x00C1;
const FLAGS: usize = 0x0A;
const COMPLEX: u16 = 0x0004;
const WIDE: u16 = 0x1000;
const LANGUAGE: usize = 0x06;
const ENVIRONMENT: usize = 0x12;
const MACINTOSH: u8 = 1;
const MAC_ROMAN: u32 = 10000;
const TEXT_START: usize = 0x18;
const TEXT_END: usize = 0x1C;
const LENGTHS: usize = 0x34;
const PAIRS: usize = 0x58;
const BLOB_PAIRS: usize = 93;
const STYLES: usize = 1;
const FOOTNOTE_REFERENCES: usize = 2;
const FOOTNOTE_TEXTS: usize = 3;
const SECTIONS: usize = 6;
const HEADERS: usize = 11;
const PROPERTIES: usize = 31;
const SEPARATOR_FLAGS: usize = 1;
const SLOTS: usize = 6;
const OLD_HEADER_FLAGS: u8 = 153;
const CHARACTER_BINS: usize = 12;
const PARAGRAPH_BINS: usize = 13;
const FONTS: usize = 15;
const FIELDS: std::ops::RangeInclusive<usize> = 16..=20;
const BOOKMARK_NAMES: usize = 21;
const BOOKMARK_STARTS: usize = 22;
const BOOKMARK_ENDS: usize = 23;
const CLX: usize = 33;
const PAGE: usize = 512;
const LAST: usize = PAGE - 1;
const OLD_BIN: usize = 2;
const OLD_PAPX_ENTRY: usize = 7;
const CHPX_ENTRY: usize = 1;
const PAPX_ENTRY: usize = 13;
const SED: usize = 12;
const SEPX_AT: usize = 2;
const NO_SEPX: u32 = 0xFFFF_FFFF;
const STYLE_BASE: usize = 8;
const PARAGRAPH_STYLE: u16 = 1;
const CHARACTER_STYLE: u16 = 2;
const MAX_STYLE_CHAIN: usize = 16;
const FONT_CHARSET: usize = 3;
const FONT_NAME: usize = 5;
const NEW_FONT_NAME: usize = 39;
const MAX_CHPX: usize = 255;
const MAX_PAPX: usize = 480;
const OLD_CELL: usize = 10;
const CELL: usize = 20;
const PIECE: usize = 8;
const FC_MASK: u32 = 0x3FFF_FFFF;
const SYMBOL_CHARSET: u8 = 2;
const PRIVATE_USE_BASE: u32 = 0xF000;
const WINDOWS_LATIN: u32 = 1252;
const OLD_FONT: u8 = 93;
const OLD_CHARACTER_STYLE: u8 = 80;
const OLD_SYMBOL: u8 = 74;
const OLD_TABLE_DEFINITION: u8 = 190;
const OLD_CHANGE_TABS: u8 = 23;
const LONG_OPERAND: u8 = 255;
const SYMBOL: u16 = 0x6A09;
const TABLE_DEFINITION: u16 = 0xD608;
const HUGE_PAPX: u16 = 0x6646;
const EXTENDED: u16 = 0xFFFF;
const FIRST_MERGED: u16 = 0x0001;
const MERGED: u16 = 0x0002;
const MERGE_FIRST: u16 = 2;
const MERGE_CONTINUE: u16 = 1;

const SIZES: [u8; 256] = sizes();
const VARIABLE: u8 = 0xFE;
const LONG: u8 = 0xFD;
const TABS: u8 = 0xFC;
const UNKNOWN: u8 = 0xFF;

const FIXED: &[(u8, u8)] = &[
    (2, 2),
    (4, 1),
    (5, 1),
    (6, 1),
    (7, 1),
    (8, 1),
    (9, 1),
    (10, 1),
    (11, 1),
    (13, 1),
    (14, 1),
    (16, 2),
    (17, 2),
    (18, 2),
    (19, 2),
    (20, 4),
    (21, 2),
    (22, 2),
    (24, 1),
    (25, 1),
    (26, 2),
    (27, 2),
    (28, 2),
    (29, 1),
    (30, 2),
    (31, 2),
    (32, 2),
    (33, 2),
    (34, 2),
    (35, 2),
    (36, 2),
    (37, 1),
    (38, 2),
    (39, 2),
    (40, 2),
    (41, 2),
    (42, 2),
    (43, 2),
    (44, 1),
    (45, 2),
    (46, 2),
    (47, 2),
    (48, 2),
    (49, 2),
    (50, 1),
    (51, 1),
    (65, 1),
    (66, 1),
    (67, 1),
    (69, 2),
    (70, 4),
    (71, 1),
    (72, 2),
    (73, 3),
    (75, 1),
    (80, 2),
    (83, 0),
    (85, 1),
    (86, 1),
    (87, 1),
    (88, 1),
    (89, 1),
    (90, 1),
    (91, 1),
    (92, 1),
    (93, 2),
    (94, 1),
    (95, 3),
    (96, 2),
    (97, 2),
    (98, 1),
    (99, 2),
    (100, 1),
    (101, 1),
    (102, 1),
    (104, 1),
    (107, 2),
    (109, 2),
    (110, 2),
    (117, 1),
    (118, 1),
    (119, 1),
    (121, 2),
    (122, 2),
    (123, 2),
    (124, 2),
    (131, 1),
    (132, 1),
    (136, 3),
    (137, 3),
    (138, 1),
    (139, 1),
    (140, 2),
    (141, 2),
    (142, 1),
    (143, 1),
    (144, 2),
    (145, 2),
    (146, 1),
    (147, 1),
    (148, 2),
    (149, 2),
    (150, 1),
    (151, 1),
    (152, 1),
    (153, 1),
    (154, 2),
    (155, 2),
    (156, 2),
    (157, 2),
    (158, 1),
    (159, 1),
    (160, 2),
    (161, 2),
    (162, 1),
    (163, 1),
    (164, 2),
    (165, 2),
    (166, 2),
    (167, 2),
    (168, 2),
    (169, 2),
    (170, 2),
    (171, 2),
    (182, 2),
    (183, 2),
    (184, 2),
    (185, 1),
    (186, 1),
    (187, 12),
    (189, 2),
    (192, 4),
    (193, 5),
    (194, 4),
    (195, 2),
    (196, 4),
    (197, 2),
    (198, 2),
    (199, 5),
    (200, 4),
];
const VARIABLES: &[u8] = &[3, 12, 15, 52, 68, 74, 81, 82, 103, 105, 106, 108, 120, 133];
const LONGS: &[u8] = &[188, 190, 191];

const fn sizes() -> [u8; 256] {
    let mut sizes = [UNKNOWN; 256];
    let mut index = 0;
    while index < FIXED.len() {
        sizes[FIXED[index].0 as usize] = FIXED[index].1;
        index += 1;
    }
    let mut index = 0;
    while index < VARIABLES.len() {
        sizes[VARIABLES[index] as usize] = VARIABLE;
        index += 1;
    }
    let mut index = 0;
    while index < LONGS.len() {
        sizes[LONGS[index] as usize] = LONG;
        index += 1;
    }
    sizes[OLD_CHANGE_TABS as usize] = TABS;
    sizes
}

pub(super) struct Upgraded {
    pub(super) word: Vec<u8>,
    pub(super) table: Vec<u8>,
    pub(super) data: Vec<u8>,
    pub(super) fib: Fib,
}

pub(super) fn is_word6(word: &[u8]) -> bool {
    u16_at(word, 2).is_some_and(|version| (FIRST_VERSION..FIRST_TABLE_VERSION).contains(&version))
}

pub(super) fn upgrade(word: &[u8]) -> Option<Upgraded> {
    let pair = |index: usize| -> (u32, u32) {
        let at = PAIRS + index * 8;
        (
            u32_at(word, at).unwrap_or(0),
            u32_at(word, at + 4).unwrap_or(0),
        )
    };
    let part = |index: usize| super::slice(word, pair(index)).unwrap_or_default();
    let mut lengths = [0u32; STORIES];
    for (index, length) in lengths.iter_mut().enumerate() {
        *length = u32_at(word, LENGTHS + index * 4)?;
    }
    let flags = u16_at(word, FLAGS)?;
    let width = if flags & WIDE != 0 { 2 } else { 1 };
    let (groups, pieces) = if flags & COMPLEX != 0 {
        old_pieces(part(CLX))?
    } else {
        let start = u32_at(word, TEXT_START)?;
        let end = u32_at(word, TEXT_END)?.max(start);
        let piece = Piece {
            first: 0,
            last: end - start,
            fc: start,
            modifier: 0,
        };
        (Vec::new(), vec![piece])
    };
    let size = u32::try_from(word.len()).ok()?;
    let high = pieces
        .iter()
        .map(|piece| {
            piece
                .fc
                .saturating_add((piece.last - piece.first).saturating_mul(width))
        })
        .max()
        .unwrap_or(0)
        .min(size);
    let low = pieces
        .iter()
        .map(|piece| piece.fc)
        .min()
        .unwrap_or(0)
        .min(high);
    let page = if word.get(ENVIRONMENT) == Some(&MACINTOSH) {
        MAC_ROMAN
    } else {
        page_of(u16_at(word, LANGUAGE).unwrap_or(0))
    };
    let fonts = old_fonts(part(FONTS), page);
    let sheet = old_sheet(part(STYLES));
    let characters = old_runs(word, pair(CHARACTER_BINS), false);
    let paragraphs = old_runs(word, pair(PARAGRAPH_BINS), true);
    let mut out = word.to_vec();
    out.resize(out.len().next_multiple_of(2), 0);
    let base = u32::try_from(out.len()).ok()?;
    let decoding = Decoding {
        characters: &characters,
        paragraphs: &paragraphs,
        fonts: &fonts,
        style_fonts: style_fonts(&sheet),
        page,
    };
    let text = word.get(usize::try_from(low).ok()?..usize::try_from(high).ok()?)?;
    if width == 1 {
        decoding.decode(text, low, &mut out);
    } else {
        out.extend_from_slice(text);
    }
    let map = |fc: u32| {
        base.saturating_add(fc.clamp(low, high).saturating_sub(low).saturating_mul(2) / width)
    };
    let mut table = Vec::new();
    let mut data = Vec::new();
    let mut blob = vec![(0u32, 0u32); BLOB_PAIRS];
    let mut put = |table: &mut Vec<u8>, index: usize, bytes: &[u8]| {
        let start = u32::try_from(table.len()).unwrap_or(u32::MAX);
        table.extend_from_slice(bytes);
        blob[index] = (start, u32::try_from(bytes.len()).unwrap_or(0));
    };
    put(&mut table, CLX, &clx(&groups, &pieces, map));
    put(&mut table, STYLES, &style_sheet(&sheet, page));
    put(&mut table, FONTS, &font_table(&fonts));
    let runs: Vec<(u32, u32, Vec<u8>)> = characters
        .iter()
        .map(|run| (map(run.start), map(run.end), translate(run.sprms, MAX_CHPX)))
        .collect();
    put(&mut table, CHARACTER_BINS, &pack(&mut out, &runs, false));
    let runs: Vec<(u32, u32, Vec<u8>)> = paragraphs
        .iter()
        .map(|run| {
            let mut papx = run.style.to_le_bytes().to_vec();
            let sprms = translate(run.sprms, usize::MAX);
            if sprms.len() > MAX_PAPX {
                papx.extend_from_slice(&HUGE_PAPX.to_le_bytes());
                papx.extend_from_slice(&u32::try_from(data.len()).unwrap_or(0).to_le_bytes());
                data.extend_from_slice(&u16::try_from(sprms.len()).unwrap_or(0).to_le_bytes());
                data.extend_from_slice(&sprms);
            } else {
                papx.extend_from_slice(&sprms);
            }
            (map(run.start), map(run.end), papx)
        })
        .collect();
    put(&mut table, PARAGRAPH_BINS, &pack(&mut out, &runs, true));
    put(
        &mut table,
        SECTIONS,
        &sections(part(SECTIONS), word, &mut out),
    );
    put(
        &mut table,
        HEADERS,
        &headers(part(HEADERS), part(PROPERTIES), part(SECTIONS), word),
    );
    put(&mut table, PROPERTIES, part(PROPERTIES));
    for index in FIELDS.chain([
        FOOTNOTE_REFERENCES,
        FOOTNOTE_TEXTS,
        BOOKMARK_STARTS,
        BOOKMARK_ENDS,
    ]) {
        put(&mut table, index, part(index));
    }
    put(
        &mut table,
        BOOKMARK_NAMES,
        &bookmark_names(part(BOOKMARK_NAMES), page),
    );
    Some(Upgraded {
        word: out,
        table,
        data,
        fib: Fib {
            table: "",
            lengths,
            blob,
        },
    })
}

struct OldRun<'w> {
    start: u32,
    end: u32,
    style: u16,
    sprms: &'w [u8],
}

fn old_runs(word: &[u8], plc: (u32, u32), paragraphs: bool) -> Vec<OldRun<'_>> {
    let mut runs = Vec::new();
    let Some(bins) = super::slice(word, plc) else {
        return runs;
    };
    let count = bins.len().saturating_sub(4) / (4 + OLD_BIN);
    let mut seen = std::collections::HashSet::new();
    for index in 0..count {
        #[cfg(test)]
        super::worked(1);
        let Some(number) = u16_at(bins, (count + 1) * 4 + index * OLD_BIN) else {
            break;
        };
        if !seen.insert(number) {
            continue;
        }
        let at = usize::from(number) * PAGE;
        let Some(page) = word.get(at..at + PAGE) else {
            continue;
        };
        let crun = usize::from(page[LAST]);
        let entry = if paragraphs {
            OLD_PAPX_ENTRY
        } else {
            CHPX_ENTRY
        };
        for run in 0..crun {
            #[cfg(test)]
            super::worked(1);
            let (Some(start), Some(end)) = (u32_at(page, run * 4), u32_at(page, (run + 1) * 4))
            else {
                break;
            };
            let offset = page
                .get((crun + 1) * 4 + run * entry)
                .map_or(0, |offset| usize::from(*offset) * 2);
            let (style, sprms) = match (offset, paragraphs) {
                (0, _) => (0, &[][..]),
                (_, true) => {
                    let words = usize::from(page[offset]);
                    let body = page
                        .get(offset + 1..offset + 1 + words * 2)
                        .unwrap_or_default();
                    (
                        u16_at(body, 0).unwrap_or(0),
                        body.get(2..).unwrap_or_default(),
                    )
                }
                (_, false) => {
                    let size = usize::from(page[offset]);
                    (
                        0,
                        page.get(offset + 1..offset + 1 + size).unwrap_or_default(),
                    )
                }
            };
            if start < end && (offset != 0 || !paragraphs) {
                runs.push(OldRun {
                    start,
                    end,
                    style,
                    sprms,
                });
            }
        }
    }
    runs.sort_by_key(|run| run.start);
    runs
}

struct Piece {
    first: u32,
    last: u32,
    fc: u32,
    modifier: u16,
}

fn old_pieces(clx: &[u8]) -> Option<(Vec<&[u8]>, Vec<Piece>)> {
    let mut at = 0;
    let mut groups = Vec::new();
    while clx.get(at) == Some(&1) {
        #[cfg(test)]
        super::worked(1);
        let size = usize::from(u16_at(clx, at + 1)?);
        groups.push(clx.get(at + 3..at.checked_add(3)?.checked_add(size)?)?);
        at = at.checked_add(3)?.checked_add(size)?;
    }
    if clx.get(at) != Some(&2) {
        return None;
    }
    let length = usize::try_from(u32_at(clx, at + 1)?).ok()?;
    let plc = clx.get(at + 5..at.checked_add(5)?.checked_add(length)?)?;
    let count = length.checked_sub(4)? / (4 + PIECE);
    let mut pieces = Vec::with_capacity(count);
    let mut reached = 0;
    for index in 0..count {
        #[cfg(test)]
        super::worked(1);
        let first = u32_at(plc, index * 4)?.max(reached);
        let last = u32_at(plc, (index + 1) * 4)?.max(first);
        reached = last;
        let entry = (count + 1) * 4 + index * PIECE;
        pieces.push(Piece {
            first,
            last,
            fc: u32_at(plc, entry + 2)? & FC_MASK,
            modifier: u16_at(plc, entry + 6)?,
        });
    }
    Some((groups, pieces))
}

fn clx(groups: &[&[u8]], pieces: &[Piece], map: impl Fn(u32) -> u32) -> Vec<u8> {
    let cap = usize::from(i16::MAX.unsigned_abs());
    let mut prcs: Vec<Vec<u8>> = Vec::new();
    let mut add = |sprms: Vec<u8>| -> Option<u16> {
        let index = u16::try_from(prcs.len()).ok()?;
        (!sprms.is_empty()).then(|| prcs.push(sprms))?;
        Some(index)
    };
    let placed: Vec<Option<u16>> = groups
        .iter()
        .map(|group| add(translate(group, cap)))
        .collect();
    let modifiers: Vec<u16> = pieces
        .iter()
        .map(|piece| {
            #[cfg(test)]
            super::worked(1);
            let [low, value] = piece.modifier.to_le_bytes();
            let group = if low & 1 != 0 {
                placed
                    .get(usize::from(piece.modifier >> 1))
                    .copied()
                    .flatten()
            } else {
                add(translate(&[low >> 1, value], cap))
            };
            group.map_or(0, |group| (group << 1) | 1)
        })
        .collect();
    let mut clx = Vec::new();
    for prc in prcs {
        clx.push(1);
        clx.extend_from_slice(&u16::try_from(prc.len()).unwrap_or(0).to_le_bytes());
        clx.extend(prc);
    }
    let mut plc = Vec::with_capacity((pieces.len() + 1) * 4 + pieces.len() * PIECE);
    for piece in pieces {
        plc.extend_from_slice(&piece.first.to_le_bytes());
    }
    let end = pieces.last().map_or(0, |piece| piece.last);
    plc.extend_from_slice(&end.to_le_bytes());
    for (piece, modifier) in pieces.iter().zip(modifiers) {
        plc.extend_from_slice(&[0, 0]);
        plc.extend_from_slice(&map(piece.fc).to_le_bytes());
        plc.extend_from_slice(&modifier.to_le_bytes());
    }
    clx.push(2);
    clx.extend_from_slice(&u32::try_from(plc.len()).unwrap_or(0).to_le_bytes());
    clx.extend(plc);
    clx
}

struct OldStyle<'s> {
    fixed: &'s [u8],
    kind: u16,
    base: u16,
    name: &'s [u8],
    upxs: Vec<&'s [u8]>,
}

fn old_sheet(sheet: &[u8]) -> Vec<Option<OldStyle<'_>>> {
    let mut styles = Vec::new();
    let (Some(header), Some(count), Some(base_size)) =
        (u16_at(sheet, 0), u16_at(sheet, 2), u16_at(sheet, 4))
    else {
        return styles;
    };
    let base_size = usize::from(base_size);
    let mut at = 2 + usize::from(header);
    for _ in 0..count {
        #[cfg(test)]
        super::worked(1);
        let Some(size) = u16_at(sheet, at).map(usize::from) else {
            break;
        };
        let body = sheet.get(at + 2..(at + 2).saturating_add(size));
        at = at.saturating_add(2 + size);
        styles.push(
            body.filter(|body| !body.is_empty())
                .and_then(|body| old_style(body, base_size)),
        );
    }
    styles
}

fn old_style(body: &[u8], base_size: usize) -> Option<OldStyle<'_>> {
    let second = u16_at(body, 2)?;
    let count = usize::from(u16_at(body, 4)? & 0x000F);
    let length = usize::from(*body.get(base_size)?);
    let name = body.get(base_size + 1..base_size + 1 + length)?;
    let mut at = base_size + 1 + length + 1;
    let mut upxs = Vec::with_capacity(count);
    for _ in 0..count {
        at += at % 2;
        let Some(size) = u16_at(body, at).map(usize::from) else {
            break;
        };
        let Some(upx) = body.get(at + 2..(at + 2).saturating_add(size)) else {
            break;
        };
        upxs.push(upx);
        at += 2 + size;
    }
    Some(OldStyle {
        fixed: body.get(..base_size.min(STYLE_BASE))?,
        kind: second & 0x000F,
        base: second >> 4,
        name,
        upxs,
    })
}

impl OldStyle<'_> {
    fn character(&self) -> Option<&[u8]> {
        match self.kind {
            PARAGRAPH_STYLE => self.upxs.get(1).copied(),
            CHARACTER_STYLE => self.upxs.first().copied(),
            _ => None,
        }
    }
}

fn style_fonts(sheet: &[Option<OldStyle<'_>>]) -> Vec<Option<u16>> {
    (0..sheet.len())
        .map(|index| {
            let mut current = index;
            for _ in 0..MAX_STYLE_CHAIN {
                #[cfg(test)]
                super::worked(1);
                let Some(Some(style)) = sheet.get(current) else {
                    return None;
                };
                if let Some(font) = style.character().and_then(font_of) {
                    return Some(font);
                }
                current = usize::from(style.base);
            }
            None
        })
        .collect()
}

fn style_sheet(sheet: &[Option<OldStyle<'_>>], page: u32) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&u16::try_from(sheet.len()).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(&u16::try_from(STYLE_BASE).unwrap_or(0).to_le_bytes());
    for style in sheet {
        #[cfg(test)]
        super::worked(1);
        let Some(style) = style else {
            out.extend_from_slice(&[0, 0]);
            continue;
        };
        let mut body = style.fixed.to_vec();
        body.resize(STYLE_BASE, 0);
        body.extend_from_slice(&u16::try_from(style.name.len()).unwrap_or(0).to_le_bytes());
        for byte in style.name {
            body.extend_from_slice(&decode_byte(*byte, page).to_le_bytes());
        }
        body.extend_from_slice(&[0, 0]);
        for (index, upx) in style.upxs.iter().enumerate() {
            if body.len() % 2 == 1 {
                body.push(0);
            }
            let bytes = if style.kind == PARAGRAPH_STYLE && index == 0 {
                let mut bytes = upx.get(..2).unwrap_or(&[0, 0]).to_vec();
                bytes.extend(translate(upx.get(2..).unwrap_or_default(), usize::MAX));
                bytes
            } else {
                translate(upx, usize::MAX)
            };
            body.extend_from_slice(&u16::try_from(bytes.len()).unwrap_or(0).to_le_bytes());
            body.extend(bytes);
        }
        out.extend_from_slice(&u16::try_from(body.len()).unwrap_or(0).to_le_bytes());
        out.extend(body);
    }
    out
}

struct Font {
    name: String,
    charset: u8,
}

fn old_fonts(sttb: &[u8], page: u32) -> Vec<Font> {
    let mut fonts = Vec::new();
    let mut entries = sttb.get(2..).unwrap_or_default();
    while let Some((size, rest)) = entries.split_first() {
        #[cfg(test)]
        super::worked(1);
        let Some(entry) = rest.get(..usize::from(*size)) else {
            break;
        };
        let raw = entry
            .get(FONT_NAME..)
            .unwrap_or_default()
            .split(|byte| *byte == 0)
            .next()
            .unwrap_or_default();
        fonts.push(Font {
            name: raw
                .iter()
                .map(|byte| char::from_u32(u32::from(decode_byte(*byte, page))).unwrap_or(' '))
                .filter(|character| !character.is_control())
                .collect(),
            charset: entry.get(FONT_CHARSET).copied().unwrap_or(0),
        });
        entries = &rest[usize::from(*size)..];
    }
    fonts
}

fn font_table(fonts: &[Font]) -> Vec<u8> {
    let mut out = vec![0; 4];
    for font in fonts {
        let mut entry = vec![0; NEW_FONT_NAME];
        if let Some(charset) = entry.get_mut(FONT_CHARSET + 1) {
            *charset = font.charset;
        }
        for unit in font.name.encode_utf16() {
            entry.extend_from_slice(&unit.to_le_bytes());
        }
        entry.extend_from_slice(&[0, 0]);
        let Ok(size) = u8::try_from(entry.len()) else {
            out.push(u8::try_from(NEW_FONT_NAME + 2).unwrap_or(0));
            out.extend(std::iter::repeat_n(0, NEW_FONT_NAME + 2));
            continue;
        };
        out.push(size);
        out.extend(entry);
    }
    out
}

fn bookmark_names(sttb: &[u8], page: u32) -> Vec<u8> {
    let mut names = Vec::new();
    let end = usize::from(u16_at(sttb, 0).unwrap_or(0)).min(sttb.len());
    let mut at = 2;
    while at < end {
        #[cfg(test)]
        super::worked(1);
        let length = usize::from(sttb[at]);
        let Some(name) = sttb.get(at + 1..at + 1 + length) else {
            break;
        };
        names.push(name);
        at += 1 + length;
    }
    let mut out = EXTENDED.to_le_bytes().to_vec();
    out.extend_from_slice(&u16::try_from(names.len()).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    for name in names {
        out.extend_from_slice(&u16::try_from(name.len()).unwrap_or(0).to_le_bytes());
        for byte in name {
            out.extend_from_slice(&decode_byte(*byte, page).to_le_bytes());
        }
    }
    out
}

fn headers(plc: &[u8], properties: &[u8], sections: &[u8], word: &[u8]) -> Vec<u8> {
    let bounds: Vec<u32> = plc
        .as_chunks::<4>()
        .0
        .iter()
        .map(|cp| u32::from_le_bytes(*cp))
        .collect();
    let Some(first) = bounds.first() else {
        return Vec::new();
    };
    let count = sections.len().saturating_sub(4) / (4 + SED);
    let flags = std::iter::once(properties.get(SEPARATOR_FLAGS).copied().unwrap_or(0)).chain(
        (0..count).map(|index| {
            u32_at(sections, (count + 1) * 4 + index * SED + SEPX_AT)
                .and_then(|sepx| {
                    old_sprms(old_sepx(word, sepx))
                        .filter(|(code, _)| *code == OLD_HEADER_FLAGS)
                        .filter_map(|(_, operand)| operand.first().copied())
                        .last()
                })
                .unwrap_or(0)
        }),
    );
    let mut out = first.to_le_bytes().to_vec();
    let mut at = 0;
    for flags in flags {
        for slot in 0..SLOTS {
            #[cfg(test)]
            super::worked(1);
            if flags & (1 << slot) != 0 && at + 1 < bounds.len() {
                at += 1;
            }
            out.extend_from_slice(&bounds[at].to_le_bytes());
        }
    }
    out.extend_from_slice(&bounds[at].to_le_bytes());
    out
}

fn old_sepx(word: &[u8], sepx: u32) -> &[u8] {
    usize::try_from(sepx)
        .ok()
        .filter(|_| sepx != NO_SEPX)
        .and_then(|start| {
            let size = usize::from(u16_at(word, start)?);
            word.get(start + 2..(start + 2).checked_add(size)?)
        })
        .unwrap_or_default()
}

fn sections(plc: &[u8], word: &[u8], out: &mut Vec<u8>) -> Vec<u8> {
    let mut plc = plc.to_vec();
    let count = plc.len().saturating_sub(4) / (4 + SED);
    let mut written = std::collections::HashMap::new();
    for index in 0..count {
        #[cfg(test)]
        super::worked(1);
        let at = (count + 1) * 4 + index * SED + SEPX_AT;
        let Some(sepx) = u32_at(&plc, at) else {
            break;
        };
        if sepx == NO_SEPX {
            continue;
        }
        let moved = *written.entry(sepx).or_insert_with(|| {
            let sprms = translate(old_sepx(word, sepx), usize::from(u16::MAX));
            out.resize(out.len().next_multiple_of(2), 0);
            let moved = u32::try_from(out.len()).unwrap_or(NO_SEPX);
            out.extend_from_slice(&u16::try_from(sprms.len()).unwrap_or(0).to_le_bytes());
            out.extend(sprms);
            moved
        });
        plc[at..at + 4].copy_from_slice(&moved.to_le_bytes());
    }
    plc
}

fn pack(out: &mut Vec<u8>, runs: &[(u32, u32, Vec<u8>)], paragraphs: bool) -> Vec<u8> {
    let entry = if paragraphs { PAPX_ENTRY } else { CHPX_ENTRY };
    let mut firsts = Vec::new();
    let mut numbers = Vec::new();
    let mut last = 0;
    let mut reached = 0u32;
    let mut runs = runs
        .iter()
        .filter_map(|(start, end, bytes)| {
            let start = (*start).max(reached);
            reached = reached.max(*end);
            (start < *end).then(|| (start, *end, item(bytes, paragraphs)))
        })
        .peekable();
    while runs.peek().is_some() {
        let mut page = vec![0u8; PAGE];
        let mut bounds: Vec<u32> = Vec::new();
        let mut offsets: Vec<u8> = Vec::new();
        let mut top = LAST;
        while let Some((start, end, item)) = runs.peek() {
            #[cfg(test)]
            super::worked(1);
            let filler = bounds.last().is_some_and(|last| last < start);
            let count = offsets.len() + 1 + usize::from(filler);
            let header = (count + 1) * 4 + count * entry;
            let at = if item.is_empty() {
                Some(0)
            } else {
                top.checked_sub(item.len()).map(|at| at & !1)
            };
            let Some(at) = at.filter(|at| header <= LAST && (*at == 0 || *at >= header)) else {
                if offsets.is_empty() {
                    runs.next();
                    continue;
                }
                break;
            };
            if bounds.is_empty() {
                bounds.push(*start);
            }
            if filler {
                offsets.push(0);
                bounds.push(*start);
            }
            if at != 0 {
                page[at..at + item.len()].copy_from_slice(item);
                top = at;
            }
            offsets.push(u8::try_from(at / 2).unwrap_or(0));
            bounds.push(*end);
            runs.next();
        }
        if offsets.is_empty() {
            break;
        }
        let crun = offsets.len();
        for (index, bound) in bounds.iter().enumerate() {
            page[index * 4..index * 4 + 4].copy_from_slice(&bound.to_le_bytes());
        }
        for (index, offset) in offsets.iter().enumerate() {
            page[(crun + 1) * 4 + index * entry] = *offset;
        }
        page[LAST] = u8::try_from(crun).unwrap_or(0);
        out.resize(out.len().next_multiple_of(PAGE), 0);
        firsts.push(bounds[0]);
        last = bounds[crun];
        numbers.push(u32::try_from(out.len() / PAGE).unwrap_or(0));
        out.extend(page);
    }
    let mut plc = Vec::with_capacity(firsts.len() * 8 + 4);
    for first in &firsts {
        plc.extend_from_slice(&first.to_le_bytes());
    }
    plc.extend_from_slice(&last.to_le_bytes());
    for number in numbers {
        plc.extend_from_slice(&number.to_le_bytes());
    }
    plc
}

fn item(bytes: &[u8], paragraphs: bool) -> Vec<u8> {
    match (paragraphs, bytes.len()) {
        (false, 0) => Vec::new(),
        (false, length) => {
            let mut item = vec![u8::try_from(length).unwrap_or(0)];
            item.extend_from_slice(bytes);
            item
        }
        (true, length) if length % 2 == 1 => {
            let mut item = vec![u8::try_from(length.div_ceil(2)).unwrap_or(0)];
            item.extend_from_slice(bytes);
            item
        }
        (true, length) => {
            let mut item = vec![0, u8::try_from(length / 2).unwrap_or(0)];
            item.extend_from_slice(bytes);
            item
        }
    }
}

fn old_sprms(grpprl: &[u8]) -> impl Iterator<Item = (u8, &[u8])> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let code = *grpprl.get(at)?;
        if code == 0 {
            return None;
        }
        let (start, length) = match SIZES[usize::from(code)] {
            UNKNOWN => return None,
            VARIABLE => (at + 2, usize::from(*grpprl.get(at + 1)?)),
            LONG => (at + 3, usize::from(u16_at(grpprl, at + 1)?).checked_sub(1)?),
            TABS if grpprl.get(at + 1) == Some(&LONG_OPERAND) => {
                let deleted = usize::from(*grpprl.get(at + 2)?);
                let added = usize::from(*grpprl.get(at + 3 + deleted * 4)?);
                (at + 2, 1 + deleted * 4 + 1 + added * 3)
            }
            TABS => (at + 2, usize::from(*grpprl.get(at + 1)?)),
            size => (at + 1, usize::from(size)),
        };
        let operand = grpprl.get(start..start.checked_add(length)?)?;
        at = start + length;
        Some((code, operand))
    })
}

fn font_of(grpprl: &[u8]) -> Option<u16> {
    old_sprms(grpprl)
        .filter(|(code, _)| *code == OLD_FONT)
        .filter_map(|(_, operand)| u16_at(operand, 0))
        .last()
}

fn character_style_of(grpprl: &[u8]) -> Option<u16> {
    old_sprms(grpprl)
        .filter(|(code, _)| *code == OLD_CHARACTER_STYLE)
        .filter_map(|(_, operand)| u16_at(operand, 0))
        .last()
}

fn translate(grpprl: &[u8], cap: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for (code, operand) in old_sprms(grpprl) {
        #[cfg(test)]
        super::worked(1);
        let mut sprm = Vec::new();
        match code {
            OLD_SYMBOL => {
                let (Some(font), Some(code)) = (u16_at(operand, 0), operand.get(2)) else {
                    continue;
                };
                sprm.extend_from_slice(&SYMBOL.to_le_bytes());
                sprm.extend_from_slice(&font.to_le_bytes());
                sprm.extend_from_slice(&u16::from(*code).to_le_bytes());
            }
            OLD_TABLE_DEFINITION => {
                let Some(definition) = table_definition(operand) else {
                    continue;
                };
                sprm.extend_from_slice(&TABLE_DEFINITION.to_le_bytes());
                sprm.extend_from_slice(
                    &u16::try_from(definition.len() + 1)
                        .unwrap_or(u16::MAX)
                        .to_le_bytes(),
                );
                sprm.extend(definition);
            }
            _ => {
                let Some(new) = new_code(code) else {
                    continue;
                };
                sprm.extend_from_slice(&new.to_le_bytes());
                sprm.extend_from_slice(operand);
            }
        }
        if out.len() + sprm.len() > cap {
            break;
        }
        out.extend(sprm);
    }
    out
}

fn new_code(code: u8) -> Option<u16> {
    Some(match code {
        2 => 0x4600,
        9 => 0x2407,
        17 => 0x840F,
        24 => 0x2416,
        25 => 0x2417,
        65 => 0x0800,
        75 => 0x080A,
        80 => 0x4A30,
        85 => 0x0835,
        86 => 0x0836,
        87 => 0x0837,
        90 => 0x083A,
        91 => 0x083B,
        92 => 0x083C,
        94 => 0x2A3E,
        104 => 0x2A48,
        117 => 0x0855,
        142 => 0x3009,
        143 => 0x300A,
        _ => return None,
    })
}

fn table_definition(operand: &[u8]) -> Option<Vec<u8>> {
    let columns = usize::from(*operand.first()?);
    let edges = 1 + (columns + 1) * 2;
    let mut out = operand.get(..edges)?.to_vec();
    for column in 0..columns {
        let at = edges + column * OLD_CELL;
        let flags = u16_at(operand, at).unwrap_or(0);
        let merge = if flags & FIRST_MERGED != 0 {
            MERGE_FIRST
        } else if flags & MERGED != 0 {
            MERGE_CONTINUE
        } else {
            0
        };
        let mut cell = [0u8; CELL];
        cell[..2].copy_from_slice(&merge.to_le_bytes());
        out.extend_from_slice(&cell);
    }
    Some(out)
}

struct Decoding<'r, 'w> {
    characters: &'r [OldRun<'w>],
    paragraphs: &'r [OldRun<'w>],
    fonts: &'r [Font],
    style_fonts: Vec<Option<u16>>,
    page: u32,
}

impl Decoding<'_, '_> {
    fn decode(&self, bytes: &[u8], low: u32, out: &mut Vec<u8>) {
        out.reserve(bytes.len() * 2);
        let end = low.saturating_add(u32::try_from(bytes.len()).unwrap_or(u32::MAX));
        let mut fc = low;
        while fc < end {
            #[cfg(test)]
            super::worked(1);
            let (font, until) = self.font_at(fc, end);
            let until = until.clamp(fc + 1, end);
            let charset = font.map_or(0, |font| font.charset);
            let page = match charset {
                238 => 1250,
                204 => 1251,
                161 => 1253,
                162 => 1254,
                177 => 1255,
                178 => 1256,
                186 => 1257,
                163 => 1258,
                222 => 874,
                77 => MAC_ROMAN,
                _ => self.page,
            };
            let start = usize::try_from(fc - low).unwrap_or(0);
            let stop = usize::try_from(until - low).unwrap_or(0);
            for byte in &bytes[start..stop] {
                let unit = match font {
                    Some(font) if font.charset == SYMBOL_CHARSET && *byte >= 0x20 => {
                        symbols::to_unicode(&font.name, u32::from(*byte))
                            .and_then(|character| u16::try_from(u32::from(character)).ok())
                            .unwrap_or_else(|| {
                                u16::try_from(PRIVATE_USE_BASE + u32::from(*byte)).unwrap_or(0)
                            })
                    }
                    _ => decode_byte(*byte, page),
                };
                out.extend_from_slice(&unit.to_le_bytes());
            }
            fc = until;
        }
    }

    fn font_at(&self, fc: u32, end: u32) -> (Option<&Font>, u32) {
        let (character, character_end) = run_at(self.characters, fc, end);
        let (paragraph, paragraph_end) = run_at(self.paragraphs, fc, end);
        let style_font = |style: u16| self.style_fonts.get(usize::from(style)).copied().flatten();
        let font = character
            .and_then(|run| {
                font_of(run.sprms).or_else(|| character_style_of(run.sprms).and_then(style_font))
            })
            .or_else(|| paragraph.and_then(|run| style_font(run.style)));
        (
            font.and_then(|font| self.fonts.get(usize::from(font))),
            character_end.min(paragraph_end),
        )
    }
}

fn run_at<'r, 'w>(runs: &'r [OldRun<'w>], fc: u32, end: u32) -> (Option<&'r OldRun<'w>>, u32) {
    let index = runs.partition_point(|run| run.start <= fc);
    let next = runs.get(index).map_or(end, |run| run.start);
    match index.checked_sub(1).and_then(|index| runs.get(index)) {
        Some(run) if run.end > fc => (Some(run), run.end.min(next)),
        _ => (None, next),
    }
}

fn decode_byte(byte: u8, page: u32) -> u16 {
    byte.checked_sub(0x80)
        .zip(pages::table(page).or_else(|| pages::table(WINDOWS_LATIN)))
        .and_then(|(index, table)| table.get(usize::from(index)).copied())
        .filter(|unit| *unit != 0)
        .unwrap_or(u16::from(byte))
}

fn page_of(language: u16) -> u32 {
    match language {
        0x041A | 0x0405 | 0x040E | 0x0415 | 0x0418 | 0x041B | 0x0424 | 0x041C => 1250,
        0x0419 | 0x0422 | 0x0402 | 0x0423 | 0x0C1A | 0x042F => 1251,
        0x0408 => 1253,
        0x041F | 0x042C => 1254,
        0x040D => 1255,
        0x0401 | 0x0801 | 0x0C01 | 0x0429 | 0x0420 => 1256,
        0x0425..=0x0427 => 1257,
        0x042A => 1258,
        0x041E => 874,
        _ => WINDOWS_LATIN,
    }
}
