use crate::ErrorKind;
use crate::Options;
use crate::fixture::W;
use crate::fixture::W14;
use crate::fixture::zip_deflated;
use crate::to_markdown;
use crate::to_markdown_with;

const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const KIND: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

fn namespaces() -> String {
    format!(r#"xmlns:w="{W}" xmlns:r="{KIND}" xmlns:mc="{MC}" xmlns:w14="{W14}""#)
}

fn package(main: &str, headers: &[(&str, &str)]) -> Vec<u8> {
    let types = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#;
    let package_rels = format!(
        r#"<Relationships xmlns="{RELS}"><Relationship Id="rId1" Type="{KIND}/officeDocument" Target="word/document.xml"/></Relationships>"#
    );
    let mut relationships = String::new();
    let mut parts: Vec<(String, String)> = Vec::new();
    for (id, text) in headers {
        relationships.push_str(&format!(
            r#"<Relationship Id="{id}" Type="{KIND}/header" Target="{id}.xml"/>"#
        ));
        parts.push((
            format!("word/{id}.xml"),
            format!(r#"<w:hdr xmlns:w="{W}"><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:hdr>"#),
        ));
    }
    let document_rels = format!(r#"<Relationships xmlns="{RELS}">{relationships}</Relationships>"#);
    let mut entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", types.as_bytes()),
        ("_rels/.rels", package_rels.as_bytes()),
        ("word/document.xml", main.as_bytes()),
        ("word/_rels/document.xml.rels", document_rels.as_bytes()),
    ];
    for (name, xml) in &parts {
        entries.push((name, xml.as_bytes()));
    }
    zip_deflated(&entries)
}

fn read(main: &str) -> Result<String, ErrorKind> {
    to_markdown(&package(main, &[])).map_err(|error| error.kind())
}

fn para(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

fn document(inner: &str) -> String {
    format!("<w:document><w:body>{inner}</w:body></w:document>")
}

fn standalone(inner: &str) -> String {
    root("w:document", &format!("<w:body>{inner}</w:body>"))
}

fn alternate(choice: &str, fallback: &str) -> String {
    format!(
        r#"<mc:AlternateContent {}><mc:Choice Requires="w14">{choice}</mc:Choice><mc:Fallback>{fallback}</mc:Fallback></mc:AlternateContent>"#,
        namespaces()
    )
}

fn root(name: &str, inner: &str) -> String {
    format!(r#"<{name} {}>{inner}</{name}>"#, namespaces())
}

#[test]
fn an_alternate_content_root_reads_the_choice_it_understands() {
    let main = alternate(&document(&para("choice")), &document(&para("fallback")));

    assert_eq!(read(&main).unwrap(), "choice\n");
}

#[test]
fn an_alternate_content_root_reads_the_fallback_when_no_choice_is_understood() {
    let main = alternate(&document(&para("choice")), &document(&para("fallback")))
        .replace(r#"Requires="w14""#, r#"Requires="zz""#);

    assert_eq!(read(&main).unwrap(), "fallback\n");
}

#[test]
fn an_alternate_content_root_with_nothing_to_read_is_an_empty_document() {
    let main = format!(
        r#"<mc:AlternateContent {}><mc:Choice Requires="zz">{}</mc:Choice></mc:AlternateContent>"#,
        namespaces(),
        document(&para("choice"))
    );

    assert_eq!(read(&main).unwrap(), "");
}

#[test]
fn an_alternate_content_root_with_an_empty_branch_does_not_fall_through() {
    let main = alternate("", &document(&para("fallback")));

    assert_eq!(read(&main).unwrap(), "");
}

#[test]
fn the_documents_of_one_branch_are_joined_in_order() {
    let main = alternate(
        &format!("{}{}", document(&para("first")), document(&para("second"))),
        "",
    );

    assert_eq!(read(&main).unwrap(), "first\n\nsecond\n");
}

#[test]
fn a_story_root_in_a_branch_is_skipped_beside_a_document() {
    let main = alternate(
        &format!(
            "<w:hdr>{}</w:hdr>{}",
            para("header"),
            document(&para("body"))
        ),
        "",
    );

    assert_eq!(read(&main).unwrap(), "body\n");
}

#[test]
fn a_branch_may_hold_a_bare_body_paragraph_or_control() {
    let sdt =
        "<w:sdt><w:sdtContent><w:p><w:r><w:t>control</w:t></w:r></w:p></w:sdtContent></w:sdt>";

    assert_eq!(
        read(&alternate(
            &format!("<w:body>{}</w:body>", para("body")),
            ""
        ))
        .unwrap(),
        "body\n"
    );
    assert_eq!(
        read(&alternate(&para("paragraph"), "")).unwrap(),
        "paragraph\n"
    );
    assert_eq!(read(&alternate(sdt, "")).unwrap(), "control\n");
}

#[test]
fn an_unknown_root_in_the_main_namespace_reads_what_it_holds_in_order() {
    let table = "<w:tbl><w:tr><w:tc><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl>";
    let main = root(
        "w:madeUp",
        &format!("{}{table}{}", para("before"), para("after")),
    );

    assert_eq!(
        read(&main).unwrap(),
        "before\n\n| cell |\n| --- |\n\nafter\n"
    );
}

#[test]
fn an_unknown_root_reads_through_further_unknown_elements() {
    let main = root(
        "w:madeUp",
        &format!("<w:other><w:deeper>{}</w:deeper></w:other>", para("nested")),
    );

    assert_eq!(read(&main).unwrap(), "nested\n");
}

#[test]
fn an_empty_unknown_root_is_an_empty_document() {
    assert_eq!(read(&root("w:madeUp", "")).unwrap(), "");
}

#[test]
fn an_unknown_root_holding_a_body_reads_that_body() {
    let main = root("w:madeUp", &format!("<w:body>{}</w:body>", para("body")));

    assert_eq!(read(&main).unwrap(), "body\n");
}

#[test]
fn a_section_directly_in_an_unknown_root_is_not_read_but_one_in_its_body_is() {
    let header = r#"<w:headerReference w:type="default" r:id="header1"/>"#;
    let section = format!("<w:sectPr>{header}</w:sectPr>");
    let loose = root("w:madeUp", &format!("{}{section}", para("text")));
    let held = root(
        "w:madeUp",
        &format!("<w:body>{}{section}</w:body>", para("text")),
    );

    let read_with = |main: &str| to_markdown(&package(main, &[("header1", "HEADER")])).unwrap();

    assert!(!read_with(&loose).contains("HEADER"));
    assert!(read_with(&held).contains("HEADER"));
}

#[test]
fn a_header_footer_or_styles_root_is_an_empty_document() {
    for name in ["w:hdr", "w:ftr", "w:styles"] {
        assert_eq!(read(&root(name, &para("words"))).unwrap(), "", "{name}");
    }
}

#[test]
fn a_notes_or_comments_root_is_refused() {
    for name in ["w:footnotes", "w:endnotes", "w:comments"] {
        assert_eq!(
            read(&root(name, &para("words"))).unwrap_err(),
            ErrorKind::MissingPart,
            "{name}"
        );
    }
}

#[test]
fn an_unknown_root_holding_something_that_cannot_stand_in_a_body_is_refused() {
    for inner in [
        "<w:r><w:t>run</w:t></w:r>".to_string(),
        document(&para("inner")),
        "<w:tc><w:p/></w:tc>".to_string(),
        "<w:txbxContent><w:p/></w:txbxContent>".to_string(),
    ] {
        assert_eq!(
            read(&root("w:madeUp", &inner)).unwrap_err(),
            ErrorKind::MissingPart,
            "{inner}"
        );
    }
}

#[test]
fn a_root_outside_the_main_namespace_is_refused_unless_it_is_ignorable() {
    let foreign = |attributes: &str| {
        format!(
            r#"<z:madeUp xmlns:z="urn:other" {} {attributes}>{}</z:madeUp>"#,
            namespaces(),
            para("words")
        )
    };

    assert_eq!(read(&foreign("")).unwrap_err(), ErrorKind::MissingPart);
    assert_eq!(read(&foreign(r#"mc:Ignorable="z""#)).unwrap(), "");
    assert_eq!(
        read(&foreign(r#"mc:Ignorable="y""#)).unwrap_err(),
        ErrorKind::MissingPart
    );
    assert_eq!(
        read(&format!("<madeUp>{}</madeUp>", para("words"))).unwrap_err(),
        ErrorKind::MissingPart
    );
}

#[test]
fn a_document_without_a_body_is_refused() {
    assert_eq!(
        read(&root("w:document", &root("w:document", &para("inner")))).unwrap_err(),
        ErrorKind::MissingPart
    );
}

#[test]
fn a_body_inside_a_body_is_read_through_in_place() {
    let main = standalone(&format!(
        "{}<w:body>{}</w:body>{}",
        para("before"),
        para("inner"),
        para("after")
    ));

    assert_eq!(read(&main).unwrap(), "before\n\ninner\n\nafter\n");
}

#[test]
fn a_body_nested_several_levels_deep_is_read_in_order() {
    let main = standalone(&format!(
        "{}<w:body>{}<w:body>{}</w:body></w:body>",
        para("outer"),
        para("middle"),
        para("inner")
    ));

    assert_eq!(read(&main).unwrap(), "outer\n\nmiddle\n\ninner\n");
}

#[test]
fn the_first_section_of_nested_bodies_stands() {
    let section = |id: &str| {
        format!(r#"<w:sectPr><w:headerReference w:type="default" r:id="{id}"/></w:sectPr>"#)
    };
    let main = standalone(&format!(
        "{}<w:body>{}{}</w:body>{}",
        para("before"),
        para("inner"),
        section("header1"),
        section("header2")
    ));

    let text = to_markdown(&package(
        &main,
        &[("header1", "INNER HEADER"), ("header2", "OUTER HEADER")],
    ))
    .unwrap();

    assert!(text.contains("INNER HEADER"));
    assert!(!text.contains("OUTER HEADER"));
}

#[test]
fn the_first_of_two_sections_at_the_end_of_a_body_stands() {
    let section = |id: &str| {
        format!(r#"<w:sectPr><w:headerReference w:type="default" r:id="{id}"/></w:sectPr>"#)
    };
    let main = standalone(&format!(
        "{}{}{}",
        para("text"),
        section("header1"),
        section("header2")
    ));

    let text = to_markdown(&package(
        &main,
        &[("header1", "FIRST HEADER"), ("header2", "SECOND HEADER")],
    ))
    .unwrap();

    assert!(text.contains("FIRST HEADER"));
    assert!(!text.contains("SECOND HEADER"));
}

#[test]
fn a_document_beside_a_body_is_not_read() {
    let main = root(
        "w:document",
        &format!(
            "<w:body>{}</w:body><w:document><w:body>{}</w:body></w:document>",
            para("outer"),
            para("inner")
        ),
    );

    assert_eq!(read(&main).unwrap(), "outer\n");
}

#[test]
fn a_root_nested_past_the_depth_limit_fails_instead_of_overflowing() {
    let depth = Options::default().limits.max_depth + 10;
    let open = "<w:a>".repeat(depth);
    let close = "</w:a>".repeat(depth);
    let main = root("w:madeUp", &format!("{open}{}{close}", para("deep")));

    let error = to_markdown_with(&package(&main, &[]), &Options::default()).unwrap_err();

    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
}

#[test]
fn unknown_wrappers_nested_within_the_depth_limit_are_read() {
    let depth = Options::default().limits.max_depth - 10;
    let open = "<w:a>".repeat(depth);
    let close = "</w:a>".repeat(depth);
    let main = root("w:madeUp", &format!("{open}{}{close}", para("deep")));

    assert_eq!(read(&main).unwrap(), "deep\n");
}
