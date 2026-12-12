use crate::fixture::docx;
use crate::fixture::docx_with;
use crate::fixture::read;

fn markdown(body: &str) -> String {
    read(&docx(body))
        .unwrap()
        .to_markdown(crate::options::RenderFlags::default())
        .text
}

fn markdown_with(body: &str, parts: &[(&str, &str)]) -> String {
    read(&docx_with(body, parts))
        .unwrap()
        .to_markdown(crate::options::RenderFlags::default())
        .text
}

fn run(properties: &str, text: &str) -> String {
    format!(r#"<w:r><w:rPr>{properties}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

const STYLES: &str = r#"<w:style w:type="character" w:styleId="Marked"><w:name w:val="Marked"/><w:rPr><w:u w:val="double"/><w:highlight w:val="yellow"/><w:vertAlign w:val="superscript"/></w:rPr></w:style>"#;

fn over_style(properties: &str) -> String {
    let body = format!(
        "<w:p>{}</w:p>",
        run(&format!(r#"<w:rStyle w:val="Marked"/>{properties}"#), "x")
    );
    markdown_with(&body, &[("styles", STYLES)])
}

#[test]
fn an_underline_value_outside_the_enumeration_is_ignored() {
    for value in [
        r#"<w:u/>"#,
        r#"<w:u w:val=""/>"#,
        r#"<w:u w:val="bogus"/>"#,
        r#"<w:u w:val="Single"/>"#,
        r#"<w:u w:val="NONE"/>"#,
        r#"<w:u w:val="True"/>"#,
        r#"<w:u w:val="yes"/>"#,
        r#"<w:u w:color="FF0000"/>"#,
    ] {
        assert_eq!(over_style(value), "<u><sup>x</sup></u>\n", "{value}");
    }
}

#[test]
fn an_underline_with_an_on_off_word_is_none() {
    for word in ["true", "false", "1", "0", "on", "off", "none"] {
        let value = format!(r#"<w:u w:val="{word}"/>"#);

        assert_eq!(over_style(&value), "<sup>x</sup>\n", "{word}");
    }
}

#[test]
fn an_underline_without_a_style_needs_a_valid_value() {
    let body = format!(
        "<w:p>{}{}{}</w:p>",
        run(r#"<w:u w:val="single"/>"#, "a "),
        run(r#"<w:u w:val="SINGLE"/>"#, "b "),
        run(r#"<w:u w:val="true"/>"#, "c"),
    );

    assert_eq!(markdown(&body), "<u>a</u> b c\n");
}

#[test]
fn a_highlight_value_outside_the_enumeration_is_ignored() {
    let body = format!(
        "<w:p>{}{}{}</w:p>",
        run(r#"<w:highlight w:val="darkGray"/>"#, "a "),
        run(r#"<w:highlight w:val="YELLOW"/>"#, "b "),
        run(r#"<w:highlight w:val="bogus"/>"#, "c"),
    );

    assert_eq!(markdown(&body), "<mark>a</mark> b c\n");
}

#[test]
fn a_character_style_highlight_is_not_read_and_a_direct_one_is() {
    assert_eq!(over_style(r#"<w:u w:val="none"/>"#), "<sup>x</sup>\n");
    assert_eq!(
        over_style(r#"<w:highlight w:val="green"/>"#),
        "<u><mark><sup>x</sup></mark></u>\n"
    );
}

#[test]
fn a_vertical_alignment_outside_the_enumeration_is_ignored() {
    for value in [
        r#"<w:vertAlign/>"#,
        r#"<w:vertAlign w:val="Superscript"/>"#,
        r#"<w:vertAlign w:val="bogus"/>"#,
    ] {
        assert_eq!(over_style(value), "<u><sup>x</sup></u>\n", "{value}");
    }
    assert_eq!(
        over_style(r#"<w:vertAlign w:val="baseline"/>"#),
        "<u>x</u>\n"
    );
    assert_eq!(
        over_style(r#"<w:vertAlign w:val="subscript"/>"#),
        "<u><sub>x</sub></u>\n"
    );
}

#[test]
fn a_break_in_a_text_element_breaks_at_its_position() {
    let body = r#"<w:p><w:r><w:t>before<w:br/>after</w:t></w:r></w:p>"#;

    assert_eq!(markdown(body), "before\\\nafter\n");
}

#[test]
fn a_break_in_a_nested_text_element_keeps_the_text_around_it() {
    let body = r#"<w:p><w:r><w:t><w:t>one</w:t><w:br/><w:t>two</w:t></w:t></w:r></w:p>"#;

    assert_eq!(markdown(body), "one\\\ntwo\n");
}

#[test]
fn an_instruction_outside_a_field_is_text_with_its_breaks() {
    let body = r#"<w:p><w:r><w:instrText xml:space="preserve">line one<w:br/>line two</w:instrText></w:r></w:p>"#;

    assert_eq!(markdown(body), "line one\\\nline two\n");
}

#[test]
fn an_instruction_inside_a_field_stays_hidden() {
    let body = r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>QUOTE "a<w:br/>b"</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>result</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#;

    assert_eq!(markdown(body), "result\n");
}

#[test]
fn a_break_directly_in_the_body_leads_the_next_paragraph() {
    let body = r#"<w:p><w:r><w:t>one</w:t></w:r></w:p><w:br w:type="page"/><w:p><w:r><w:t>two</w:t></w:r></w:p>"#;

    assert_eq!(
        markdown(body),
        "<!-- page 1 -->\n\none\n\n<!-- page 2 -->\n\ntwo\n"
    );
}

#[test]
fn a_break_directly_in_a_cell_does_not_lead_a_paragraph_outside_it() {
    let body = r#"<w:tbl><w:tr><w:tc><w:br w:type="page"/></w:tc></w:tr></w:tbl><w:p><w:r><w:t>after</w:t></w:r></w:p>"#;

    assert!(!markdown(body).contains("page 2"));
}

const HIDING_STYLES: &str = r#"<w:docDefaults><w:rPrDefault><w:rPr/></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:styleId="PV"><w:name w:val="PV"/><w:rPr><w:vanish/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="PVChild"><w:name w:val="PVChild"/><w:basedOn w:val="PV"/><w:rPr><w:vanish/></w:rPr></w:style><w:style w:type="character" w:styleId="CV"><w:name w:val="CV"/><w:rPr><w:vanish/></w:rPr></w:style><w:style w:type="character" w:styleId="CD"><w:name w:val="CD"/><w:rPr><w:dstrike/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="PD"><w:name w:val="PD"/><w:rPr><w:dstrike/></w:rPr></w:style><w:style w:type="table" w:styleId="TV"><w:name w:val="TV"/><w:rPr><w:vanish/></w:rPr></w:style>"#;

fn styled_paragraph(paragraph_style: &str, run_properties: &str, text: &str) -> String {
    let style = if paragraph_style.is_empty() {
        String::new()
    } else {
        format!(r#"<w:pPr><w:pStyle w:val="{paragraph_style}"/></w:pPr>"#)
    };
    format!(
        "<w:p>{style}{}{}{}</w:p>",
        run(r#"<w:vanish w:val="0"/>"#, "["),
        run(run_properties, text),
        run(r#"<w:vanish w:val="0"/>"#, "]")
    )
}

fn hiding(body: &str) -> String {
    markdown_with(body, &[("styles", HIDING_STYLES)])
}

#[test]
fn vanish_from_a_style_hides_the_run() {
    let body = styled_paragraph("", r#"<w:rStyle w:val="CV"/>"#, "char")
        + &styled_paragraph("PV", "", "para")
        + &styled_paragraph("PVChild", "", "chain");
    assert_eq!(hiding(&body), "\\[\\]\n\n\\[\\]\n\n\\[\\]\n");
}

#[test]
fn vanish_in_two_style_levels_cancels_out() {
    let body = styled_paragraph("PV", r#"<w:rStyle w:val="CV"/>"#, "both");
    assert_eq!(hiding(&body), "\\[both\\]\n");
}

#[test]
fn direct_vanish_sets_the_run_outright() {
    let body = styled_paragraph("PV", r#"<w:vanish w:val="0"/>"#, "shown")
        + &styled_paragraph("", "<w:vanish/>", "hidden");
    assert_eq!(hiding(&body), "\\[shown\\]\n\n\\[\\]\n");
}

#[test]
fn vanish_on_in_the_defaults_is_not_switched_off_by_styles() {
    let styles = HIDING_STYLES.replace(
        "<w:rPrDefault><w:rPr/></w:rPrDefault>",
        "<w:rPrDefault><w:rPr><w:vanish/></w:rPr></w:rPrDefault>",
    );
    let body = styled_paragraph("PV", r#"<w:rStyle w:val="CV"/>"#, "styles")
        + &styled_paragraph("", r#"<w:vanish w:val="0"/>"#, "direct");
    assert_eq!(
        markdown_with(&body, &[("styles", &styles)]),
        "\\[\\]\n\n\\[direct\\]\n"
    );
}

#[test]
fn a_table_style_is_a_toggle_level_of_its_own() {
    let table = |paragraph: &str| {
        format!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="TV"/></w:tblPr><w:tr><w:tc>{paragraph}</w:tc></w:tr></w:tbl>"#
        )
    };
    let body =
        table(&styled_paragraph("", "", "table")) + &table(&styled_paragraph("PV", "", "both"));
    assert_eq!(
        hiding(&body),
        "| \\[\\] |\n| --- |\n\n| \\[both\\] |\n| --- |\n"
    );
}

#[test]
fn double_strike_is_not_a_toggle() {
    let body = styled_paragraph("PD", r#"<w:rStyle w:val="CD"/>"#, "both")
        + &styled_paragraph("", r#"<w:rStyle w:val="CD"/><w:dstrike w:val="0"/>"#, "off");
    assert_eq!(hiding(&body), "~~\\[both\\]~~\n\n\\[off\\]\n");
}

#[test]
fn a_table_without_a_style_takes_the_default_table_style() {
    let styles = HIDING_STYLES.replace(
        r#"<w:style w:type="table" w:styleId="TV">"#,
        r#"<w:style w:type="table" w:default="1" w:styleId="TV">"#,
    );
    let body = format!(
        "<w:tbl><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>",
        styled_paragraph("", "", "cell")
    );
    assert_eq!(
        markdown_with(&body, &[("styles", &styles)]),
        "| \\[\\] |\n| --- |\n"
    );
}

#[test]
fn a_nested_table_takes_only_its_own_style() {
    let body = format!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="TV"/></w:tblPr><w:tr><w:tc>{}<w:tbl><w:tr><w:tc>{}</w:tc></w:tr></w:tbl></w:tc></w:tr></w:tbl>"#,
        styled_paragraph("", "", "outer"),
        styled_paragraph("", "", "inner")
    );
    assert!(hiding(&body).contains("\\[inner\\]"));
    assert!(!hiding(&body).contains("outer"));
}

#[test]
fn many_deep_table_styles_resolve_once_each() {
    let base: String = (0..64)
        .map(|index| {
            format!(
                r#"<w:style w:type="table" w:styleId="B{index}"><w:basedOn w:val="B{}"/><w:rPr><w:b/></w:rPr></w:style>"#,
                index + 1
            )
        })
        .collect();
    let tables = 4000;
    let own: String = (0..tables)
        .map(|index| {
            format!(
                r#"<w:style w:type="table" w:styleId="T{index}"><w:basedOn w:val="B0"/></w:style>"#
            )
        })
        .collect();
    let body: String = (0..tables)
        .map(|index| {
            format!(
                r#"<w:tbl><w:tblPr><w:tblStyle w:val="T{index}"/></w:tblPr><w:tr><w:tc><w:p><w:r><w:t>x</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
            )
        })
        .collect();
    let text = markdown_with(&body, &[("styles", &(base + &own))]);
    assert_eq!(text.matches("**x**").count(), tables);
}
