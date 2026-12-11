use super::*;
use crate::fixture::docx_with;

const STYLES: &str = r#"<w:style w:type="paragraph" w:styleId="H1"><w:name w:val="heading 1"/><w:basedOn w:val="H1"/></w:style><w:style w:type="paragraph" w:styleId="L"><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr></w:style><w:style w:type="character" w:styleId="S"><w:rPr><w:b/></w:rPr></w:style>"#;
const NUMBERING: &str = r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="lowerRoman"/><w:lvlText w:val="%1)"/><w:pPr><w:ind w:left="720"/></w:pPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/><w:lvlOverride w:ilvl="0"><w:startOverride w:val="3"/></w:lvlOverride></w:num>"#;
const FOOTNOTES: &str =
    r#"<w:footnote w:id="1"><w:p><w:r><w:t>note</w:t></w:r></w:p></w:footnote>"#;
const BODY: &str = r#"<w:p><w:pPr><w:pStyle w:val="H1"/></w:pPr><w:bookmarkStart w:id="0" w:name="a"/><w:r><w:t>Head</w:t></w:r></w:p><w:p><w:pPr><w:pStyle w:val="L"/></w:pPr><w:r><w:rPr><w:rStyle w:val="S"/></w:rPr><w:t>item</w:t></w:r><w:r><w:footnoteReference w:id="1"/></w:r></w:p><w:tbl><w:tr><w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr><w:p><w:hyperlink w:anchor="a"><w:r><w:t>x|y</w:t></w:r></w:hyperlink></w:p></w:tc></w:tr></w:tbl><w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>HYPERLINK "u"</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>f</w:t><w:br w:type="page"/></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#;

fn parts<'a>(
    styles: &'a str,
    numbering: &'a str,
    footnotes: &'a str,
) -> [(&'static str, &'a str); 3] {
    [
        ("styles", styles),
        ("numbering", numbering),
        ("footnotes", footnotes),
    ]
}

fn damaged(text: &str, at: usize) -> Option<String> {
    let mut bytes = text.as_bytes().to_vec();
    let byte = bytes.get_mut(at)?;
    *byte = match *byte {
        b'<' => b'>',
        b'"' => b'<',
        b'/' => b' ',
        b'0'..=b'9' => b'9',
        other => other ^ 0x20,
    };
    String::from_utf8(bytes).ok()
}

#[test]
fn the_sample_reads() {
    let markdown = to_markdown(&docx_with(BODY, &parts(STYLES, NUMBERING, FOOTNOTES))).unwrap();

    assert_eq!(
        markdown,
        "# <a id=\"a\"></a>Head\n\n- iii) **item**[^1]\n\n| [x\\|y](#a) |\n| --- |\n\n[f](u)\n\n[^1]: note\n"
    );
}

#[test]
fn every_damaged_byte_of_each_part_fails_or_reads_without_panicking() {
    for at in 0..BODY.len() {
        if let Some(body) = damaged(BODY, at) {
            let _ = to_markdown(&docx_with(&body, &parts(STYLES, NUMBERING, FOOTNOTES)));
        }
    }
    for at in 0..STYLES.len() {
        if let Some(styles) = damaged(STYLES, at) {
            let _ = to_markdown(&docx_with(BODY, &parts(&styles, NUMBERING, FOOTNOTES)));
        }
    }
    for at in 0..NUMBERING.len() {
        if let Some(numbering) = damaged(NUMBERING, at) {
            let _ = to_markdown(&docx_with(BODY, &parts(STYLES, &numbering, FOOTNOTES)));
        }
    }
    for at in 0..FOOTNOTES.len() {
        if let Some(footnotes) = damaged(FOOTNOTES, at) {
            let _ = to_markdown(&docx_with(BODY, &parts(STYLES, NUMBERING, &footnotes)));
        }
    }
}

#[test]
fn every_flipped_byte_of_the_archive_fails_or_reads_without_panicking() {
    let bytes = docx_with(BODY, &parts(STYLES, NUMBERING, FOOTNOTES));
    for at in 0..bytes.len() {
        let mut flipped = bytes.clone();
        flipped[at] ^= 0xFF;
        let _ = to_markdown(&flipped);
    }
    for length in 0..bytes.len() {
        let _ = to_markdown(&bytes[..length]);
    }
}

#[test]
fn limits_bound_the_parts_read() {
    let bytes = docx_with(BODY, &parts(STYLES, NUMBERING, FOOTNOTES));
    let limits = Limits {
        max_total_bytes: 1000,
        ..Limits::default()
    };

    assert_eq!(
        to_markdown_with(&bytes, &Options::default().limits(limits))
            .unwrap_err()
            .kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn the_tree_budget_bounds_a_whole_read() {
    let bytes = docx_with(BODY, &parts(STYLES, NUMBERING, FOOTNOTES));
    let limits = Limits {
        max_tree_bytes: 4_000,
        ..Limits::default()
    };

    assert!(to_markdown(&bytes).is_ok());
    assert_eq!(
        to_markdown_with(&bytes, &Options::default().limits(limits))
            .unwrap_err()
            .kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn default_options_read_as_to_markdown_does() {
    let bytes = docx_with(BODY, &parts(STYLES, NUMBERING, FOOTNOTES));

    assert_eq!(
        to_markdown_with(&bytes, &Options::default()).unwrap(),
        to_markdown(&bytes).unwrap()
    );
}

#[test]
fn options_start_without_embedded_images_and_with_the_default_limits() {
    let options = Options::default();

    assert!(!options.embed_images);
    assert_eq!(options.limits, Limits::default());
    assert!(options.embed_images(true).embed_images);
}
