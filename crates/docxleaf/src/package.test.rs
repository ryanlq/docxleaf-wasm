use super::*;
use crate::fixture;

const RELS_OPEN: &str =
    r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#;
const RELS_TYPE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn open(bytes: &[u8]) -> Package<'_> {
    Package::open(bytes, &Limits::default()).unwrap()
}

fn package_with(root_target: &str, entries: &[(&str, &str)]) -> Vec<u8> {
    let rels = format!(
        r#"{RELS_OPEN}<Relationship Id="rId1" Type="{RELS_TYPE}/officeDocument" Target="{root_target}"/></Relationships>"#
    );
    let mut all: Vec<(&str, &[u8])> = vec![("_rels/.rels", rels.as_bytes())];
    for (name, xml) in entries {
        all.push((name, xml.as_bytes()));
    }
    fixture::zip(&all)
}

#[test]
fn finds_the_main_document_through_the_relationships() {
    let bytes = fixture::docx("<w:p/>");
    let mut package = open(&bytes);

    let document = package.main_document().unwrap();

    assert!(document.root().is(Ns::W, "document"));
    assert!(
        document
            .root()
            .child(Ns::W, "body")
            .unwrap()
            .child(Ns::W, "p")
            .is_some()
    );
}

#[test]
fn accepts_the_strict_office_document_type() {
    let rels = format!(
        r#"{RELS_OPEN}<Relationship Id="rId1" Type="http://purl.oclc.org/ooxml/officeDocument/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#
    );
    let document = format!(r#"<w:document xmlns:w="{}"/>"#, fixture::W);
    let bytes = fixture::zip(&[
        ("_rels/.rels", rels.as_bytes()),
        ("word/document.xml", document.as_bytes()),
    ]);

    assert!(
        open(&bytes)
            .main_document()
            .unwrap()
            .root()
            .is(Ns::W, "document")
    );
}

#[test]
fn reads_the_last_of_several_main_relationships_as_a_fresh_word_does() {
    let rels = format!(
        r#"{RELS_OPEN}<Relationship Id="rId1" Type="{RELS_TYPE}/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="{RELS_TYPE}/officeDocument" Target="word/other.xml"/><Relationship Id="rId3" Type="{RELS_TYPE}/officeDocument" Target="https://example.com/x.xml" TargetMode="External"/></Relationships>"#
    );
    let document = format!(r#"<w:document xmlns:w="{}"/>"#, fixture::W);
    let bytes = fixture::zip(&[
        ("_rels/.rels", rels.as_bytes()),
        ("word/document.xml", document.as_bytes()),
        ("word/other.xml", document.as_bytes()),
    ]);

    assert_eq!(open(&bytes).main_part, "word/other.xml");
}

#[test]
fn resolves_relative_absolute_dotted_and_encoded_targets() {
    let document = format!(r#"<w:document xmlns:w="{}"/>"#, fixture::W);
    let cases = [
        "word/document.xml",
        "/word/document.xml",
        "./word/document.xml",
        "word/../word/document.xml",
        "../../word/document.xml",
        "word/docu%6Dent.xml",
        "/../word/document.xml",
    ];
    for target in cases {
        let bytes = package_with(target, &[("word/document.xml", &document)]);

        let result = open(&bytes).main_document();

        assert!(result.is_ok(), "target {target}");
    }
}

#[test]
fn decodes_percent_escapes_in_part_names() {
    let document = format!(r#"<w:document xmlns:w="{}"/>"#, fixture::W);
    let bytes = package_with("my%20doc/main.xml", &[("my doc/main.xml", &document)]);

    assert!(open(&bytes).main_document().is_ok());
}

#[test]
fn odd_targets_never_panic() {
    for target in ["", "%", "%zz", "%e", "%FF%FE", "..", "/", "a//b", "..\\x"] {
        let bytes = package_with(target, &[]);
        let mut package = open(&bytes);

        let _ = package.main_document();
    }
}

#[test]
fn a_missing_root_relationships_part_is_a_missing_part() {
    let bytes = fixture::zip(&[("word/document.xml", b"<a/>")]);

    assert_eq!(
        Package::open(&bytes, &Limits::default())
            .unwrap_err()
            .kind(),
        ErrorKind::MissingPart
    );
}

#[test]
fn no_office_document_relationship_is_a_missing_part() {
    let rels = format!(
        r#"{RELS_OPEN}<Relationship Id="rId1" Type="{RELS_TYPE}/image" Target="a.png"/></Relationships>"#
    );
    let bytes = fixture::zip(&[("_rels/.rels", rels.as_bytes())]);

    assert_eq!(
        Package::open(&bytes, &Limits::default())
            .unwrap_err()
            .kind(),
        ErrorKind::MissingPart
    );
}

#[test]
fn a_missing_main_part_is_a_missing_part() {
    let bytes = package_with("word/document.xml", &[]);

    assert_eq!(
        open(&bytes).main_document().unwrap_err().kind(),
        ErrorKind::MissingPart
    );
}

#[test]
fn a_missing_document_relationships_part_is_no_relationships() {
    let document = format!(r#"<w:document xmlns:w="{}"/>"#, fixture::W);
    let bytes = package_with("word/document.xml", &[("word/document.xml", &document)]);
    let mut package = open(&bytes);

    assert!(package.related_part(PartKind::Styles).unwrap().is_none());
}

#[test]
fn reads_a_related_part_when_present() {
    let bytes = fixture::docx_with(
        "<w:p/>",
        &[("styles", r#"<w:style w:styleId="A"/>"#), ("footnotes", "")],
    );
    let mut package = open(&bytes);

    let styles = package.related_part(PartKind::Styles).unwrap().unwrap();
    assert!(styles.root().is(Ns::W, "styles"));
    assert!(styles.root().child(Ns::W, "style").is_some());
    assert!(
        package
            .related_part(PartKind::Footnotes)
            .unwrap()
            .unwrap()
            .root()
            .is(Ns::W, "footnotes")
    );
}

#[test]
fn an_absent_related_part_is_none() {
    let bytes = fixture::docx("<w:p/>");
    let mut package = open(&bytes);

    assert!(package.related_part(PartKind::Numbering).unwrap().is_none());
    assert!(package.related_part(PartKind::Endnotes).unwrap().is_none());
}

#[test]
fn a_relationship_to_a_part_missing_from_the_archive_is_none() {
    let rels = format!(
        r#"{RELS_OPEN}<Relationship Id="rId9" Type="{RELS_TYPE}/numbering" Target="numbering.xml"/></Relationships>"#
    );
    let document = format!(r#"<w:document xmlns:w="{}"/>"#, fixture::W);
    let bytes = package_with(
        "word/document.xml",
        &[
            ("word/document.xml", &document),
            ("word/_rels/document.xml.rels", &rels),
        ],
    );

    assert!(
        open(&bytes)
            .related_part(PartKind::Numbering)
            .unwrap()
            .is_none()
    );
}

#[test]
fn resolves_related_parts_relative_to_the_main_document() {
    let rels = format!(
        r#"{RELS_OPEN}<Relationship Id="rId9" Type="{RELS_TYPE}/styles" Target="../shared/styles.xml"/></Relationships>"#
    );
    let document = format!(r#"<w:document xmlns:w="{}"/>"#, fixture::W);
    let styles = format!(r#"<w:styles xmlns:w="{}"/>"#, fixture::W);
    let bytes = package_with(
        "word/document.xml",
        &[
            ("word/document.xml", &document),
            ("word/_rels/document.xml.rels", &rels),
            ("shared/styles.xml", &styles),
        ],
    );

    assert!(
        open(&bytes)
            .related_part(PartKind::Styles)
            .unwrap()
            .is_some()
    );
}

#[test]
fn looks_up_hyperlinks_by_id() {
    let rels = format!(
        r#"<Relationship Id="rId5" Type="{RELS_TYPE}/hyperlink" Target="https://example.com/a?b=1" TargetMode="External"/><Relationship Id="rId6" Type="{RELS_TYPE}/image" Target="media/a.png"/>"#
    );
    let bytes = fixture::docx_with("<w:p/>", &[("rels", &rels)]);
    let part = open(&bytes).main_document().unwrap();

    assert_eq!(part.hyperlink("rId5"), Some("https://example.com/a?b=1"));
    assert_eq!(part.hyperlink("rId6"), None);
    assert_eq!(part.hyperlink("rId7"), None);
}

#[test]
fn a_missing_document_relationships_part_leaves_no_hyperlinks_or_images() {
    let document = format!(r#"<w:document xmlns:w="{}"/>"#, fixture::W);
    let bytes = package_with("word/document.xml", &[("word/document.xml", &document)]);
    let part = open(&bytes).main_document().unwrap();

    assert_eq!(part.hyperlink("rId1"), None);
    assert_eq!(part.image("rId1"), None);
}

#[test]
fn looks_up_internal_and_external_images_by_id() {
    let rels = format!(
        r#"<Relationship Id="rId1" Type="{RELS_TYPE}/image" Target="media/image1.png"/><Relationship Id="rId2" Type="{RELS_TYPE}/image" Target="https://example.com/p.png" TargetMode="External"/><Relationship Id="rId3" Type="{RELS_TYPE}/hyperlink" Target="https://example.com/" TargetMode="External"/><Relationship Id="rId4" Type="{RELS_TYPE}/thumbnail" Target="media/t.png"/><Relationship Id="rId5" Type="{RELS_TYPE}/image" Target="../media/up.png"/>"#
    );
    let bytes = fixture::docx_with("<w:p/>", &[("rels", &rels)]);
    let part = open(&bytes).main_document().unwrap();

    assert_eq!(
        part.image("rId1"),
        Some(ImageTarget::Part("word/media/image1.png".to_string()))
    );
    assert_eq!(
        part.image("rId2"),
        Some(ImageTarget::External(
            "https://example.com/p.png".to_string()
        ))
    );
    assert_eq!(part.image("rId3"), None);
    assert_eq!(part.image("rId4"), None);
    assert_eq!(
        part.image("rId5"),
        Some(ImageTarget::Part("media/up.png".to_string()))
    );
    assert_eq!(part.image("rId9"), None);
}

#[test]
fn the_image_type_match_is_anchored_at_a_slash() {
    let rels =
        r#"<Relationship Id="rId1" Type="http://example.com/notimage" Target="media/a.png"/>"#;
    let bytes = fixture::docx_with("<w:p/>", &[("rels", rels)]);

    assert_eq!(open(&bytes).main_document().unwrap().image("rId1"), None);
}

#[test]
fn a_related_part_has_the_relationships_of_its_own_rels_part() {
    let document_rels = format!(
        r#"<Relationship Id="rId1" Type="{RELS_TYPE}/hyperlink" Target="https://document.example/" TargetMode="External"/><Relationship Id="rId2" Type="{RELS_TYPE}/image" Target="media/doc.png"/>"#
    );
    let footnote_rels = format!(
        r#"<Relationship Id="rId1" Type="{RELS_TYPE}/hyperlink" Target="https://footnote.example/" TargetMode="External"/><Relationship Id="rId2" Type="{RELS_TYPE}/image" Target="media/note.png"/>"#
    );
    let bytes = fixture::docx_with(
        "<w:p/>",
        &[
            ("rels", &document_rels),
            ("footnotes", ""),
            ("footnotes-rels", &footnote_rels),
            ("endnotes", ""),
        ],
    );
    let mut package = open(&bytes);

    let document = package.main_document().unwrap();
    let footnotes = package.related_part(PartKind::Footnotes).unwrap().unwrap();
    let endnotes = package.related_part(PartKind::Endnotes).unwrap().unwrap();

    assert_eq!(
        document.hyperlink("rId1"),
        Some("https://document.example/")
    );
    assert_eq!(
        footnotes.hyperlink("rId1"),
        Some("https://footnote.example/")
    );
    assert_eq!(
        document.image("rId2"),
        Some(ImageTarget::Part("word/media/doc.png".to_string()))
    );
    assert_eq!(
        footnotes.image("rId2"),
        Some(ImageTarget::Part("word/media/note.png".to_string()))
    );
    assert_eq!(endnotes.hyperlink("rId1"), None);
    assert_eq!(endnotes.image("rId2"), None);
}

#[test]
fn a_related_part_resolves_targets_from_its_own_folder() {
    let main_rels = format!(
        r#"{RELS_OPEN}<Relationship Id="rId9" Type="{RELS_TYPE}/footnotes" Target="notes/footnotes.xml"/></Relationships>"#
    );
    let part_rels = format!(
        r#"{RELS_OPEN}<Relationship Id="rId1" Type="{RELS_TYPE}/image" Target="../media/a.png"/><Relationship Id="rId2" Type="{RELS_TYPE}/image" Target="/shared/b.png"/></Relationships>"#
    );
    let document = format!(r#"<w:document xmlns:w="{}"/>"#, fixture::W);
    let footnotes = format!(r#"<w:footnotes xmlns:w="{}"/>"#, fixture::W);
    let bytes = package_with(
        "word/document.xml",
        &[
            ("word/document.xml", &document),
            ("word/_rels/document.xml.rels", &main_rels),
            ("word/notes/footnotes.xml", &footnotes),
            ("word/notes/_rels/footnotes.xml.rels", &part_rels),
        ],
    );

    let part = open(&bytes)
        .related_part(PartKind::Footnotes)
        .unwrap()
        .unwrap();

    assert_eq!(
        part.image("rId1"),
        Some(ImageTarget::Part("word/media/a.png".to_string()))
    );
    assert_eq!(
        part.image("rId2"),
        Some(ImageTarget::Part("shared/b.png".to_string()))
    );
}

#[test]
fn escapes_of_control_characters_stay_escaped() {
    assert_eq!(
        percent_decode("media/a%0Eb%01c%09d%20e.png"),
        "media/a%0Eb%01c\td e.png"
    );
}
