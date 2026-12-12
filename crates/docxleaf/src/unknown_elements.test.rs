use crate::fixture::docx;
use crate::fixture::docx_with;
use crate::fixture::read;

const MADE: &str = "w:madeUp";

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

fn run(text: &str) -> String {
    format!("<w:r><w:t>{text}</w:t></w:r>")
}

fn para(inner: &str) -> String {
    format!("<w:p>{inner}</w:p>")
}

fn held(inner: &str) -> String {
    format!("<{MADE}>{inner}</{MADE}>")
}

#[test]
fn an_unknown_element_in_a_paragraph_reads_as_if_its_tags_were_absent() {
    let body = para(&format!("{}{}", run("a"), held(&run("b"))));

    assert_eq!(markdown(&body), "ab\n");
}

#[test]
fn unknown_elements_nest_to_any_depth() {
    let body = para(&held(&held(&held(&run("deep")))));

    assert_eq!(markdown(&body), "deep\n");
}

#[test]
fn an_unknown_element_reads_through_in_the_body() {
    assert_eq!(markdown(&held(&para(&run("body")))), "body\n");
}

#[test]
fn an_unknown_element_reads_through_in_a_run() {
    let body = para(&format!("<w:r>{}</w:r>", held("<w:t>in run</w:t>")));

    assert_eq!(markdown(&body), "in run\n");
}

#[test]
fn an_unknown_element_reads_through_in_a_table_at_each_level() {
    let cell = format!("<w:tc>{}</w:tc>", held(&para(&run("cell"))));
    let row = format!("<w:tr>{}</w:tr>", held(&cell));
    let body = format!("<w:tbl>{}</w:tbl>", held(&row));

    assert!(markdown(&body).contains("cell"));
}

#[test]
fn an_unknown_element_reads_through_in_links_controls_and_tracked_changes() {
    for host in [
        "w:hyperlink",
        "w:ins",
        "w:moveTo",
        "w:smartTag",
        "w:customXml",
        "w:fldSimple",
        "w:dir",
        "w:bdo",
    ] {
        let body = para(&format!("<{host}>{}</{host}>", held(&run("kept"))));

        assert!(markdown(&body).contains("kept"), "{host}");
    }
}

#[test]
fn an_unknown_element_reads_through_in_a_content_control() {
    let body = format!(
        "<w:sdt><w:sdtContent>{}</w:sdtContent></w:sdt>",
        held(&para(&run("control")))
    );

    assert_eq!(markdown(&body), "control\n");
}

#[test]
fn an_unknown_element_reads_through_in_a_header() {
    let header = held(&para(&run("HIDDEN")));
    let body = r#"<w:p><w:r><w:t>text</w:t></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="rId-header1"/></w:sectPr>"#;

    assert!(markdown_with(body, &[("header1", &header)]).contains("HIDDEN"));
}

#[test]
fn an_unknown_element_reads_through_in_a_comment_and_a_note() {
    let comments = format!(
        r#"<w:comment w:id="0" w:author="a">{}</w:comment>"#,
        held(&para(&run("COMMENTED")))
    );
    let footnotes = format!(
        r#"<w:footnote w:id="1">{}</w:footnote>"#,
        held(&para(&run("NOTED")))
    );
    let body = r#"<w:p><w:commentRangeStart w:id="0"/><w:r><w:t>x</w:t></w:r><w:commentRangeEnd w:id="0"/><w:r><w:commentReference w:id="0"/></w:r><w:r><w:footnoteReference w:id="1"/></w:r></w:p>"#;
    let text = markdown_with(body, &[("comments", &comments), ("footnotes", &footnotes)]);

    assert!(text.contains("COMMENTED"));
    assert!(text.contains("NOTED"));
}

#[test]
fn an_unknown_element_in_a_property_container_is_not_read_through() {
    let body = para(&format!(
        "<w:pPr><w:pStyle w:val=\"Heading1\"/>{}</w:pPr>{}",
        held("<w:jc w:val=\"center\"/>"),
        run("x")
    ));

    assert_eq!(markdown(&body), "x\n");
}

#[test]
fn an_unknown_element_in_run_properties_holds_nothing_that_reads() {
    let body = para(&format!(
        "<w:r><w:rPr>{}</w:rPr><w:t>plain</w:t></w:r>",
        held("<w:b/>")
    ));

    assert_eq!(markdown(&body), "plain\n");
}

#[test]
fn text_directly_in_an_unknown_element_is_dropped() {
    let body = para(&format!("{}{}", run("a"), held("lost")));

    assert_eq!(markdown(&body), "a\n");
}

#[test]
fn a_known_element_where_it_cannot_stand_is_not_unknown() {
    let body = para(&format!("{}<w:tc>{}</w:tc>", run("a"), para(&run("lost"))));

    assert_eq!(markdown(&body), "a\n");
}

#[test]
fn a_run_in_an_unknown_element_of_the_paragraph_properties_leads_the_paragraph() {
    let body = para(&format!(
        "<w:pPr>{}</w:pPr>{}",
        held(&format!(
            "<w:jc w:val=\"center\"/>{}{}",
            run("one "),
            run("two ")
        )),
        run("TARGET")
    ));

    assert_eq!(markdown(&body), "one two TARGET\n");
}

#[test]
fn a_run_in_an_unknown_element_under_a_property_change_leads_the_paragraph() {
    let body = para(&format!(
        "<w:pPr><w:pPrChange w:id=\"1\"><w:pPr>{}</w:pPr></w:pPrChange></w:pPr>{}",
        held(&run("HIDDEN ")),
        run("TARGET")
    ));

    assert_eq!(markdown(&body), "HIDDEN TARGET\n");
}

#[test]
fn a_run_in_an_unknown_element_of_a_paragraph_section_leads_it_and_drops_the_section() {
    let body = format!(
        "{}{}",
        para(&format!(
            "<w:pPr><w:sectPr>{}</w:sectPr></w:pPr>{}",
            held(&run("HIDDEN ")),
            run("TARGET")
        )),
        para(&run("after"))
    );

    assert_eq!(markdown(&body), "HIDDEN TARGET\n\nafter\n");
}

#[test]
fn a_run_in_an_unknown_element_nested_in_the_properties_stays_out() {
    let body = para(&format!(
        "<w:pPr>{}</w:pPr>{}",
        held(&held(&run("HIDDEN "))),
        run("TARGET")
    ));

    assert_eq!(markdown(&body), "TARGET\n");
}

#[test]
fn a_break_held_in_a_paragraph_reads_as_a_break() {
    let body = para(&format!("{}{}{}", run("a"), held("<w:br/>"), run("b")));

    assert_eq!(markdown(&body), "a\\\nb\n");
}

#[test]
fn a_paragraph_held_in_a_paragraph_joins_it_and_ends_it() {
    let body = para(&format!("{}{}", run("a"), held(&para(&run("b")))));

    assert_eq!(markdown(&body), "ab\n");
}

#[test]
fn further_held_paragraphs_stand_alone() {
    let body = para(&format!(
        "{}{}",
        run("a"),
        held(&format!("{}{}", para(&run("b")), para(&run("c"))))
    ));

    assert_eq!(markdown(&body), "ab\n\nc\n");
}

#[test]
fn a_paragraph_held_in_a_link_keeps_its_words() {
    let body = para(&format!(
        "<w:hyperlink w:anchor=\"x\">{}{}</w:hyperlink>",
        run("a"),
        held(&para(&run("b")))
    ));

    let text = markdown(&body);
    assert!(text.contains('a') && text.contains('b'));
}

#[test]
fn a_text_element_reads_its_own_text_and_nested_text_elements() {
    let body = para("<w:r><w:t>one <w:t>two </w:t>three</w:t></w:r>");

    assert_eq!(markdown(&body), "one two three\n");
}

#[test]
fn any_other_element_in_a_text_element_reads_as_nothing() {
    let body = para(&format!(
        "<w:r><w:t>a{}b<x:y xmlns:x=\"urn:x\">foreign</x:y>c</w:t></w:r>",
        held("lost")
    ));

    assert_eq!(markdown(&body), "abc\n");
}

#[test]
fn an_element_of_a_table_row_that_is_not_hosted_stays_unread() {
    let body = format!(
        "<w:tbl><w:tblPr>{}</w:tblPr><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>",
        held(&run("lost")),
        para(&run("cell"))
    );

    assert!(!markdown(&body).contains("lost"));
}

#[test]
fn an_unknown_element_in_a_foreign_element_is_not_read_through() {
    let body = para(&format!(
        "{}<x:y xmlns:x=\"urn:x\">{}</x:y>",
        run("a"),
        held(&run("lost"))
    ));

    assert_eq!(markdown(&body), "a\n");
}

#[test]
fn unknown_elements_nested_to_the_depth_limit_do_not_overflow() {
    let mut inner = run("deep");
    for _ in 0..200 {
        inner = held(&inner);
    }

    assert_eq!(markdown(&para(&inner)), "deep\n");
}

#[test]
fn an_unknown_element_reads_through_in_a_text_box() {
    let body = para(&format!(
        r#"<w:r><w:pict><v:shape xmlns:v="urn:schemas-microsoft-com:vml"><v:textbox><w:txbxContent>{}</w:txbxContent></v:textbox></v:shape></w:pict></w:r>"#,
        held(&para(&run("boxed")))
    ));

    assert!(markdown(&body).contains("boxed"));
}

#[test]
fn an_unknown_element_reads_through_in_ruby_text_and_base() {
    let body = para(&format!(
        "<w:r><w:ruby><w:rt>{}</w:rt><w:rubyBase>{}</w:rubyBase></w:ruby></w:r>",
        held(&run("reading")),
        held(&run("base"))
    ));

    let text = markdown(&body);

    assert!(text.contains("reading") && text.contains("base"), "{text}");
}
