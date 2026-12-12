use super::*;
use crate::limits::Limits;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn styles(body: &str) -> Styles {
    let xml = format!(r#"<w:styles xmlns:w="{W}">{body}</w:styles>"#);
    let tree = crate::fixture::parse_xml(xml.as_bytes(), &Limits::default()).unwrap();
    Styles::parse(tree.root(), &HashMap::new())
}

fn run(styles: &Styles, id: &str) -> TextStyle {
    styles
        .paragraph_run(None, &Role::Body)
        .apply(&styles.character(Some(id)))
}

fn paragraph_style(id: &str, name: &str, extra: &str) -> String {
    format!(
        r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="{name}"/>{extra}</w:style>"#
    )
}

#[test]
fn heading_from_name_is_case_insensitive() {
    let s = styles(&format!(
        "{}{}{}",
        paragraph_style("A", "heading 2", ""),
        paragraph_style("B", "  Heading 3 ", ""),
        paragraph_style("C", "Title", ""),
    ));
    assert_eq!(
        s.paragraph("A").heading,
        Some(Role::Heading {
            level: 2,
            label: None
        })
    );
    assert_eq!(
        s.paragraph("B").heading,
        Some(Role::Heading {
            level: 3,
            label: None
        })
    );
    assert_eq!(s.paragraph("C").heading, Some(Role::Title));
}

#[test]
fn heading_level_is_capped_at_six() {
    let s = styles(&paragraph_style("H9", "heading 9", ""));
    assert_eq!(
        s.paragraph("H9").heading,
        Some(Role::Heading {
            level: 6,
            label: None
        })
    );
}

#[test]
fn heading_from_outline_level() {
    let s = styles(&paragraph_style(
        "X",
        "Custom",
        r#"<w:pPr><w:outlineLvl w:val="2"/></w:pPr>"#,
    ));
    assert_eq!(
        s.paragraph("X").heading,
        Some(Role::Heading {
            level: 3,
            label: None
        })
    );
}

#[test]
fn name_wins_over_outline_level() {
    let s = styles(&paragraph_style(
        "X",
        "heading 1",
        r#"<w:pPr><w:outlineLvl w:val="4"/></w:pPr>"#,
    ));
    assert_eq!(
        s.paragraph("X").heading,
        Some(Role::Heading {
            level: 1,
            label: None
        })
    );
}

#[test]
fn heading_inherited_through_based_on() {
    let s = styles(&format!(
        "{}{}",
        paragraph_style("Base", "heading 2", ""),
        paragraph_style("Child", "Child", r#"<w:basedOn w:val="Base"/>"#),
    ));
    assert_eq!(
        s.paragraph("Child").heading,
        Some(Role::Heading {
            level: 2,
            label: None
        })
    );
}

#[test]
fn outline_level_nine_is_body_text() {
    let s = styles(&format!(
        "{}{}",
        paragraph_style("Base", "heading 2", ""),
        paragraph_style(
            "Child",
            "Child",
            r#"<w:basedOn w:val="Base"/><w:pPr><w:outlineLvl w:val="9"/></w:pPr>"#
        ),
    ));
    assert_eq!(s.paragraph("Child").heading, None);
}

#[test]
fn based_on_cycle_terminates() {
    let s = styles(&format!(
        "{}{}",
        paragraph_style("A", "A", r#"<w:basedOn w:val="B"/>"#),
        paragraph_style("B", "B", r#"<w:basedOn w:val="A"/>"#),
    ));
    assert_eq!(s.paragraph("A"), ParagraphFacts::default());
}

#[test]
fn unknown_style_gives_default_facts() {
    let s = styles("");
    assert_eq!(s.paragraph("Nope"), ParagraphFacts::default());
    assert_eq!(run(&s, "Nope"), TextStyle::default());
}

#[test]
fn numbering_inherited_with_level() {
    let s = styles(&format!(
        "{}{}",
        paragraph_style(
            "Base",
            "Base",
            r#"<w:pPr><w:numPr><w:ilvl w:val="1"/><w:numId w:val="7"/></w:numPr></w:pPr>"#
        ),
        paragraph_style("Child", "Child", r#"<w:basedOn w:val="Base"/>"#),
    ));
    assert_eq!(
        s.paragraph("Child").numbering,
        Some(NumberingRef {
            num_id: "7".to_string(),
            level: 1,
            direct: false
        })
    );
}

#[test]
fn num_id_zero_stops_numbering() {
    let s = styles(&format!(
        "{}{}",
        paragraph_style(
            "Base",
            "Base",
            r#"<w:pPr><w:numPr><w:numId w:val="7"/></w:numPr></w:pPr>"#
        ),
        paragraph_style(
            "Child",
            "Child",
            r#"<w:basedOn w:val="Base"/><w:pPr><w:numPr><w:numId w:val="0"/></w:numPr></w:pPr>"#
        ),
    ));
    assert_eq!(s.paragraph("Child").numbering, None);
    assert!(s.paragraph("Base").numbering.is_some());
}

#[test]
fn run_toggles() {
    let s = styles(
        r#"<w:style w:type="character" w:styleId="Base"><w:rPr><w:b/><w:i/></w:rPr></w:style>
        <w:style w:type="character" w:styleId="Child"><w:basedOn w:val="Base"/><w:rPr><w:b w:val="0"/><w:strike/></w:rPr></w:style>"#,
    );
    assert_eq!(
        run(&s, "Base"),
        TextStyle {
            bold: true,
            italic: true,
            strike: false,
            ..TextStyle::default()
        }
    );
    assert_eq!(
        run(&s, "Child"),
        TextStyle {
            bold: false,
            italic: true,
            strike: true,
            ..TextStyle::default()
        }
    );
}

#[test]
fn double_strike_counts_as_strike() {
    let s = styles(
        r#"<w:style w:type="character" w:styleId="D"><w:rPr><w:dstrike/></w:rPr></w:style>"#,
    );
    assert!(run(&s, "D").strike);
}

#[test]
fn toggle_values() {
    let parse = |xml: &str| {
        let xml = format!(r#"<w:b xmlns:w="{W}" {xml}/>"#);
        toggle_is_on(
            crate::fixture::parse_xml(xml.as_bytes(), &Limits::default())
                .unwrap()
                .root(),
        )
    };
    assert!(parse(""));
    assert!(parse(r#"w:val="true""#));
    assert!(parse(r#"w:val="1""#));
    assert!(parse(r#"w:val="on""#));
    assert!(parse(r#"w:val="weird""#));
    assert!(!parse(r#"w:val="false""#));
    assert!(!parse(r#"w:val="0""#));
    assert!(!parse(r#"w:val="off""#));
}

#[test]
fn duplicate_style_ids_first_wins() {
    let s = styles(&format!(
        "{}{}",
        paragraph_style("A", "heading 1", ""),
        paragraph_style("A", "heading 2", ""),
    ));
    assert_eq!(
        s.paragraph("A").heading,
        Some(Role::Heading {
            level: 1,
            label: None
        })
    );
}

#[test]
fn numbering_style_num_id_follows_based_on() {
    let s = styles(
        r#"<w:style w:type="numbering" w:styleId="List"><w:pPr><w:numPr><w:numId w:val="3"/></w:numPr></w:pPr></w:style>
        <w:style w:type="numbering" w:styleId="Sub"><w:basedOn w:val="List"/></w:style>
        <w:style w:type="paragraph" w:styleId="P"><w:pPr><w:numPr><w:numId w:val="4"/></w:numPr></w:pPr></w:style>"#,
    );
    assert_eq!(s.numbering_style_num_id("List"), Some("3"));
    assert_eq!(s.numbering_style_num_id("Sub"), Some("3"));
    assert_eq!(s.numbering_style_num_id("P"), None);
    assert_eq!(s.numbering_style_num_id("Missing"), None);
}

#[test]
fn vertical_alignment_and_caps_resolve_through_based_on() {
    let s = styles(
        r#"<w:style w:type="character" w:styleId="A"><w:rPr><w:vertAlign w:val="subscript"/><w:caps/></w:rPr></w:style>
        <w:style w:type="character" w:styleId="B"><w:basedOn w:val="A"/><w:rPr><w:caps w:val="0"/></w:rPr></w:style>
        <w:style w:type="character" w:styleId="C"><w:basedOn w:val="B"/><w:rPr><w:vertAlign w:val="baseline"/></w:rPr></w:style>"#,
    );
    assert_eq!(run(&s, "A").vertical, Vertical::Subscript);
    assert!(run(&s, "A").caps);
    assert_eq!(run(&s, "B").vertical, Vertical::Subscript);
    assert!(!run(&s, "B").caps);
    assert_eq!(run(&s, "C").vertical, Vertical::Baseline);
}

#[test]
fn code_and_quote_names_are_found_along_the_chain() {
    let s = styles(&format!(
        "{}{}{}{}{}{}",
        paragraph_style("Q", "Intense QUOTE", ""),
        r#"<w:style w:type="paragraph" w:styleId="K"><w:name w:val="Kid"/><w:basedOn w:val="Q"/></w:style>"#,
        paragraph_style("S", "Source Code", ""),
        paragraph_style("P", "html preformatted", ""),
        paragraph_style("N", "Decoder", ""),
        paragraph_style("Z", "Zip Code", ""),
    ));
    assert!(s.paragraph("Q").quote);
    assert!(s.paragraph("K").quote);
    assert!(s.paragraph("S").code);
    assert!(s.paragraph("P").code);
    assert!(!s.paragraph("N").code);
    assert!(!s.paragraph("N").quote);
    assert!(!s.paragraph("Z").code);
}

#[test]
fn quote_styles_of_other_writers_are_quotes() {
    let s = styles(&format!(
        "{}{}{}{}",
        paragraph_style("B", "Block Quotation", ""),
        paragraph_style("Q", "Quotations", ""),
        paragraph_style("T", "Block Text", ""),
        paragraph_style("N", "Quoted Price", ""),
    ));
    assert!(s.paragraph("B").quote);
    assert!(s.paragraph("Q").quote);
    assert!(s.paragraph("T").quote);
    assert!(!s.paragraph("N").quote);
}

fn character_style(id: &str, name: &str, extra: &str) -> String {
    format!(
        r#"<w:style w:type="character" w:styleId="{id}"><w:name w:val="{name}"/>{extra}</w:style>"#
    )
}

#[test]
fn code_runs_come_from_known_names_not_any_word_code() {
    let s = styles(&format!(
        "{}{}{}",
        character_style("V", "Verbatim Char", ""),
        character_style("H", "HTML Code", ""),
        character_style("P", "Postal Code", ""),
    ));
    assert!(run(&s, "V").code);
    assert!(run(&s, "H").code);
    assert!(!run(&s, "P").code);
}

#[test]
fn a_monospace_style_font_is_code_unless_it_is_the_document_font() {
    let mono = r#"<w:rPr><w:rFonts w:ascii="Courier New" w:hAnsi="Courier New"/></w:rPr>"#;
    let s = styles(&format!(
        "{}{}{}{}",
        paragraph_style("Listing", "Listing", mono),
        character_style(
            "Term",
            "Term",
            r#"<w:rPr><w:rFonts w:hAnsi="DejaVu Sans Mono"/></w:rPr>"#
        ),
        character_style(
            "Script",
            "Script",
            r#"<w:rPr><w:rFonts w:ascii="Monotype Corsiva"/></w:rPr>"#
        ),
        r#"<w:style w:type="paragraph" w:styleId="Kid"><w:name w:val="Kid"/><w:basedOn w:val="Listing"/></w:style>"#,
    ));
    assert!(s.paragraph("Listing").code);
    assert!(s.paragraph("Kid").code);
    assert!(run(&s, "Term").code);
    assert!(!run(&s, "Script").code);
    assert!(s.is_code_font("Consolas"));
    assert!(s.is_code_font("D2Coding"));
    assert!(s.is_code_font("NanumGothicCoding"));
    assert!(!s.is_code_font("GulimChe"));
    assert!(!s.is_code_font("Calibri"));

    let screenplay = styles(&format!(
        "{}{}",
        r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr><w:rFonts w:ascii="Courier New"/></w:rPr></w:style>"#,
        paragraph_style("Action", "Action", mono),
    ));
    assert!(!screenplay.paragraph("Normal").code);
    assert!(!screenplay.paragraph("Action").code);
    assert!(!screenplay.is_code_font("courier new"));
    assert!(screenplay.is_code_font("Consolas"));
}

#[test]
fn the_document_default_font_counts_when_normal_sets_none() {
    let s = styles(
        r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Consolas"/></w:rPr></w:rPrDefault></w:docDefaults>
        <w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>"#,
    );
    assert!(!s.is_code_font("Consolas"));
    assert!(s.is_code_font("Menlo"));
}

#[test]
fn a_theme_font_hides_the_named_font() {
    let s = styles(&format!(
        "{}{}{}",
        character_style(
            "A",
            "A",
            r#"<w:rPr><w:rFonts w:asciiTheme="minorHAnsi" w:ascii="Courier New"/></w:rPr>"#
        ),
        character_style(
            "H",
            "H",
            r#"<w:rPr><w:rFonts w:hAnsiTheme="minorHAnsi" w:hAnsi="Courier New"/></w:rPr>"#
        ),
        character_style(
            "B",
            "B",
            r#"<w:rPr><w:rFonts w:hAnsiTheme="minorHAnsi" w:ascii="Consolas"/></w:rPr>"#
        ),
    ));
    assert!(!run(&s, "A").code);
    assert!(!run(&s, "H").code);
    assert!(run(&s, "B").code);
}

#[test]
fn underline_resolves_through_based_on_and_a_link_style_never_underlines() {
    let s = styles(
        r#"<w:style w:type="character" w:styleId="A"><w:rPr><w:u w:val="single"/></w:rPr></w:style>
        <w:style w:type="character" w:styleId="B"><w:basedOn w:val="A"/></w:style>
        <w:style w:type="character" w:styleId="C"><w:basedOn w:val="B"/><w:rPr><w:u w:val="none"/></w:rPr></w:style>
        <w:style w:type="character" w:styleId="Link1"><w:name w:val="Hyperlink"/><w:rPr><w:u w:val="single"/></w:rPr></w:style>
        <w:style w:type="character" w:styleId="Link2"><w:basedOn w:val="Link1"/><w:rPr><w:u w:val="single"/></w:rPr></w:style>"#,
    );
    assert!(run(&s, "A").underline);
    assert!(run(&s, "B").underline);
    assert!(!run(&s, "C").underline);
    assert!(!run(&s, "Link1").underline);
    assert!(!run(&s, "Link2").underline);
    assert!(s.is_link_style("Link2"));
    assert!(s.is_link_style("Hyperlink"));
    assert!(!s.is_link_style("A"));
}
