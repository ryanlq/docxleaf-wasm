use std::fs;
use std::path::Path;

fn fixture(name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
    .unwrap()
}

#[test]
fn a_report_from_the_word_template_of_python_docx_reads_as_markdown() {
    let expected = String::from_utf8(fixture("report.md")).unwrap();

    assert_eq!(
        docxleaf::to_markdown(&fixture("report.docx")).unwrap(),
        expected
    );
}

#[test]
fn a_libreoffice_export_with_a_table_of_contents_reads_as_markdown() {
    let expected = String::from_utf8(fixture("libreoffice.md")).unwrap();

    assert_eq!(
        docxleaf::to_markdown(&fixture("libreoffice.docx")).unwrap(),
        expected
    );
}

#[test]
fn a_reviewed_draft_with_comments_and_sections_reads_as_markdown() {
    let expected = String::from_utf8(fixture("review.md")).unwrap();

    assert_eq!(
        docxleaf::to_markdown(&fixture("review.docx")).unwrap(),
        expected
    );
}
