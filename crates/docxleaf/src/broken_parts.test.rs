use crate::ErrorKind;
use crate::fixture::W;
use crate::fixture::W15;
use crate::fixture::zip_deflated;
use crate::to_markdown;

const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const KIND: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const MAIN_REL: &str = r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>"#;

fn relationship(id: &str, kind: &str, target: &str) -> String {
    format!(r#"<Relationship Id="{id}" Type="{KIND}/{kind}" Target="{target}"/>"#)
}

fn link(id: &str, target: &str) -> String {
    relationship(id, "hyperlink", target).replace("/>", r#" TargetMode="External"/>"#)
}

fn start(root: &str) -> String {
    format!(r#"<{root} xmlns:w="{W}" xmlns:w15="{W15}">"#)
}

fn package(body: &str, document_rels: &str, parts: &[(&str, &str)]) -> Vec<u8> {
    let document = format!(
        r#"<w:document xmlns:w="{W}" xmlns:r="{KIND}"><w:body>{body}</w:body></w:document>"#
    );
    package_with(
        &document,
        &format!(r#"<Relationships xmlns="{RELS}">{MAIN_REL}</Relationships>"#),
        document_rels,
        parts,
    )
}

fn package_with(
    document: &str,
    package_rels: &str,
    document_rels: &str,
    parts: &[(&str, &str)],
) -> Vec<u8> {
    let types = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#;
    let mut entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", types.as_bytes()),
        ("_rels/.rels", package_rels.as_bytes()),
        ("word/document.xml", document.as_bytes()),
        ("word/_rels/document.xml.rels", document_rels.as_bytes()),
    ];
    for (name, xml) in parts {
        entries.push((name, xml.as_bytes()));
    }
    zip_deflated(&entries)
}

fn rels(inner: &str) -> String {
    format!(r#"<Relationships xmlns="{RELS}">{inner}</Relationships>"#)
}

fn styled_paragraph(style: &str, text: &str) -> String {
    format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#)
}

const HEADING: &str =
    r#"<w:style w:type="paragraph" w:styleId="H1"><w:name w:val="heading 1"/></w:style>"#;
const BOLD: &str = r#"<w:style w:type="character" w:styleId="B"><w:rPr><w:b/></w:rPr></w:style>"#;

#[test]
fn a_styles_part_cut_early_reads_as_absent() {
    let styles = format!("{}<w:st", start("w:styles"));
    let bytes = package(
        &styled_paragraph("H1", "Head"),
        &rels(&relationship("rId2", "styles", "styles.xml")),
        &[("word/styles.xml", &styles)],
    );

    assert_eq!(to_markdown(&bytes).unwrap(), "Head\n");
}

#[test]
fn a_styles_part_cut_late_keeps_the_styles_before_the_cut() {
    let styles = format!("{}{HEADING}{BOLD}<w:style w:type=\"para", start("w:styles"));
    let body = format!(
        r#"{}<w:p><w:r><w:rPr><w:rStyle w:val="B"/></w:rPr><w:t>bold</w:t></w:r></w:p>{}"#,
        styled_paragraph("H1", "Head"),
        styled_paragraph("Lost", "plain")
    );
    let bytes = package(
        &body,
        &rels(&relationship("rId2", "styles", "styles.xml")),
        &[("word/styles.xml", &styles)],
    );

    assert_eq!(
        to_markdown(&bytes).unwrap(),
        "# Head\n\n**bold**\n\nplain\n"
    );
}

#[test]
fn a_styles_part_cut_inside_a_style_loses_that_style() {
    let styles = format!("{}{BOLD}{HEADING_OPEN}", start("w:styles"));
    let bytes = package(
        &styled_paragraph("H1", "Head"),
        &rels(&relationship("rId2", "styles", "styles.xml")),
        &[("word/styles.xml", &styles)],
    );

    assert_eq!(to_markdown(&bytes).unwrap(), "Head\n");
}

const HEADING_OPEN: &str =
    r#"<w:style w:type="paragraph" w:styleId="H1"><w:name w:val="heading 1"/>"#;

#[test]
fn a_styles_part_in_a_foreign_namespace_reads_as_absent() {
    let styles = format!(r#"<w:styles xmlns:w="urn:other">{HEADING}</w:styles>"#);
    let bytes = package(
        &styled_paragraph("H1", "Head"),
        &rels(&relationship("rId2", "styles", "styles.xml")),
        &[("word/styles.xml", &styles)],
    );

    assert_eq!(to_markdown(&bytes).unwrap(), "Head\n");
}

#[test]
fn a_numbering_part_cut_or_absent_numbers_with_words_default_list() {
    let numbering = format!(
        "{}<w:abstractNum w:abstractNumId=\"0\"><w:lvl w:il",
        start("w:numbering")
    );
    let styles = format!(
        r#"{}<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr></w:style></w:styles>"#,
        start("w:styles")
    );
    let item = |text: &str, level: u8| {
        format!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
        )
    };
    let body = styled_paragraph("Heading1", "heading one")
        + &item("item one", 0)
        + &item("deeper", 1)
        + &item("item two", 0)
        + &styled_paragraph("Heading1", "heading two")
        + &item("item three", 0);
    let styles_rel = relationship("rId3", "styles", "styles.xml");
    let cut = package(
        &body,
        &rels(&(relationship("rId2", "numbering", "numbering.xml") + &styles_rel)),
        &[
            ("word/numbering.xml", &numbering),
            ("word/styles.xml", &styles),
        ],
    );
    let absent = package(&body, &rels(&styles_rel), &[("word/styles.xml", &styles)]);
    let expected = "# 1. heading one\n\n1. item one\n   1. deeper\n2. item two\n\n# 3. heading two\n\n4. item three\n";

    assert_eq!(to_markdown(&cut).unwrap(), expected);
    assert_eq!(to_markdown(&absent).unwrap(), expected);
}

#[test]
fn a_settings_part_cut_reads_as_absent() {
    let settings = format!("{}<w:evenAndOdd", start("w:settings"));
    let bytes = package(
        &styled_paragraph("Normal", "text"),
        &rels(&relationship("rId2", "settings", "settings.xml")),
        &[("word/settings.xml", &settings)],
    );

    assert_eq!(to_markdown(&bytes).unwrap(), "text\n");
}

#[test]
fn comment_parts_cut_early_leave_the_comment_out() {
    let comments = format!("{}<w:comment w:id=\"0\" w:auth", start("w:comments"));
    let extended = format!("{}<w15:commentEx w15:para", start("w15:commentsEx"));
    let body = r#"<w:p><w:commentRangeStart w:id="0"/><w:r><w:t>text</w:t></w:r><w:commentRangeEnd w:id="0"/><w:r><w:commentReference w:id="0"/></w:r></w:p>"#;
    let bytes = package(
        body,
        &rels(&format!(
            "{}{}",
            relationship("rId2", "comments", "comments.xml"),
            relationship("rId3", "commentsExtended", "commentsExtended.xml")
        )),
        &[
            ("word/comments.xml", &comments),
            ("word/commentsExtended.xml", &extended),
        ],
    );

    assert_eq!(to_markdown(&bytes).unwrap(), "text\n");
}

#[test]
fn a_header_part_cut_leaves_the_body_readable() {
    let header = format!("{}<w:p><w:r><w:t>hea", start("w:hdr"));
    let body = r#"<w:p><w:r><w:t>body</w:t></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="rId2"/></w:sectPr>"#;
    let bytes = package(
        body,
        &rels(&relationship("rId2", "header", "header1.xml")),
        &[("word/header1.xml", &header)],
    );

    assert_eq!(to_markdown(&bytes).unwrap(), "body\n");
}

#[test]
fn a_footnotes_part_cut_early_leaves_the_body_readable() {
    let notes = format!("{}<w:footnote w:id=\"1\"><w:p>", start("w:footnotes"));
    let body = r#"<w:p><w:r><w:t>body</w:t></w:r><w:r><w:footnoteReference w:id="1"/></w:r></w:p>"#;
    let bytes = package(
        body,
        &rels(&relationship("rId2", "footnotes", "footnotes.xml")),
        &[("word/footnotes.xml", &notes)],
    );

    assert_eq!(to_markdown(&bytes).unwrap(), "body\n");
}

fn two_links() -> &'static str {
    r#"<w:p><w:hyperlink r:id="rId2"><w:r><w:t>first</w:t></w:r></w:hyperlink><w:hyperlink r:id="rId3"><w:r><w:t>second</w:t></w:r></w:hyperlink></w:p>"#
}

#[test]
fn a_document_relationships_part_cut_midway_keeps_the_relationships_before_the_cut() {
    let cut = format!(
        r#"<Relationships xmlns="{RELS}">{}{}<Relationship Id="rId4" Ty"#,
        link("rId2", "https://a.example/"),
        link("rId3", "https://b.example/")
    );
    let bytes = package(two_links(), &cut, &[]);

    assert_eq!(
        to_markdown(&bytes).unwrap(),
        "[first](https://a.example/)[second](https://b.example/)\n"
    );

    let cut = format!(
        r#"<Relationships xmlns="{RELS}">{}<Relationship Id="rId3" Type="{KIND}/hyper"#,
        link("rId2", "https://a.example/"),
    );
    let bytes = package(two_links(), &cut, &[]);

    assert_eq!(
        to_markdown(&bytes).unwrap(),
        "[first](https://a.example/)second\n"
    );
}

#[test]
fn relationships_in_another_namespace_or_none_still_read() {
    let one = link("rId2", "https://a.example/");
    let three = link("rId3", "https://b.example/");
    let wrong = format!(r#"<Relationships xmlns="urn:other">{one}{three}</Relationships>"#);
    let none = format!("<Relationships>{one}{three}</Relationships>");
    let root_wrong = format!(
        r#"<r:Relationships xmlns:r="urn:other" xmlns="{RELS}">{one}{three}</r:Relationships>"#
    );
    let one_wrong = format!(
        r#"<Relationships xmlns="{RELS}">{one}{}</Relationships>"#,
        three.replace("<Relationship ", r#"<x:Relationship xmlns:x="urn:other" "#)
    );
    for document_rels in [wrong, none, root_wrong, one_wrong] {
        let bytes = package(two_links(), &document_rels, &[]);

        assert_eq!(
            to_markdown(&bytes).unwrap(),
            "[first](https://a.example/)[second](https://b.example/)\n"
        );
    }
}

#[test]
fn a_relationship_without_an_id_type_or_target_is_not_read() {
    let document_rels = format!(
        r#"<Relationships xmlns="{RELS}"><Relationship Type="{KIND}/hyperlink" Target="https://a.example/" TargetMode="External"/><Relationship Id="rId3" Type="{KIND}/hyperlink" TargetMode="External"/>{}</Relationships>"#,
        link("rId2", "https://b.example/")
    );
    let bytes = package(two_links(), &document_rels, &[]);

    assert_eq!(
        to_markdown(&bytes).unwrap(),
        "[first](https://b.example/)second\n"
    );
}

#[test]
fn a_package_relationships_part_cut_after_the_main_relationship_still_reads() {
    let cut = format!(r#"<Relationships xmlns="{RELS}">{MAIN_REL}<Relationship Id="rId2" Ty"#);
    let document = format!(
        r#"<w:document xmlns:w="{W}"><w:body><w:p><w:r><w:t>body</w:t></w:r></w:p></w:body></w:document>"#
    );
    let bytes = package_with(&document, &cut, &rels(""), &[]);

    assert_eq!(to_markdown(&bytes).unwrap(), "body\n");
}

#[test]
fn a_package_relationships_part_in_another_namespace_still_reads() {
    let wrong = format!(r#"<Relationships xmlns="urn:other">{MAIN_REL}</Relationships>"#);
    let document = format!(
        r#"<w:document xmlns:w="{W}"><w:body><w:p><w:r><w:t>body</w:t></w:r></w:p></w:body></w:document>"#
    );
    let bytes = package_with(&document, &wrong, &rels(""), &[]);

    assert_eq!(to_markdown(&bytes).unwrap(), "body\n");
}

#[test]
fn a_package_relationships_part_cut_before_the_main_relationship_is_a_missing_part() {
    let cut = format!(r#"<Relationships xmlns="{RELS}"><Relationship Id="rId1" Ty"#);
    let document = format!(r#"<w:document xmlns:w="{W}"><w:body/></w:document>"#);
    let bytes = package_with(&document, &cut, &rels(""), &[]);

    assert_eq!(
        to_markdown(&bytes).unwrap_err().kind(),
        ErrorKind::MissingPart
    );
}

#[test]
fn a_main_part_cut_is_still_an_error() {
    let document = format!(r#"<w:document xmlns:w="{W}"><w:body><w:p><w:r><w:t>cut"#);
    let bytes = package_with(
        &document,
        &format!(r#"<Relationships xmlns="{RELS}">{MAIN_REL}</Relationships>"#),
        &rels(""),
        &[],
    );

    assert_eq!(to_markdown(&bytes).unwrap_err().kind(), ErrorKind::BadXml);
}

#[test]
fn a_main_part_with_a_declared_entity_is_still_an_error() {
    let document = format!(
        r#"<!DOCTYPE d [<!ENTITY e "x">]><w:document xmlns:w="{W}"><w:body><w:p><w:r><w:t>&e;</w:t></w:r></w:p></w:body></w:document>"#
    );
    let bytes = package_with(
        &document,
        &format!(r#"<Relationships xmlns="{RELS}">{MAIN_REL}</Relationships>"#),
        &rels(""),
        &[],
    );

    assert_eq!(to_markdown(&bytes).unwrap_err().kind(), ErrorKind::BadXml);
}

#[test]
fn a_damaged_content_types_part_reads_as_absent() {
    let document = format!(
        r#"<w:document xmlns:w="{W}"><w:body><w:p><w:r><w:t>body</w:t></w:r></w:p></w:body></w:document>"#
    );
    let package_rels = format!(r#"<Relationships xmlns="{RELS}">{MAIN_REL}</Relationships>"#);
    let bytes = zip_deflated(&[
        ("[Content_Types].xml", b"<Types><Defa"),
        ("_rels/.rels", package_rels.as_bytes()),
        ("word/document.xml", document.as_bytes()),
    ]);

    assert_eq!(to_markdown(&bytes).unwrap(), "body\n");
}

#[test]
fn many_references_to_one_damaged_header_read_it_once() {
    let sections = 60;
    let reference = r#"<w:sectPr><w:headerReference w:type="default" r:id="rId2"/></w:sectPr>"#;
    let body: String = (0..sections)
        .map(|index| format!("<w:p><w:pPr>{reference}</w:pPr><w:r><w:t>s{index}</w:t></w:r></w:p>"))
        .collect();
    let header = format!(
        "{}<w:p><w:r><w:t>text</w:t></w:r></w:p><w:p><<",
        start("w:hdr")
    );
    let bytes = package(
        &format!("{body}{reference}"),
        &rels(&relationship("rId2", "header", "header1.xml")),
        &[("word/header1.xml", &header)],
    );
    let baseline = package(
        &format!("{body}{reference}"),
        &rels(&relationship("rId2", "header", "header1.xml")),
        &[],
    );

    crate::zip::ENTRY_READS.with(|reads| reads.set(0));
    let text = to_markdown(&baseline).unwrap();
    let without = crate::zip::ENTRY_READS.with(std::cell::Cell::get);
    crate::zip::ENTRY_READS.with(|reads| reads.set(0));
    assert_eq!(to_markdown(&bytes).unwrap(), text);
    let with = crate::zip::ENTRY_READS.with(std::cell::Cell::get);

    assert_eq!(with, without + 1);
}

#[test]
fn a_footer_named_first_as_a_header_still_reads_as_a_footer() {
    let header = r#"<w:sectPr><w:headerReference w:type="default" r:id="rIdH"/></w:sectPr>"#;
    let footer = r#"<w:sectPr><w:footerReference w:type="default" r:id="rIdF"/></w:sectPr>"#;
    let body = format!(
        "<w:p><w:pPr>{header}</w:pPr><w:r><w:t>one</w:t></w:r></w:p><w:p><w:r><w:t>two</w:t></w:r></w:p>{footer}"
    );
    let relationships = format!(
        "{}{}",
        relationship("rIdH", "header", "f.xml"),
        relationship("rIdF", "footer", "f.xml")
    );
    let part = format!(
        "{}<w:p><w:r><w:t>FooterText</w:t></w:r></w:p></w:ftr>",
        start("w:ftr")
    );
    let bytes = package(&body, &rels(&relationships), &[("word/f.xml", &part)]);

    assert!(to_markdown(&bytes).unwrap().contains("FooterText"));
}
