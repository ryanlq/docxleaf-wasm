use super::*;
use crate::limits::Limits;
use crate::xml::Tree;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn root(body: &str) -> Tree {
    let xml = format!(r#"<w:numbering xmlns:w="{W}">{body}</w:numbering>"#);
    crate::fixture::parse_xml(xml.as_bytes(), &Limits::default()).unwrap()
}

fn styles(body: &str) -> Styles {
    let xml = format!(r#"<w:styles xmlns:w="{W}">{body}</w:styles>"#);
    Styles::parse(
        crate::fixture::parse_xml(xml.as_bytes(), &Limits::default())
            .unwrap()
            .root(),
        &HashMap::new(),
    )
}

fn numbering(body: &str) -> Numbering {
    Numbering::parse(root(body).root(), &Styles::default())
}

fn lvl(index: u8, start: Option<u32>, format: &str, text: &str, extra: &str) -> String {
    let start = start.map_or(String::new(), |s| format!(r#"<w:start w:val="{s}"/>"#));
    format!(
        r#"<w:lvl w:ilvl="{index}">{start}<w:numFmt w:val="{format}"/><w:lvlText w:val="{text}"/>{extra}</w:lvl>"#
    )
}

fn abstract_num(id: u32, levels: &str) -> String {
    format!(r#"<w:abstractNum w:abstractNumId="{id}">{levels}</w:abstractNum>"#)
}

fn num(id: u32, abstract_id: u32, extra: &str) -> String {
    format!(r#"<w:num w:numId="{id}"><w:abstractNumId w:val="{abstract_id}"/>{extra}</w:num>"#)
}

fn outline() -> Numbering {
    numbering(&format!(
        "{}{}",
        abstract_num(
            0,
            &format!(
                "{}{}{}",
                lvl(0, Some(1), "decimal", "%1.", ""),
                lvl(1, Some(1), "lowerLetter", "%2.", ""),
                lvl(2, Some(1), "lowerRoman", "%3.", ""),
            )
        ),
        num(1, 0, "")
    ))
}

fn label(text: &str) -> Option<Marker> {
    Some(Marker::Label(text.to_string()))
}

#[test]
fn simple_decimal() {
    let n = outline();
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "1", 0), Some(Marker::Number(1)));
    assert_eq!(c.next(&n, "1", 0), Some(Marker::Number(2)));
    assert_eq!(c.next(&n, "1", 0), Some(Marker::Number(3)));
}

#[test]
fn bullets() {
    let n = numbering(&format!(
        "{}{}",
        abstract_num(0, &lvl(0, None, "bullet", "\u{2022}", "")),
        num(1, 0, "")
    ));
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "1", 0), Some(Marker::Bullet));
    assert_eq!(c.next(&n, "1", 0), Some(Marker::Bullet));
}

#[test]
fn nested_levels_reset_when_parent_advances() {
    let n = outline();
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "1", 0), Some(Marker::Number(1)));
    assert_eq!(c.next(&n, "1", 1), label("a."));
    assert_eq!(c.next(&n, "1", 1), label("b."));
    assert_eq!(c.next(&n, "1", 2), label("i."));
    assert_eq!(c.next(&n, "1", 2), label("ii."));
    assert_eq!(c.next(&n, "1", 0), Some(Marker::Number(2)));
    assert_eq!(c.next(&n, "1", 1), label("a."));
    assert_eq!(c.next(&n, "1", 2), label("i."));
}

#[test]
fn legal_style_label() {
    let n = numbering(&format!(
        "{}{}",
        abstract_num(
            0,
            &format!(
                "{}{}",
                lvl(0, Some(1), "upperRoman", "%1.", ""),
                lvl(1, Some(1), "decimal", "%1.%2.", "")
            )
        ),
        num(1, 0, "")
    ));
    let mut c = Counters::default();
    c.next(&n, "1", 0);
    assert_eq!(c.next(&n, "1", 1), label("I.1."));
}

#[test]
fn is_lgl_forces_decimal_for_all_levels() {
    let n = numbering(&format!(
        "{}{}",
        abstract_num(
            0,
            &format!(
                "{}{}",
                lvl(0, Some(1), "upperRoman", "%1.", ""),
                lvl(1, Some(1), "decimal", "%1.%2.", "<w:isLgl/>")
            )
        ),
        num(1, 0, "")
    ));
    let mut c = Counters::default();
    c.next(&n, "1", 0);
    c.next(&n, "1", 0);
    assert_eq!(c.next(&n, "1", 1), label("2.1."));
}

#[test]
fn is_lgl_keeps_leading_zeros() {
    let n = numbering(&format!(
        "{}{}",
        abstract_num(
            0,
            &format!(
                "{}{}",
                lvl(0, Some(1), "upperRoman", "Article %1", ""),
                lvl(1, Some(1), "decimalZero", "Section %1.%2", "<w:isLgl/>")
            )
        ),
        num(1, 0, "")
    ));
    let mut c = Counters::default();
    c.next(&n, "1", 0);
    assert_eq!(c.next(&n, "1", 1), label("Section 1.01"));
}

#[test]
fn shallower_unset_level_counts_as_start() {
    let n = numbering(&format!(
        "{}{}",
        abstract_num(
            0,
            &format!(
                "{}{}",
                lvl(0, Some(5), "decimal", "%1.", ""),
                lvl(1, Some(1), "decimal", "%1.%2.", "")
            )
        ),
        num(1, 0, "")
    ));
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "1", 1), label("5.1."));
}

#[test]
fn two_nums_share_one_sequence() {
    let n = numbering(&format!(
        "{}{}{}",
        abstract_num(0, &lvl(0, Some(1), "decimal", "%1.", "")),
        num(1, 0, ""),
        num(2, 0, "")
    ));
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "1", 0), Some(Marker::Number(1)));
    assert_eq!(c.next(&n, "2", 0), Some(Marker::Number(2)));
    assert_eq!(c.next(&n, "1", 0), Some(Marker::Number(3)));
}

#[test]
fn start_override_restarts() {
    let n = numbering(&format!(
        "{}{}{}",
        abstract_num(0, &lvl(0, Some(1), "decimal", "%1.", "")),
        num(1, 0, ""),
        num(
            2,
            0,
            r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="10"/></w:lvlOverride>"#
        )
    ));
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "1", 0), Some(Marker::Number(1)));
    assert_eq!(c.next(&n, "1", 0), Some(Marker::Number(2)));
    assert_eq!(c.next(&n, "2", 0), Some(Marker::Number(10)));
    assert_eq!(c.next(&n, "2", 0), Some(Marker::Number(11)));
}

#[test]
fn an_overridden_parent_shown_in_a_label_counts_as_used() {
    let n = numbering(&format!(
        "{}{}{}",
        abstract_num(
            0,
            &format!(
                "{}{}",
                lvl(0, Some(1), "decimal", "%1", ""),
                lvl(1, Some(1), "decimal", "%1.%2", "")
            )
        ),
        num(1, 0, ""),
        num(
            2,
            0,
            r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="2"/></w:lvlOverride><w:lvlOverride w:ilvl="1"><w:startOverride w:val="99"/></w:lvlOverride>"#
        )
    ));
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "1", 0), label("1"));
    assert_eq!(c.next(&n, "2", 1), label("2.99"));
    assert_eq!(c.next(&n, "1", 1), label("2.100"));
    assert_eq!(c.next(&n, "1", 0), label("3"));
}

#[test]
fn level_override_replaces_definition() {
    let n = numbering(&format!(
        "{}{}",
        abstract_num(0, &lvl(0, Some(1), "decimal", "%1.", "")),
        num(
            1,
            0,
            &format!(
                r#"<w:lvlOverride w:ilvl="0">{}</w:lvlOverride>"#,
                lvl(0, Some(1), "upperLetter", "(%1)", "")
            )
        )
    ));
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "1", 0), label("(A)"));
    assert_eq!(c.next(&n, "1", 0), label("(B)"));
}

#[test]
fn start_defaults_to_zero() {
    let n = numbering(&format!(
        "{}{}",
        abstract_num(0, &lvl(0, None, "decimal", "%1.", "")),
        num(1, 0, "")
    ));
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "1", 0), Some(Marker::Number(0)));
    assert_eq!(c.next(&n, "1", 0), Some(Marker::Number(1)));
}

#[test]
fn num_style_link_takes_levels_from_style() {
    let s = styles(
        r#"<w:style w:type="numbering" w:styleId="MyList"><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr></w:style>"#,
    );
    let body = format!(
        "{}{}{}{}",
        abstract_num(0, &lvl(0, Some(1), "upperLetter", "%1)", "")),
        r#"<w:abstractNum w:abstractNumId="1"><w:numStyleLink w:val="MyList"/></w:abstractNum>"#,
        num(1, 0, ""),
        num(2, 1, "")
    );
    let n = Numbering::parse(root(&body).root(), &s);
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "2", 0), label("A)"));
    assert_eq!(c.next(&n, "1", 0), label("B)"));
}

#[test]
fn num_style_link_cycle_gives_none() {
    let s = styles(
        r#"<w:style w:type="numbering" w:styleId="L"><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr></w:style>"#,
    );
    let body = format!(
        "{}{}",
        r#"<w:abstractNum w:abstractNumId="0"><w:numStyleLink w:val="L"/></w:abstractNum>"#,
        num(1, 0, "")
    );
    let n = Numbering::parse(root(&body).root(), &s);
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "1", 0), None);
}

#[test]
fn letters_repeat_past_twenty_six() {
    assert_eq!(format_number("upperLetter", 1), "A");
    assert_eq!(format_number("upperLetter", 26), "Z");
    assert_eq!(format_number("upperLetter", 27), "AA");
    assert_eq!(format_number("lowerLetter", 28), "bb");
    assert_eq!(format_number("lowerLetter", 0), "0");
    assert_eq!(format_number("lowerLetter", u32::MAX), u32::MAX.to_string());
}

#[test]
fn roman_numerals() {
    assert_eq!(format_number("lowerRoman", 4), "iv");
    assert_eq!(format_number("upperRoman", 1994), "MCMXCIV");
    assert_eq!(format_number("upperRoman", 4000), "4000");
    assert_eq!(format_number("lowerRoman", 0), "0");
}

#[test]
fn ordinals() {
    let texts: Vec<String> = [1, 2, 3, 4, 11, 12, 13, 21, 22, 112]
        .iter()
        .map(|n| format_number("ordinal", *n))
        .collect();
    assert_eq!(
        texts,
        [
            "1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "112th"
        ]
    );
}

#[test]
fn other_formats() {
    assert_eq!(format_number("decimalZero", 7), "07");
    assert_eq!(format_number("decimalZero", 12), "12");
    assert_eq!(format_number("decimalEnclosedCircle", 1), "\u{2460}");
    assert_eq!(format_number("decimalEnclosedCircle", 20), "\u{2473}");
    assert_eq!(format_number("decimalEnclosedCircle", 21), "21");
    assert_eq!(format_number("unknownFormat", 5), "5");
    assert_eq!(format_number("none", 5), "");
}

#[test]
fn ganada_and_chosung_cycle() {
    assert_eq!(format_number("ganada", 1), "가");
    assert_eq!(format_number("ganada", 3), "다");
    assert_eq!(format_number("ganada", 14), "하");
    assert_eq!(format_number("ganada", 15), "가");
    assert_eq!(format_number("chosung", 2), "ㄴ");
    assert_eq!(format_number("chosung", 15), "ㄱ");
}

#[test]
fn ganada_marker() {
    let n = numbering(&format!(
        "{}{}",
        abstract_num(0, &lvl(0, Some(1), "ganada", "%1.", "")),
        num(1, 0, "")
    ));
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "1", 0), label("가."));
    assert_eq!(c.next(&n, "1", 0), label("나."));
}

#[test]
fn unknown_num_id_gives_none() {
    let n = outline();
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "99", 0), None);
}

#[test]
fn unknown_abstract_gives_none() {
    let n = numbering(&num(1, 42, ""));
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "1", 0), None);
}

#[test]
fn level_beyond_eight_gives_none() {
    let n = outline();
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "1", 9), None);
}

#[test]
fn missing_level_gives_none() {
    let n = outline();
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "1", 5), None);
}

#[test]
fn empty_label_gives_none() {
    let n = numbering(&format!(
        "{}{}",
        abstract_num(0, &lvl(0, Some(1), "none", "%1", "")),
        num(1, 0, "")
    ));
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "1", 0), None);
}

#[test]
fn unknown_percent_sequences_are_literal() {
    let n = numbering(&format!(
        "{}{}",
        abstract_num(0, &lvl(0, Some(1), "decimal", "100%% %x %1", "")),
        num(1, 0, "")
    ));
    let mut c = Counters::default();
    assert_eq!(c.next(&n, "1", 0), label("100%% %x 1"));
}

#[test]
fn restart_zero_keeps_counting() {
    let n = numbering(&format!(
        "{}{}",
        abstract_num(
            0,
            &format!(
                "{}{}",
                lvl(0, Some(1), "decimal", "%1.", ""),
                lvl(1, Some(1), "decimal", "%2)", r#"<w:lvlRestart w:val="0"/>"#)
            )
        ),
        num(1, 0, "")
    ));
    let mut c = Counters::default();
    c.next(&n, "1", 0);
    assert_eq!(c.next(&n, "1", 1), label("1)"));
    c.next(&n, "1", 0);
    assert_eq!(c.next(&n, "1", 1), label("2)"));
}

#[test]
fn restart_names_the_level_that_restarts_it() {
    let n = numbering(&format!(
        "{}{}",
        abstract_num(
            0,
            &format!(
                "{}{}{}",
                lvl(0, Some(1), "decimal", "%1.", ""),
                lvl(1, Some(1), "decimal", "%2)", ""),
                lvl(2, Some(1), "decimal", "%3]", r#"<w:lvlRestart w:val="1"/>"#)
            )
        ),
        num(1, 0, "")
    ));
    let mut c = Counters::default();
    c.next(&n, "1", 0);
    c.next(&n, "1", 1);
    assert_eq!(c.next(&n, "1", 2), label("1]"));
    c.next(&n, "1", 1);
    assert_eq!(c.next(&n, "1", 2), label("2]"));
    c.next(&n, "1", 0);
    c.next(&n, "1", 1);
    assert_eq!(c.next(&n, "1", 2), label("1]"));
}

#[test]
fn number_in_dash_wraps_the_decimal_number_in_dashes() {
    assert_eq!(format_number("numberInDash", 12), "- 12 -");
}
