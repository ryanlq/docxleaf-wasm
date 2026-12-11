use super::*;

#[test]
fn symbol_alpha_is_greek_alpha() {
    assert_eq!(to_unicode("Symbol", 0xF061), Some('\u{3b1}'));
    assert_eq!(to_unicode("Symbol", 0x61), Some('\u{3b1}'));
}

#[test]
fn wingdings_checked_box() {
    assert_eq!(to_unicode("Wingdings", 0xF0FE), Some('\u{2611}'));
    assert_eq!(to_unicode("Wingdings", 0xFE), Some('\u{2611}'));
}

#[test]
fn the_font_name_ignores_case_and_surrounding_space() {
    assert_eq!(to_unicode("  wingdings ", 0xF0FE), Some('\u{2611}'));
    assert_eq!(to_unicode("SYMBOL", 0xF061), Some('\u{3b1}'));
}

#[test]
fn an_unknown_font_maps_nothing() {
    assert_eq!(to_unicode("Calibri", 0xF061), None);
    assert!(!is_symbol_font("Wingdings 3"));
    assert!(is_symbol_font("Symbol"));
}

#[test]
fn an_unknown_glyph_maps_nothing() {
    assert_eq!(to_unicode("Symbol", 0xF060), None);
    assert_eq!(to_unicode("Symbol", 0xF0F0), None);
    assert_eq!(to_unicode("Wingdings", 0xF0C0), None);
    assert_eq!(to_unicode("Symbol", 0x1F), None);
}

#[test]
fn codes_outside_the_glyph_range_map_nothing() {
    assert_eq!(to_unicode("Symbol", 0x3b1), None);
    assert_eq!(to_unicode("Symbol", 0xF100), None);
    assert_eq!(to_unicode("Symbol", 0xF01F), None);
    assert_eq!(to_unicode("Symbol", u32::MAX), None);
}

#[test]
fn the_tables_are_sorted_without_duplicates() {
    for table in [&SYMBOL[..], &WINGDINGS[..]] {
        assert!(table.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }
}

#[test]
fn every_mapped_character_is_a_document_character() {
    for table in [&SYMBOL[..], &WINGDINGS[..]] {
        assert!(table.iter().all(|entry| is_document_char(entry.1)));
    }
}

#[test]
fn text_converts_character_by_character() {
    assert_eq!(convert_text("Symbol", "ab"), "\u{3b1}\u{3b2}");
    assert_eq!(
        convert_text("Symbol", "a\u{f062}\u{20ac}`"),
        "\u{3b1}\u{3b2}\u{20ac}"
    );
    assert_eq!(convert_text("Calibri", "ab"), "ab");
}

#[test]
fn spaces_between_glyphs_stay() {
    assert_eq!(
        convert_text("Wingdings", "\u{fc} \u{fc}\u{f020}\u{fe}"),
        "\u{2713} \u{2713} \u{2611}"
    );
}

#[test]
fn wingdings_2_check_boxes_and_bullets_read() {
    assert_eq!(to_unicode("Wingdings 2", 0xF052), Some('\u{2611}'));
    assert_eq!(to_unicode("Wingdings 2", 0x54), Some('\u{2612}'));
    assert_eq!(to_unicode("Wingdings", 0x9F), Some('\u{2022}'));
}

#[test]
fn private_use_characters_leave_text_in_other_fonts() {
    assert_eq!(
        without_private_use("a\u{f0b7}b\u{e000}c".to_string()),
        "abc"
    );
    assert_eq!(without_private_use("plain".to_string()), "plain");
}
