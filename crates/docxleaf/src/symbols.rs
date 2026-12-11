use crate::xml::is_document_char;

const PRIVATE_USE_BASE: u32 = 0xF000;
const PRIVATE_USE_SPACE: u32 = 0xF020;
const PRIVATE_USE_GLYPHS: std::ops::RangeInclusive<u32> = 0xF020..=0xF0FF;

type Table = &'static [(u8, char)];

pub(crate) fn is_symbol_font(font: &str) -> bool {
    table_of(font).is_some()
}

pub(crate) fn to_unicode(font: &str, code: u32) -> Option<char> {
    lookup(table_of(font)?, code)
}

pub(crate) fn without_private_use(text: String) -> String {
    if text.chars().any(is_private_use) {
        text.chars()
            .filter(|character| !is_private_use(*character))
            .collect()
    } else {
        text
    }
}

pub(crate) fn is_private_use(character: char) -> bool {
    matches!(u32::from(character), 0xE000..=0xF8FF | 0xF_0000..=0x10_FFFF)
}

pub(crate) fn convert_text(font: &str, text: &str) -> String {
    let Some(table) = table_of(font) else {
        return text.to_string();
    };
    text.chars()
        .filter_map(|character| {
            let code = u32::from(character);
            if character.is_whitespace() {
                Some(character)
            } else if code == PRIVATE_USE_SPACE {
                Some(' ')
            } else if code > 0xFF && !PRIVATE_USE_GLYPHS.contains(&code) {
                Some(character)
            } else {
                lookup(table, code)
            }
        })
        .collect()
}

fn table_of(font: &str) -> Option<Table> {
    let font = font.trim();
    if font.eq_ignore_ascii_case("Symbol") {
        Some(&SYMBOL)
    } else if font.eq_ignore_ascii_case("Wingdings") {
        Some(&WINGDINGS)
    } else if font.eq_ignore_ascii_case("Wingdings 2") {
        Some(&WINGDINGS_2)
    } else {
        None
    }
}

fn lookup(table: Table, code: u32) -> Option<char> {
    let glyph = if PRIVATE_USE_GLYPHS.contains(&code) {
        code.checked_sub(PRIVATE_USE_BASE)?
    } else {
        code
    };
    let glyph = u8::try_from(glyph).ok()?;
    let index = table.binary_search_by_key(&glyph, |entry| entry.0).ok()?;
    table
        .get(index)
        .map(|entry| entry.1)
        .filter(|character| is_document_char(*character))
}

const SYMBOL: [(u8, char); 188] = [
    (0x20, ' '),
    (0x21, '!'),
    (0x22, '\u{2200}'),
    (0x23, '#'),
    (0x24, '\u{2203}'),
    (0x25, '%'),
    (0x26, '&'),
    (0x27, '\u{220b}'),
    (0x28, '('),
    (0x29, ')'),
    (0x2A, '\u{2217}'),
    (0x2B, '+'),
    (0x2C, ','),
    (0x2D, '\u{2212}'),
    (0x2E, '.'),
    (0x2F, '/'),
    (0x30, '0'),
    (0x31, '1'),
    (0x32, '2'),
    (0x33, '3'),
    (0x34, '4'),
    (0x35, '5'),
    (0x36, '6'),
    (0x37, '7'),
    (0x38, '8'),
    (0x39, '9'),
    (0x3A, ':'),
    (0x3B, ';'),
    (0x3C, '<'),
    (0x3D, '='),
    (0x3E, '>'),
    (0x3F, '?'),
    (0x40, '\u{2245}'),
    (0x41, '\u{391}'),
    (0x42, '\u{392}'),
    (0x43, '\u{3a7}'),
    (0x44, '\u{394}'),
    (0x45, '\u{395}'),
    (0x46, '\u{3a6}'),
    (0x47, '\u{393}'),
    (0x48, '\u{397}'),
    (0x49, '\u{399}'),
    (0x4A, '\u{3d1}'),
    (0x4B, '\u{39a}'),
    (0x4C, '\u{39b}'),
    (0x4D, '\u{39c}'),
    (0x4E, '\u{39d}'),
    (0x4F, '\u{39f}'),
    (0x50, '\u{3a0}'),
    (0x51, '\u{398}'),
    (0x52, '\u{3a1}'),
    (0x53, '\u{3a3}'),
    (0x54, '\u{3a4}'),
    (0x55, '\u{3a5}'),
    (0x56, '\u{3c2}'),
    (0x57, '\u{3a9}'),
    (0x58, '\u{39e}'),
    (0x59, '\u{3a8}'),
    (0x5A, '\u{396}'),
    (0x5B, '['),
    (0x5C, '\u{2234}'),
    (0x5D, ']'),
    (0x5E, '\u{22a5}'),
    (0x5F, '_'),
    (0x61, '\u{3b1}'),
    (0x62, '\u{3b2}'),
    (0x63, '\u{3c7}'),
    (0x64, '\u{3b4}'),
    (0x65, '\u{3b5}'),
    (0x66, '\u{3c6}'),
    (0x67, '\u{3b3}'),
    (0x68, '\u{3b7}'),
    (0x69, '\u{3b9}'),
    (0x6A, '\u{3d5}'),
    (0x6B, '\u{3ba}'),
    (0x6C, '\u{3bb}'),
    (0x6D, '\u{3bc}'),
    (0x6E, '\u{3bd}'),
    (0x6F, '\u{3bf}'),
    (0x70, '\u{3c0}'),
    (0x71, '\u{3b8}'),
    (0x72, '\u{3c1}'),
    (0x73, '\u{3c3}'),
    (0x74, '\u{3c4}'),
    (0x75, '\u{3c5}'),
    (0x76, '\u{3d6}'),
    (0x77, '\u{3c9}'),
    (0x78, '\u{3be}'),
    (0x79, '\u{3c8}'),
    (0x7A, '\u{3b6}'),
    (0x7B, '{'),
    (0x7C, '|'),
    (0x7D, '}'),
    (0x7E, '\u{223c}'),
    (0xA0, '\u{20ac}'),
    (0xA1, '\u{3d2}'),
    (0xA2, '\u{2032}'),
    (0xA3, '\u{2264}'),
    (0xA4, '\u{2044}'),
    (0xA5, '\u{221e}'),
    (0xA6, '\u{192}'),
    (0xA7, '\u{2663}'),
    (0xA8, '\u{2666}'),
    (0xA9, '\u{2665}'),
    (0xAA, '\u{2660}'),
    (0xAB, '\u{2194}'),
    (0xAC, '\u{2190}'),
    (0xAD, '\u{2191}'),
    (0xAE, '\u{2192}'),
    (0xAF, '\u{2193}'),
    (0xB0, '\u{b0}'),
    (0xB1, '\u{b1}'),
    (0xB2, '\u{2033}'),
    (0xB3, '\u{2265}'),
    (0xB4, '\u{d7}'),
    (0xB5, '\u{221d}'),
    (0xB6, '\u{2202}'),
    (0xB7, '\u{2022}'),
    (0xB8, '\u{f7}'),
    (0xB9, '\u{2260}'),
    (0xBA, '\u{2261}'),
    (0xBB, '\u{2248}'),
    (0xBC, '\u{2026}'),
    (0xBD, '\u{23d0}'),
    (0xBE, '\u{23af}'),
    (0xBF, '\u{21b5}'),
    (0xC0, '\u{2135}'),
    (0xC1, '\u{2111}'),
    (0xC2, '\u{211c}'),
    (0xC3, '\u{2118}'),
    (0xC4, '\u{2297}'),
    (0xC5, '\u{2295}'),
    (0xC6, '\u{2205}'),
    (0xC7, '\u{2229}'),
    (0xC8, '\u{222a}'),
    (0xC9, '\u{2283}'),
    (0xCA, '\u{2287}'),
    (0xCB, '\u{2284}'),
    (0xCC, '\u{2282}'),
    (0xCD, '\u{2286}'),
    (0xCE, '\u{2208}'),
    (0xCF, '\u{2209}'),
    (0xD0, '\u{2220}'),
    (0xD1, '\u{2207}'),
    (0xD2, '\u{ae}'),
    (0xD3, '\u{a9}'),
    (0xD4, '\u{2122}'),
    (0xD5, '\u{220f}'),
    (0xD6, '\u{221a}'),
    (0xD7, '\u{22c5}'),
    (0xD8, '\u{ac}'),
    (0xD9, '\u{2227}'),
    (0xDA, '\u{2228}'),
    (0xDB, '\u{21d4}'),
    (0xDC, '\u{21d0}'),
    (0xDD, '\u{21d1}'),
    (0xDE, '\u{21d2}'),
    (0xDF, '\u{21d3}'),
    (0xE0, '\u{25ca}'),
    (0xE1, '\u{27e8}'),
    (0xE2, '\u{ae}'),
    (0xE3, '\u{a9}'),
    (0xE4, '\u{2122}'),
    (0xE5, '\u{2211}'),
    (0xE6, '\u{239b}'),
    (0xE7, '\u{239c}'),
    (0xE8, '\u{239d}'),
    (0xE9, '\u{23a1}'),
    (0xEA, '\u{23a2}'),
    (0xEB, '\u{23a3}'),
    (0xEC, '\u{23a7}'),
    (0xED, '\u{23a8}'),
    (0xEE, '\u{23a9}'),
    (0xEF, '\u{23aa}'),
    (0xF1, '\u{27e9}'),
    (0xF2, '\u{222b}'),
    (0xF3, '\u{2320}'),
    (0xF4, '\u{23ae}'),
    (0xF5, '\u{2321}'),
    (0xF6, '\u{239e}'),
    (0xF7, '\u{239f}'),
    (0xF8, '\u{23a0}'),
    (0xF9, '\u{23a4}'),
    (0xFA, '\u{23a5}'),
    (0xFB, '\u{23a6}'),
    (0xFC, '\u{23ab}'),
    (0xFD, '\u{23ac}'),
    (0xFE, '\u{23ad}'),
];

const WINGDINGS_2: [(u8, char); 5] = [
    (0x4F, '\u{2717}'),
    (0x50, '\u{2713}'),
    (0x52, '\u{2611}'),
    (0x54, '\u{2612}'),
    (0xA3, '\u{25a1}'),
];

const WINGDINGS: [(u8, char); 25] = [
    (0x21, '\u{270f}'),
    (0x22, '\u{2702}'),
    (0x28, '\u{260e}'),
    (0x41, '\u{270c}'),
    (0x45, '\u{261c}'),
    (0x46, '\u{261e}'),
    (0x47, '\u{261d}'),
    (0x48, '\u{261f}'),
    (0x49, '\u{270b}'),
    (0x4A, '\u{263a}'),
    (0x4C, '\u{2639}'),
    (0x4E, '\u{2620}'),
    (0x6C, '\u{25cf}'),
    (0x6E, '\u{25a0}'),
    (0x6F, '\u{25a1}'),
    (0x71, '\u{2751}'),
    (0x76, '\u{2756}'),
    (0x9F, '\u{2022}'),
    (0xA7, '\u{25aa}'),
    (0xA8, '\u{2610}'),
    (0xD8, '\u{27a2}'),
    (0xE0, '\u{2794}'),
    (0xFC, '\u{2713}'),
    (0xFD, '\u{2612}'),
    (0xFE, '\u{2611}'),
];

#[cfg(test)]
#[path = "symbols.test.rs"]
mod tests;
