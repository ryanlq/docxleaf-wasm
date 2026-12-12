use super::*;
use crate::error::ErrorKind;
use crate::fixture::docx;
use crate::fixture::docx_with;
use crate::model::{
    Alignment, Block, Document, Inline, Orientation, Paragraph, Table, TextStyle, VerticalAlign,
};
use crate::options::RenderFlags;

fn read_docx(bytes: &[u8]) -> Document {
    crate::fixture::read(bytes).unwrap()
}

fn markdown(body: &str) -> String {
    read_docx(&docx(body))
        .to_markdown(crate::options::RenderFlags::default())
        .text
}

fn markdown_with(body: &str, parts: &[(&str, &str)]) -> String {
    read_docx(&docx_with(body, parts))
        .to_markdown(crate::options::RenderFlags::default())
        .text
}

fn p(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

const STYLES: &str = r#"<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/></w:style><w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Heading1"/></w:style><w:style w:type="paragraph" w:styleId="ListBullet"><w:name w:val="List Bullet"/><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr></w:style><w:style w:type="character" w:styleId="Strong"><w:name w:val="Strong"/><w:rPr><w:b/></w:rPr></w:style>"#;

const NUMBERING: &str = r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="•"/></w:lvl></w:abstractNum><w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/></w:lvl><w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="lowerLetter"/><w:lvlText w:val="(%2)"/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num>"#;

fn numbered(num_id: u32, level: u8, text: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="{num_id}"/></w:numPr></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
    )
}

#[test]
fn reads_plain_paragraphs() {
    assert_eq!(markdown(&(p("one") + &p("two"))), "one\n\ntwo\n");
}

#[test]
fn headings_come_from_styles() {
    let body = r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Top</w:t></w:r></w:p><w:p><w:pPr><w:pStyle w:val="Heading2"/></w:pPr><w:r><w:t>Next</w:t></w:r></w:p>"#;

    assert_eq!(
        markdown_with(body, &[("styles", STYLES)]),
        "# Top\n\n## Next\n"
    );
}

#[test]
fn a_direct_outline_level_makes_a_heading() {
    let body = r#"<w:p><w:pPr><w:outlineLvl w:val="2"/></w:pPr><w:r><w:t>Deep</w:t></w:r></w:p>"#;

    assert_eq!(markdown(body), "### Deep\n");
}

#[test]
fn lists_come_from_direct_and_style_numbering() {
    let body = [
        numbered(2, 0, "first"),
        numbered(2, 1, "sub"),
        numbered(2, 0, "second"),
        r#"<w:p><w:pPr><w:pStyle w:val="ListBullet"/></w:pPr><w:r><w:t>dot</w:t></w:r></w:p>"#
            .into(),
    ]
    .concat();

    assert_eq!(
        markdown_with(&body, &[("styles", STYLES), ("numbering", NUMBERING)]),
        "1. first\n   - (a) sub\n2. second\n- dot\n"
    );
}

#[test]
fn num_id_zero_removes_style_numbering() {
    let body = r#"<w:p><w:pPr><w:pStyle w:val="ListBullet"/><w:numPr><w:numId w:val="0"/></w:numPr></w:pPr><w:r><w:t>plain</w:t></w:r></w:p>"#;

    assert_eq!(
        markdown_with(body, &[("styles", STYLES), ("numbering", NUMBERING)]),
        "plain\n"
    );
}

#[test]
fn run_emphasis_comes_from_direct_properties_and_character_styles() {
    let body = r#"<w:p><w:r><w:rPr><w:i/></w:rPr><w:t>it</w:t></w:r><w:r><w:t xml:space="preserve"> and </w:t></w:r><w:r><w:rPr><w:rStyle w:val="Strong"/></w:rPr><w:t>bold</w:t></w:r><w:r><w:rPr><w:rStyle w:val="Strong"/><w:b w:val="0"/></w:rPr><w:t> off</w:t></w:r></w:p>"#;

    assert_eq!(
        markdown_with(body, &[("styles", STYLES)]),
        "*it* and **bold** off\n"
    );
}

#[test]
fn skips_deleted_hidden_and_field_code_text() {
    let body = r#"<w:p><w:del><w:r><w:delText>gone</w:delText></w:r></w:del><w:ins><w:r><w:t>kept</w:t></w:r></w:ins><w:r><w:rPr><w:vanish/></w:rPr><w:t>hidden</w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> AUTHOR </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>7</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#;

    assert_eq!(markdown(body), "kept7\n");
}

#[test]
fn hyperlinks_resolve_through_relationships_anchors_and_fields() {
    let rels = r#"<Relationship Id="rIdLink" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://example.com/a" TargetMode="External"/>"#;
    let body = r#"<w:p><w:hyperlink r:id="rIdLink"><w:r><w:t>site</w:t></w:r></w:hyperlink><w:r><w:t xml:space="preserve"> </w:t></w:r><w:hyperlink w:anchor="intro"><w:r><w:t>back</w:t></w:r></w:hyperlink><w:r><w:t xml:space="preserve"> </w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> HYPERLINK "https://example.org" \o "tip" </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>field</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p><w:p><w:bookmarkStart w:id="0" w:name="intro"/><w:r><w:t>Intro</w:t></w:r><w:bookmarkEnd w:id="0"/></w:p>"#;

    assert_eq!(
        markdown_with(body, &[("rels", rels)]),
        "[site](https://example.com/a) [back](#intro) [field](https://example.org)\n\n<a id=\"intro\"></a>Intro\n"
    );
}

#[test]
fn breaks_tabs_and_symbols() {
    let body = r#"<w:p><w:r><w:t>a</w:t><w:tab/><w:t>b</w:t><w:br/><w:t>c</w:t><w:noBreakHyphen/><w:sym w:font="Symbol" w:char="F0B7"/><w:sym w:char="2192"/></w:r></w:p>"#;

    assert_eq!(markdown(body), "a\tb\\\nc-\u{2022}\u{2192}\n");
}

#[test]
fn page_breaks_become_page_markers() {
    let body = [
        p("one"),
        r#"<w:p><w:r><w:t>two</w:t><w:br w:type="page"/><w:t>three</w:t></w:r></w:p>"#.into(),
        r#"<w:p><w:r><w:lastRenderedPageBreak/><w:t>four</w:t></w:r></w:p>"#.into(),
        r#"<w:p><w:pPr><w:pageBreakBefore/></w:pPr><w:r><w:t>five</w:t></w:r></w:p>"#.into(),
        r#"<w:p><w:pPr><w:sectPr/></w:pPr><w:r><w:t>six</w:t></w:r></w:p>"#.into(),
        r#"<w:p><w:pPr><w:sectPr><w:type w:val="continuous"/></w:sectPr></w:pPr><w:r><w:t>seven</w:t></w:r></w:p>"#.into(),
        p("eight"),
    ]
    .concat();

    assert_eq!(
        markdown(&body),
        "<!-- page 1 -->\n\none\n\ntwo\n\n<!-- page 2 -->\n\nthree\n\n<!-- page 3 -->\n\nfour\n\n<!-- page 4 -->\n\nfive\n\nsix\n\nseven\n\n<!-- page 5 -->\n\neight\n"
    );
}

#[test]
fn a_page_break_before_any_text_keeps_the_heading() {
    let body = r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:lastRenderedPageBreak/><w:t>Chapter</w:t></w:r></w:p>"#;
    let document = read_docx(&docx_with(&(p("intro") + body), &[("styles", STYLES)]));

    assert_eq!(
        document
            .to_markdown(crate::options::RenderFlags::default())
            .text,
        "<!-- page 1 -->\n\nintro\n\n<!-- page 2 -->\n\n# Chapter\n"
    );
}

#[test]
fn tables_keep_spans_and_vertical_merges() {
    let body = r#"<w:tbl><w:tr><w:tc><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>C</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:gridSpan w:val="2"/><w:vMerge w:val="restart"/></w:tcPr><w:p><w:r><w:t>wide</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>x</w:t></w:r></w:p><w:p><w:r><w:t>y</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:gridSpan w:val="2"/><w:vMerge/></w:tcPr><w:p/></w:tc><w:tc><w:p><w:r><w:t>z</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#;

    assert_eq!(
        markdown(body),
        "| A | B | C |\n| --- | --- | --- |\n| wide |  | x<br>y |\n| wide |  | z |\n"
    );
}

#[test]
fn footnotes_and_endnotes_are_numbered_by_first_reference() {
    let footnotes = r#"<w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote w:id="1"><w:p><w:r><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> Foot.</w:t></w:r></w:p></w:footnote>"#;
    let endnotes = r#"<w:endnote w:id="1"><w:p><w:r><w:endnoteRef/></w:r><w:r><w:t>End.</w:t></w:r></w:p></w:endnote>"#;
    let body = r#"<w:p><w:r><w:t>a</w:t></w:r><w:r><w:endnoteReference w:id="1"/></w:r><w:r><w:t>b</w:t></w:r><w:r><w:footnoteReference w:id="1"/></w:r><w:r><w:footnoteReference w:id="1"/></w:r></w:p>"#;
    let document = read_docx(&docx_with(
        body,
        &[("footnotes", footnotes), ("endnotes", endnotes)],
    ));

    assert_eq!(document.notes.len(), 2);
    assert_eq!(document.notes[0].kind, NoteKind::Endnote);
    assert_eq!(
        document
            .to_markdown(crate::options::RenderFlags::default())
            .text,
        "a[^1]b[^2][^2]\n\n[^1]: End.\n[^2]: Foot.\n"
    );
}

#[test]
fn text_boxes_and_content_controls_are_read() {
    let body = r#"<w:sdt><w:sdtContent><w:p><w:r><w:t>in control</w:t></w:r><w:r><w:drawing><wp:anchor xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"><w:txbxContent><w:p><w:r><w:t>boxed</w:t></w:r></w:p></w:txbxContent></wp:anchor></w:drawing></w:r></w:p></w:sdtContent></w:sdt>"#;

    assert_eq!(markdown(body), "in control\n\nboxed\n");
}

#[test]
fn a_document_without_a_body_is_a_missing_part() {
    let bytes = crate::fixture::zip(&[
        (
            "_rels/.rels",
            br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        (
            "word/document.xml",
            br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"/>"#,
        ),
    ]);

    assert_eq!(
        crate::fixture::read(&bytes).unwrap_err().kind(),
        ErrorKind::MissingPart
    );
}

#[test]
fn deeply_nested_tables_stop_at_the_depth_limit_without_overflowing() {
    let depth = 200;
    let body = format!(
        "{}{}",
        "<w:tbl><w:tr><w:tc>".repeat(depth),
        "</w:tc></w:tr></w:tbl>".repeat(depth)
    );
    let error = crate::fixture::read(&docx(&body)).unwrap_err();

    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
}

#[test]
fn nested_tables_within_the_limit_read() {
    let depth = 60;
    let body = format!(
        "{}<w:p><w:r><w:t>core</w:t></w:r></w:p>{}",
        "<w:tbl><w:tr><w:tc>".repeat(depth),
        "</w:tc></w:tr></w:tbl>".repeat(depth)
    );

    assert!(crate::fixture::read(&docx(&body)).is_ok());
}

#[test]
fn list_depth_follows_indentation_when_single_level_lists_nest() {
    let numbering = r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="o"/><w:pPr><w:ind w:left="360"/></w:pPr></w:lvl></w:abstractNum><w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="o"/><w:pPr><w:ind w:left="720"/></w:pPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num>"#;
    let body = [
        numbered(1, 0, "outer"),
        numbered(2, 0, "inner"),
        r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr><w:ind w:left="1080"/></w:pPr><w:r><w:t>direct</w:t></w:r></w:p>"#.into(),
        numbered(1, 0, "back"),
    ]
    .concat();

    assert_eq!(
        markdown_with(&body, &[("numbering", numbering)]),
        "- outer\n  - inner\n    - direct\n- back\n"
    );
}

#[test]
fn a_title_sits_above_heading_one() {
    let styles = format!(
        r#"{STYLES}<w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/></w:style>"#
    );
    let body = r#"<w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:t>Report</w:t></w:r></w:p><w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Part</w:t></w:r></w:p>"#;

    assert_eq!(
        markdown_with(body, &[("styles", &styles)]),
        "# Report\n\n## Part\n"
    );
}

fn tc(properties: &str, text: &str) -> String {
    format!("<w:tc><w:tcPr>{properties}</w:tcPr>{}</w:tc>", p(text))
}

fn tr(cells: &[String]) -> String {
    format!("<w:tr>{}</w:tr>", cells.concat())
}

fn first_table(body: &str) -> Table {
    let document = read_docx(&docx(body));
    match document.blocks.first() {
        Some(Block::Table(table)) => table.clone(),
        other => panic!("not a table: {other:?}"),
    }
}

fn shape(table: &Table) -> Vec<Vec<(u32, u32)>> {
    table
        .rows
        .iter()
        .map(|row| {
            row.cells
                .iter()
                .map(|cell| (cell.columns, cell.rows))
                .collect()
        })
        .collect()
}

const RESTART: &str = r#"<w:vMerge w:val="restart"/>"#;
const CONTINUE: &str = "<w:vMerge/>";

#[test]
fn vertical_merge_over_three_rows_is_one_cell_with_three_rows() {
    let body = format!(
        "<w:tbl>{}{}{}</w:tbl>",
        tr(&[tc(RESTART, "North"), tc("", "a")]),
        tr(&[tc(CONTINUE, ""), tc("", "b")]),
        tr(&[tc(r#"<w:vMerge w:val="continue"/>"#, ""), tc("", "c")]),
    );
    let table = first_table(&body);
    assert_eq!(
        shape(&table),
        vec![vec![(1, 3), (1, 1)], vec![(1, 1)], vec![(1, 1)]]
    );
    assert_eq!(
        markdown(&body),
        "| North | a |\n| --- | --- |\n| North | b |\n| North | c |\n"
    );
}

#[test]
fn grid_span_and_vertical_merge_combine() {
    let two = r#"<w:gridSpan w:val="2"/>"#;
    let body = format!(
        "<w:tbl>{}{}</w:tbl>",
        tr(&[tc(&format!("{two}{RESTART}"), "wide"), tc("", "x")]),
        tr(&[tc(&format!("{two}{CONTINUE}"), ""), tc("", "y")]),
    );
    assert_eq!(
        shape(&first_table(&body)),
        vec![vec![(2, 2), (1, 1)], vec![(1, 1)]]
    );
    assert_eq!(
        markdown(&body),
        "| wide | x |\n| --- | --- |\n| wide | y |\n"
    );
}

#[test]
fn continuation_without_an_origin_stays_an_empty_cell() {
    let body = format!(
        "<w:tbl>{}{}</w:tbl>",
        tr(&[tc(CONTINUE, ""), tc("", "a")]),
        tr(&[tc(CONTINUE, ""), tc("", "b")]),
    );
    assert_eq!(
        shape(&first_table(&body)),
        vec![vec![(1, 2), (1, 1)], vec![(1, 1)]]
    );
}

#[test]
fn grid_before_shifts_the_merge_column() {
    let before = r#"<w:trPr><w:gridBefore w:val="1"/></w:trPr>"#;
    let body = format!(
        "<w:tbl>{}<w:tr>{before}{}</w:tr></w:tbl>",
        tr(&[tc("", "a"), tc(RESTART, "m")]),
        tc(CONTINUE, ""),
    );
    assert_eq!(
        shape(&first_table(&body)),
        vec![vec![(1, 1), (1, 2)], vec![(1, 1)]]
    );
    assert_eq!(markdown(&body), "| a | m |\n| --- | --- |\n|  | m |\n");
}

#[test]
fn merge_under_a_short_row_has_no_origin() {
    let body = format!(
        "<w:tbl>{}{}</w:tbl>",
        tr(&[tc("", "a")]),
        tr(&[tc("", "b"), tc(CONTINUE, "")]),
    );
    assert_eq!(
        shape(&first_table(&body)),
        vec![vec![(1, 1)], vec![(1, 1), (1, 1)]]
    );
}

#[test]
fn huge_grid_spans_neither_allocate_nor_loop() {
    let huge = r#"<w:gridSpan w:val="4000000000"/>"#;
    let mut rows = String::new();
    for _ in 0..50 {
        rows.push_str(&tr(&[
            tc(&format!("{huge}{CONTINUE}"), ""),
            tc(huge, "x"),
            tc(CONTINUE, ""),
        ]));
    }
    let table = first_table(&format!("<w:tbl>{rows}</w:tbl>"));
    assert_eq!(table.rows.len(), 50);
    assert_eq!(table.rows.first().map(|row| row.cells.len()), Some(3));
    assert_eq!(
        table
            .rows
            .first()
            .and_then(|row| row.cells.first())
            .map(|cell| cell.rows),
        Some(50)
    );
}

#[test]
fn merged_region_reads_as_repeated_values() {
    let body = format!(
        "<w:tbl>{}{}{}{}</w:tbl>",
        tr(&[tc("", "Region"), tc("", "Q1"), tc("", "Q2")]),
        tr(&[tc(RESTART, "North"), tc("", "1"), tc("", "2")]),
        tr(&[tc(CONTINUE, ""), tc(r#"<w:gridSpan w:val="2"/>"#, "3")]),
        tr(&[tc("", "South"), tc("", "4"), tc("", "5")]),
    );
    assert_eq!(
        markdown(&body),
        "| Region | Q1 | Q2 |\n| --- | --- | --- |\n| North | 1 | 2 |\n| North | 3 |\n| South | 4 | 5 |\n"
    );
}

fn span_cell(columns: usize, merge: &str, text: &str) -> String {
    format!(
        r#"<w:tc><w:tcPr><w:gridSpan w:val="{columns}"/>{merge}</w:tcPr><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:tc>"#
    )
}

fn table_of(rows: &[String]) -> String {
    let rows: String = rows
        .iter()
        .map(|row| format!("<w:tr>{row}</w:tr>"))
        .collect();
    format!("<w:tbl>{rows}</w:tbl>")
}

#[test]
fn table_output_stays_within_a_fixed_ratio_of_its_xml() {
    let label = "L".repeat(64);
    let wide_header: String = (0..1024).map(|_| span_cell(1, "", "h")).collect();
    let many = 2000;
    let shapes = [
        (
            "vertical merge",
            std::iter::once(span_cell(1024, r#"<w:vMerge w:val="restart"/>"#, &label))
                .chain(std::iter::repeat_n(
                    span_cell(1024, "<w:vMerge/>", ""),
                    many,
                ))
                .collect::<Vec<_>>(),
        ),
        ("column span", vec![span_cell(1024, "", &label); many]),
        (
            "padding",
            std::iter::once(span_cell(1024, "", ""))
                .chain(std::iter::repeat_n(span_cell(1, "", ""), many))
                .collect(),
        ),
        (
            "spans across a wide header",
            std::iter::once(wide_header.clone())
                .chain(std::iter::repeat_n(
                    format!("{}{}", span_cell(1023, "", ""), span_cell(1, "", "x")),
                    many,
                ))
                .collect(),
        ),
        (
            "labels merged under a wide header",
            std::iter::once(
                (0..1024)
                    .map(|_| span_cell(1, r#"<w:vMerge w:val="restart"/>"#, &label))
                    .collect(),
            )
            .chain(std::iter::repeat_n(
                std::iter::repeat_n(span_cell(1, "<w:vMerge/>", ""), 1024).collect(),
                20,
            ))
            .collect(),
        ),
    ];
    for (name, rows) in shapes {
        let body = table_of(&rows);
        let output = markdown(&body);
        assert!(
            output.len() <= body.len(),
            "{name}: {} bytes of XML gave {} bytes",
            body.len(),
            output.len()
        );
    }
}

const DRAWING_NS: &str = r#"xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;
const VML_NS: &str =
    r#"xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office""#;
const IMAGE_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
const LINK_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";

fn image_rels() -> String {
    format!(
        r#"<Relationship Id="rIdImg" Type="{IMAGE_TYPE}" Target="media/image1.png"/><Relationship Id="rIdExt" Type="{IMAGE_TYPE}" Target="https://example.com/p.png" TargetMode="External"/>"#
    )
}

fn drawing(kind: &str, properties: &str, inner: &str) -> String {
    format!(
        r#"<w:drawing {DRAWING_NS}><wp:{kind}><wp:docPr id="1" name="x"{properties}/>{inner}</wp:{kind}></w:drawing>"#
    )
}

fn blip(attribute: &str) -> String {
    format!(r#"<a:graphic><a:graphicData><a:blip {attribute}/></a:graphicData></a:graphic>"#)
}

fn run_of(content: &str) -> String {
    format!("<w:p><w:r>{content}</w:r></w:p>")
}

#[test]
fn an_inline_drawing_has_its_description_and_embedded_target() {
    let body = run_of(&drawing(
        "inline",
        r#" descr="  A cat  " title="Title""#,
        &blip(r#"r:embed="rIdImg""#),
    ));

    assert_eq!(
        markdown_with(&body, &[("rels", &image_rels())]),
        "![A cat](word/media/image1.png)\n"
    );
}

#[test]
fn an_anchored_drawing_falls_back_to_its_title() {
    let body = run_of(&drawing(
        "anchor",
        r#" descr="  " title="Logo""#,
        &blip(r#"r:embed="rIdImg""#),
    ));

    assert_eq!(
        markdown_with(&body, &[("rels", &image_rels())]),
        "![Logo](word/media/image1.png)\n"
    );
}

#[test]
fn a_linked_picture_points_at_its_url() {
    let body = run_of(&drawing(
        "inline",
        r#" descr="Far""#,
        &blip(r#"r:link="rIdExt""#),
    ));

    assert_eq!(
        markdown_with(&body, &[("rels", &image_rels())]),
        "![Far](https://example.com/p.png)\n"
    );
}

#[test]
fn a_chart_without_a_picture_keeps_its_description() {
    let body = run_of(&drawing(
        "inline",
        r#" descr="Sales chart""#,
        "<a:graphic><a:graphicData/></a:graphic>",
    ));

    assert_eq!(markdown(&body), "![Sales chart]()\n");
}

#[test]
fn a_shape_with_neither_description_nor_picture_is_dropped() {
    let body = format!(
        "<w:p><w:r><w:t>a</w:t>{}<w:t>b</w:t></w:r></w:p>",
        drawing("anchor", "", "<a:graphic/>")
    );

    let document = read_docx(&docx(&body));

    assert_eq!(
        document
            .to_markdown(crate::options::RenderFlags::default())
            .text,
        "ab\n"
    );
    let Block::Paragraph(paragraph) = &document.blocks[0] else {
        panic!("not a paragraph");
    };
    assert_eq!(paragraph.inlines.len(), 2);
}

#[test]
fn an_unresolvable_embed_with_a_description_has_no_target() {
    let body = run_of(&drawing(
        "inline",
        r#" descr="Lost""#,
        &blip(r#"r:embed="rIdNone""#),
    ));

    assert_eq!(markdown(&body), "![Lost]()\n");
}

#[test]
fn a_text_box_drawing_keeps_its_blocks_and_adds_no_image() {
    let body = run_of(&drawing(
        "anchor",
        "",
        "<a:graphic><a:graphicData><w:txbxContent><w:p><w:r><w:t>boxed</w:t></w:r></w:p></w:txbxContent></a:graphicData></a:graphic>",
    ));

    assert_eq!(markdown(&body), "boxed\n");
}

#[test]
fn a_repeated_property_takes_its_last_occurrence() {
    let run = |properties: &str| {
        format!("<w:p><w:r><w:rPr>{properties}</w:rPr><w:t>word</w:t></w:r></w:p>")
    };

    assert_eq!(markdown(&run(r#"<w:b/><w:b w:val="0"/>"#)), "word\n");
    assert_eq!(markdown(&run(r#"<w:b w:val="0"/><w:b/>"#)), "**word**\n");
    assert_eq!(
        markdown(&run(r#"<w:vanish/><w:vanish w:val="0"/>"#)),
        "word\n"
    );
    assert_eq!(markdown(&run(r#"<w:vanish w:val="0"/><w:vanish/>"#)), "");
}

#[test]
fn repeated_properties_elements_apply_in_order() {
    let body = r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:rPr><w:i/></w:rPr><w:t>both</w:t></w:r></w:p>"#;
    assert_eq!(markdown(body), "***both***\n");

    let numbering = r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:pPr><w:numPr><w:numId w:val="2"/></w:numPr></w:pPr><w:r><w:t>item</w:t></w:r></w:p>"#;
    assert_eq!(
        markdown_with(numbering, &[("numbering", NUMBERING)]),
        "1. item\n"
    );

    let fonts = r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Courier New"/></w:rPr><w:rPr><w:rFonts w:hAnsi="Arial"/></w:rPr><w:t>word</w:t></w:r></w:p>"#;
    assert_eq!(markdown(fonts), "`word`\n");
}

#[test]
fn every_content_of_a_control_reads_in_order() {
    let block = "<w:sdt><w:sdtContent><w:p><w:r><w:t>one</w:t></w:r></w:p></w:sdtContent><w:sdtContent><w:p><w:r><w:t>two</w:t></w:r></w:p></w:sdtContent></w:sdt>";
    assert_eq!(markdown(block), "one\n\ntwo\n");

    let inline = "<w:p><w:sdt><w:sdtContent><w:r><w:t>one</w:t></w:r></w:sdtContent><w:sdtContent><w:r><w:t>two</w:t></w:r></w:sdtContent></w:sdt></w:p>";
    assert_eq!(markdown(inline), "onetwo\n");
}

#[test]
fn repeated_text_box_contents_read_last_to_first_in_vml() {
    let body = format!(
        r#"<w:p><w:r><w:pict {VML_NS}><v:rect><v:textbox><w:txbxContent>{}</w:txbxContent><w:txbxContent>{}</w:txbxContent></v:textbox></v:rect></w:pict></w:r></w:p>"#,
        p("first"),
        p("second")
    );

    assert_eq!(markdown(&body), "second\n\nfirst\n");
}

#[test]
fn a_drawingml_text_box_keeps_only_its_last_content() {
    let body = run_of(&drawing(
        "inline",
        "",
        &format!(
            r#"<a:graphic><a:graphicData><wps:wsp xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:txbx><w:txbxContent>{}</w:txbxContent><w:txbxContent>{}</w:txbxContent></wps:txbx></wps:wsp></a:graphicData></a:graphic>"#,
            p("first"),
            p("second")
        ),
    ));

    assert_eq!(markdown(&body), "second\n");
}

fn box_of(text: &str) -> String {
    format!("<w:txbxContent>{}</w:txbxContent>", p(text))
}

const THREE_BOXES: [&str; 3] = ["BOX_A", "BOX_B", "BOX_C"];

#[test]
fn shapes_in_a_drawingml_group_read_in_document_order() {
    let shapes: String = THREE_BOXES
        .iter()
        .map(|text| format!("<wps:wsp><wps:txbx>{}</wps:txbx></wps:wsp>", box_of(text)))
        .collect();
    let body = run_of(&drawing(
        "inline",
        "",
        &format!(
            r#"<a:graphic><a:graphicData><wpg:wgp xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">{shapes}</wpg:wgp></a:graphicData></a:graphic>"#
        ),
    ));

    assert_eq!(markdown(&body), "BOX\\_A\n\nBOX\\_B\n\nBOX\\_C\n");
}

fn vml_group(shapes: &str) -> String {
    format!("<v:group>{shapes}</v:group>")
}

fn vml_shapes() -> String {
    THREE_BOXES
        .iter()
        .map(|text| format!("<v:rect><v:textbox>{}</v:textbox></v:rect>", box_of(text)))
        .collect()
}

#[test]
fn shapes_in_a_vml_group_read_in_document_order() {
    let body = run_of(&format!(
        "<w:pict {VML_NS}>{}</w:pict>",
        vml_group(&vml_shapes())
    ));

    assert_eq!(markdown(&body), "BOX\\_A\n\nBOX\\_B\n\nBOX\\_C\n");
}

#[test]
fn shapes_in_nested_vml_groups_read_in_document_order() {
    let body = run_of(&format!(
        "<w:pict {VML_NS}>{}</w:pict>",
        vml_group(&vml_group(&vml_shapes()))
    ));

    assert_eq!(markdown(&body), "BOX\\_A\n\nBOX\\_B\n\nBOX\\_C\n");
}

#[test]
fn an_image_keeps_its_place_in_the_paragraph_text() {
    let body = format!(
        "<w:p><w:r><w:t xml:space=\"preserve\">before </w:t>{}<w:t xml:space=\"preserve\"> after</w:t></w:r></w:p>",
        drawing("inline", r#" descr="mid""#, &blip(r#"r:embed="rIdImg""#))
    );

    assert_eq!(
        markdown_with(&body, &[("rels", &image_rels())]),
        "before ![mid](word/media/image1.png) after\n"
    );
}

#[test]
fn a_vml_picture_has_its_alt_and_image_data() {
    let body = run_of(&format!(
        r#"<w:pict {VML_NS}><v:shape alt="Old photo"><v:imagedata r:id="rIdImg" o:title="Ignored"/></v:shape></w:pict>"#
    ));

    assert_eq!(
        markdown_with(&body, &[("rels", &image_rels())]),
        "![Old photo](word/media/image1.png)\n"
    );
}

#[test]
fn a_vml_picture_without_alt_uses_the_image_data_title() {
    let body = run_of(&format!(
        r#"<w:pict {VML_NS}><v:rect><v:imagedata r:id="rIdImg" o:title="Titled"/></v:rect></w:pict>"#
    ));

    assert_eq!(
        markdown_with(&body, &[("rels", &image_rels())]),
        "![Titled](word/media/image1.png)\n"
    );
}

#[test]
fn a_vml_shape_with_nothing_to_say_is_dropped() {
    let body = run_of(&format!(r#"<w:pict {VML_NS}><v:rect/></w:pict>"#));

    assert_eq!(markdown(&body), "");
}

#[test]
fn an_image_in_a_footnote_resolves_against_the_footnotes_relationships() {
    let footnote_rels =
        format!(r#"<Relationship Id="rIdImg" Type="{IMAGE_TYPE}" Target="media/note.png"/>"#);
    let note = format!(
        r#"<w:footnote w:id="1"><w:p><w:r>{}</w:r></w:p></w:footnote>"#,
        drawing(
            "inline",
            r#" descr="In note""#,
            &blip(r#"r:embed="rIdImg""#)
        )
    );
    let body = r#"<w:p><w:r><w:t>text</w:t><w:footnoteReference w:id="1"/></w:r></w:p>"#;

    assert_eq!(
        markdown_with(
            body,
            &[
                ("rels", &image_rels()),
                ("footnotes", &note),
                ("footnotes-rels", &footnote_rels),
            ]
        ),
        "text[^1]\n\n[^1]: ![In note](word/media/note.png)\n"
    );
}

#[test]
fn a_hyperlink_in_a_footnote_resolves_against_the_footnotes_relationships() {
    let document_rels = format!(
        r#"<Relationship Id="rId1" Type="{LINK_TYPE}" Target="https://document.example/" TargetMode="External"/>"#
    );
    let footnote_rels = format!(
        r#"<Relationship Id="rId1" Type="{LINK_TYPE}" Target="https://footnote.example/" TargetMode="External"/>"#
    );
    let note = r#"<w:footnote w:id="1"><w:p><w:hyperlink r:id="rId1"><w:r><w:t>note link</w:t></w:r></w:hyperlink></w:p></w:footnote>"#;
    let body = r#"<w:p><w:hyperlink r:id="rId1"><w:r><w:t>body link</w:t></w:r></w:hyperlink><w:r><w:footnoteReference w:id="1"/></w:r></w:p>"#;

    assert_eq!(
        markdown_with(
            body,
            &[
                ("rels", &document_rels),
                ("footnotes", note),
                ("footnotes-rels", &footnote_rels),
            ]
        ),
        "[body link](https://document.example/)[^1]\n\n[^1]: [note link](https://footnote.example/)\n"
    );
}

#[test]
fn a_hyperlink_in_an_endnote_resolves_against_the_endnotes_relationships() {
    let endnote_rels = format!(
        r#"<Relationship Id="rId1" Type="{LINK_TYPE}" Target="https://endnote.example/" TargetMode="External"/>"#
    );
    let note = r#"<w:endnote w:id="1"><w:p><w:hyperlink r:id="rId1"><w:r><w:t>end</w:t></w:r></w:hyperlink></w:p></w:endnote>"#;
    let body = r#"<w:p><w:r><w:endnoteReference w:id="1"/></w:r></w:p>"#;

    assert_eq!(
        markdown_with(
            body,
            &[("endnotes", note), ("endnotes-rels", &endnote_rels)]
        ),
        "[^1]\n\n[^1]: [end](https://endnote.example/)\n"
    );
}

#[test]
fn a_table_in_a_footnote_stays_in_the_footnotes_part() {
    let footnote_rels =
        format!(r#"<Relationship Id="rIdImg" Type="{IMAGE_TYPE}" Target="media/note.png"/>"#);
    let note = format!(
        r#"<w:footnote w:id="1"><w:tbl><w:tr><w:tc><w:p><w:r>{}</w:r></w:p></w:tc></w:tr></w:tbl></w:footnote>"#,
        drawing("inline", r#" descr="Cell""#, &blip(r#"r:embed="rIdImg""#))
    );
    let body = r#"<w:p><w:r><w:footnoteReference w:id="1"/></w:r></w:p>"#;

    let document = read_docx(&docx_with(
        body,
        &[("footnotes", &note), ("footnotes-rels", &footnote_rels)],
    ));

    assert!(
        document
            .to_markdown(crate::options::RenderFlags::default())
            .text
            .contains("![Cell](word/media/note.png)")
    );
}

#[test]
fn an_image_inside_a_hyperlink_stays_in_the_link() {
    let rels = format!(
        r#"{}<Relationship Id="rIdLink" Type="{LINK_TYPE}" Target="https://example.com/" TargetMode="External"/>"#,
        image_rels()
    );
    let body = format!(
        r#"<w:p><w:hyperlink r:id="rIdLink"><w:r>{}</w:r></w:hyperlink></w:p>"#,
        drawing("inline", r#" descr="Click""#, &blip(r#"r:embed="rIdImg""#))
    );

    assert_eq!(
        markdown_with(&body, &[("rels", &rels)]),
        "[![Click](word/media/image1.png)](https://example.com/)\n"
    );
}

#[test]
fn an_image_only_paragraph_after_a_page_break_keeps_its_place() {
    let body = format!(
        "{}{}",
        p("one"),
        run_of(&format!(
            r#"<w:br w:type="page"/>{}"#,
            drawing(
                "inline",
                r#" descr="Second page""#,
                &blip(r#"r:embed="rIdImg""#)
            )
        ))
    );

    assert_eq!(
        markdown_with(&body, &[("rels", &image_rels())]),
        "<!-- page 1 -->\n\none\n\n<!-- page 2 -->\n\n![Second page](word/media/image1.png)\n"
    );
}

const PICTURE_NS: &str = r#"xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture" xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup" xmlns:adec="http://schemas.microsoft.com/office/drawing/2017/decorative""#;

fn member(properties: &str, marks: &str, target: &str) -> String {
    format!(
        r#"<pic:pic {PICTURE_NS}><pic:nvPicPr><pic:cNvPr id="2" name="p"{properties}>{marks}</pic:cNvPr></pic:nvPicPr><pic:blipFill><a:blip r:embed="{target}"/></pic:blipFill></pic:pic>"#
    )
}

fn decorative_mark(value: &str) -> String {
    format!(
        r#"<a:extLst><a:ext uri="{{C183D7F6-B498-43B3-948B-1728B52AA6E4}}"><adec:decorative {PICTURE_NS} val="{value}"/></a:ext></a:extLst>"#
    )
}

#[test]
fn a_decorative_picture_is_dropped_but_its_text_stays() {
    let body = format!(
        r#"<w:p><w:r><w:t>a</w:t><w:drawing {DRAWING_NS}><wp:inline><wp:docPr id="1" name="x" descr="Swirl">{}</wp:docPr>{}</wp:inline></w:drawing><w:t>b</w:t></w:r></w:p>"#,
        decorative_mark("1"),
        blip(r#"r:embed="rIdImg""#),
    );

    assert_eq!(markdown_with(&body, &[("rels", &image_rels())]), "ab\n");
}

#[test]
fn a_picture_marked_not_decorative_stays() {
    let body = format!(
        r#"<w:p><w:r><w:drawing {DRAWING_NS}><wp:inline><wp:docPr id="1" name="x" descr="Swirl">{}</wp:docPr>{}</wp:inline></w:drawing></w:r></w:p>"#,
        decorative_mark("0"),
        blip(r#"r:embed="rIdImg""#),
    );

    assert_eq!(
        markdown_with(&body, &[("rels", &image_rels())]),
        "![Swirl](word/media/image1.png)\n"
    );
}

#[test]
fn every_picture_in_a_group_is_kept_with_its_own_description() {
    let group = format!(
        r#"<a:graphic><a:graphicData><wpg:wgp {PICTURE_NS}>{}{}{}</wpg:wgp></a:graphicData></a:graphic>"#,
        member(r#" descr="Left""#, "", "rIdImg"),
        member("", "", "rIdExt"),
        member(r#" descr="Border""#, &decorative_mark("true"), "rIdImg"),
    );
    let body = run_of(&drawing("anchor", r#" descr="Diagram""#, &group));

    assert_eq!(
        markdown_with(&body, &[("rels", &image_rels())]),
        "![Left](word/media/image1.png)![Diagram](https://example.com/p.png)\n"
    );
}

#[test]
fn a_single_picture_without_a_drawing_description_uses_its_own() {
    let body = run_of(&drawing(
        "inline",
        "",
        &format!(
            "<a:graphic><a:graphicData>{}</a:graphicData></a:graphic>",
            member(r#" descr="Inner""#, "", "rIdImg")
        ),
    ));

    assert_eq!(
        markdown_with(&body, &[("rels", &image_rels())]),
        "![Inner](word/media/image1.png)\n"
    );
}

#[test]
fn every_vml_picture_in_a_group_is_kept() {
    let body = format!(
        r#"<w:p><w:r><w:pict {VML_NS}><v:group><v:shape alt="One"><v:imagedata r:id="rIdImg"/></v:shape><v:shape><v:imagedata r:id="rIdExt" o:title="Two"/></v:shape></v:group></w:pict></w:r></w:p>"#
    );

    assert_eq!(
        markdown_with(&body, &[("rels", &image_rels())]),
        "![One](word/media/image1.png)![Two](https://example.com/p.png)\n"
    );
}

fn header_reference(kind: &str, short: &str) -> String {
    format!(r#"<w:headerReference w:type="{kind}" r:id="rId-{short}"/>"#)
}

fn footer_reference(kind: &str, short: &str) -> String {
    format!(r#"<w:footerReference w:type="{kind}" r:id="rId-{short}"/>"#)
}

fn section_end(properties: &str) -> String {
    format!(r#"<w:p><w:pPr><w:sectPr>{properties}</w:sectPr></w:pPr></w:p>"#)
}

fn final_section(properties: &str) -> String {
    format!("<w:sectPr>{properties}</w:sectPr>")
}

fn running_text(document: &Document, index: usize) -> String {
    document
        .running
        .get(index)
        .map(|blocks| {
            blocks
                .iter()
                .filter_map(|block| match block {
                    Block::Paragraph(paragraph) => Some(
                        paragraph
                            .inlines
                            .iter()
                            .map(|inline| match inline {
                                Inline::Text { text, .. } => text.clone(),
                                Inline::Page(PageField {
                                    value: PageValue::Page,
                                    ..
                                }) => "<PAGE>".to_string(),
                                Inline::Page(PageField {
                                    value: PageValue::Count,
                                    ..
                                }) => "<NUMPAGES>".to_string(),
                                _ => String::new(),
                            })
                            .collect::<String>(),
                    ),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("|")
        })
        .unwrap_or_default()
}

fn header_part(text: &str) -> String {
    p(text)
}

#[test]
fn a_section_ends_at_a_paragraph_with_section_properties() {
    let body = p("one") + &section_end("") + &p("two") + &final_section("");

    let document = read_docx(&docx(&body));

    assert_eq!(document.sections.len(), 2);
    assert_eq!(
        document
            .blocks
            .iter()
            .filter(|block| matches!(block, Block::SectionEnd))
            .count(),
        1
    );
}

#[test]
fn sections_inherit_each_kind_of_header_and_footer_from_the_section_before() {
    let first = header_reference("default", "header1")
        + &header_reference("first", "header2")
        + &footer_reference("default", "footer1");
    let second = header_reference("default", "header3");
    let body = p("a")
        + &section_end(&first)
        + &p("b")
        + &section_end(&second)
        + &p("c")
        + &final_section("");
    let parts = [
        ("header1", "H1"),
        ("header2", "H2"),
        ("header3", "H3"),
        ("footer1", "F1"),
    ];
    let parts: Vec<(&str, String)> = parts
        .iter()
        .map(|(name, text)| (*name, header_part(text)))
        .collect();
    let parts: Vec<(&str, &str)> = parts
        .iter()
        .map(|(name, xml)| (*name, xml.as_str()))
        .collect();

    let document = read_docx(&docx_with(&body, &parts));

    assert_eq!(document.sections.len(), 3);
    let texts: Vec<String> = (0..document.running.len())
        .map(|index| running_text(&document, index))
        .collect();
    assert_eq!(texts, ["H1", "H2", "F1", "H3"]);
    let by_section: Vec<_> = document
        .sections
        .iter()
        .map(|section| {
            (
                section.headers.default,
                section.headers.first,
                section.headers.even,
                section.footers.default,
            )
        })
        .collect();
    assert_eq!(
        by_section,
        [
            (Some(0), Some(1), None, Some(2)),
            (Some(3), Some(1), None, Some(2)),
            (Some(3), Some(1), None, Some(2)),
        ]
    );
}

#[test]
fn the_first_section_inherits_nothing() {
    let body = p("a")
        + &section_end("")
        + &p("b")
        + &final_section(&header_reference("default", "header1"));

    let document = read_docx(&docx_with(&body, &[("header1", &header_part("H"))]));

    assert_eq!(
        document.sections.first().and_then(|s| s.headers.default),
        None
    );
    assert_eq!(
        document.sections.get(1).and_then(|s| s.headers.default),
        Some(0)
    );
}

#[test]
fn a_missing_type_means_default() {
    let body = p("a") + &final_section(r#"<w:headerReference r:id="rId-header1"/>"#);

    let document = read_docx(&docx_with(&body, &[("header1", &header_part("H"))]));

    assert_eq!(
        document.sections.first().and_then(|s| s.headers.default),
        Some(0)
    );
}

#[test]
fn title_page_is_a_toggle_of_the_section() {
    let body = p("a")
        + &section_end("<w:titlePg/>")
        + &p("b")
        + &section_end(r#"<w:titlePg w:val="0"/>"#)
        + &p("c")
        + &final_section("");

    let document = read_docx(&docx(&body));

    let flags: Vec<bool> = document.sections.iter().map(|s| s.title_page).collect();
    assert_eq!(flags, [true, false, false]);
}

#[test]
fn even_and_odd_headers_come_from_the_settings_part() {
    let on = read_docx(&docx_with(
        &p("a"),
        &[("settings", "<w:evenAndOddHeaders/>")],
    ));
    let off = read_docx(&docx_with(
        &p("a"),
        &[("settings", r#"<w:evenAndOddHeaders w:val="false"/>"#)],
    ));
    let absent = read_docx(&docx(&p("a")));

    assert_eq!(
        [
            on.even_and_odd_headers,
            off.even_and_odd_headers,
            absent.even_and_odd_headers
        ],
        [true, false, false]
    );
}

#[test]
fn a_part_that_two_sections_share_is_read_once() {
    let references = header_reference("default", "header1");
    let body = p("a") + &section_end(&references) + &p("b") + &final_section(&references);

    let document = read_docx(&docx_with(&body, &[("header1", &header_part("Shared"))]));

    assert_eq!(document.running.len(), 1);
    assert_eq!(running_text(&document, 0), "Shared");
}

#[test]
fn a_reference_to_a_missing_part_is_ignored() {
    let body = p("a") + &final_section(&header_reference("default", "header1"));

    let document = read_docx(&docx(&body));

    assert!(document.running.is_empty());
}

#[test]
fn header_relationships_resolve_against_the_header_part() {
    let header =
        r#"<w:p><w:hyperlink r:id="rIdLink"><w:r><w:t>site</w:t></w:r></w:hyperlink></w:p>"#;
    let rels = r#"<Relationship Id="rIdLink" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://header.example" TargetMode="External"/>"#;
    let body = p("body") + &final_section(&header_reference("default", "header1"));

    let text = markdown_with(&body, &[("header1", header), ("header1-rels", rels)]);

    assert_eq!(
        text,
        "<!-- header -->\n\n[site](https://header.example)\n\n<!-- /header -->\n\nbody\n"
    );
}

#[test]
fn page_fields_become_live_values_in_simple_and_complex_fields() {
    let footer = r#"<w:p><w:r><w:t xml:space="preserve">Page </w:t></w:r><w:fldSimple w:instr=" PAGE \* MERGEFORMAT "><w:r><w:t>9</w:t></w:r></w:fldSimple><w:r><w:t xml:space="preserve"> of </w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> numpages </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>88</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#;
    let body = p("a") + &final_section(&footer_reference("default", "footer1"));

    let document = read_docx(&docx_with(&body, &[("footer1", footer)]));

    assert_eq!(running_text(&document, 0), "Page <PAGE> of <NUMPAGES>");
}

#[test]
fn a_complex_page_field_drops_its_cached_result() {
    let body = r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>PAGE</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>cached</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#;

    assert_eq!(markdown(body), "1\n");
}

#[test]
fn section_properties_inside_a_table_cell_end_no_section() {
    let cell = format!(
        "<w:tbl><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>",
        section_end("")
    );

    let document = read_docx(&docx(&(cell + &final_section(""))));

    assert_eq!(document.sections.len(), 1);
    assert!(
        !document
            .blocks
            .iter()
            .any(|block| matches!(block, Block::SectionEnd))
    );
}

fn comment(id: u32, author: &str, para_id: &str, text: &str) -> String {
    format!(
        r#"<w:comment w:id="{id}" w:author="{author}"><w:p w14:paraId="{para_id}"><w:r><w:annotationRef/></w:r><w:r><w:t>{text}</w:t></w:r></w:p></w:comment>"#
    )
}

fn commented(id: u32, text: &str) -> String {
    format!(
        r#"<w:p><w:commentRangeStart w:id="{id}"/><w:r><w:t>{text}</w:t></w:r><w:commentRangeEnd w:id="{id}"/><w:r><w:commentReference w:id="{id}"/></w:r></w:p>"#
    )
}

#[test]
fn comments_are_numbered_by_first_reference() {
    let comments = comment(1, "Ann", "A1", "first") + &comment(2, "Bob", "B2", "second");
    let body = commented(2, "late") + &commented(1, "early");

    let text = markdown_with(&body, &[("comments", &comments)]);

    assert_eq!(
        text,
        "late[^c1]\n\nearly[^c2]\n\n[^c1]: **Bob**: second\n[^c2]: **Ann**: first\n"
    );
}

#[test]
fn a_comment_referenced_twice_is_read_once() {
    let comments = comment(1, "Ann", "A1", "note");
    let body = commented(1, "one") + &commented(1, "two");

    let document = read_docx(&docx_with(&body, &[("comments", &comments)]));

    assert_eq!(document.comments.len(), 1);
    assert_eq!(
        markdown_with(&body, &[("comments", &comments)]),
        "one[^c1]\n\ntwo[^c1]\n\n[^c1]: **Ann**: note\n"
    );
}

#[test]
fn an_unreferenced_comment_is_left_out() {
    let comments = comment(1, "Ann", "A1", "kept") + &comment(2, "Bob", "B2", "dropped");

    let text = markdown_with(&commented(1, "x"), &[("comments", &comments)]);

    assert_eq!(text, "x[^c1]\n\n[^c1]: **Ann**: kept\n");
}

#[test]
fn a_reference_to_an_unknown_comment_shows_nothing() {
    assert_eq!(markdown(&commented(5, "x")), "x\n");
}

#[test]
fn replies_fold_into_their_parent_in_comment_order() {
    let comments = comment(1, "Ann", "A1", "question")
        + &comment(3, "Cy", "C3", "second reply")
        + &comment(2, "Bob", "B2", "first reply");
    let extended = r#"<w15:commentEx w15:paraId="A1"/><w15:commentEx w15:paraId="C3" w15:paraIdParent="A1"/><w15:commentEx w15:paraId="B2" w15:paraIdParent="A1"/>"#;
    let body = commented(1, "text") + &commented(2, "") + &commented(3, "");

    let text = markdown_with(
        &body,
        &[("comments", &comments), ("commentsExtended", extended)],
    );

    assert_eq!(
        text,
        "text[^c1]\n\n[^c1]: **Ann**: question\n\n    **Cy**: second reply\n\n    **Bob**: first reply\n"
    );
}

#[test]
fn a_reply_whose_parent_is_never_referenced_is_its_own_comment() {
    let comments = comment(1, "Ann", "A1", "parent") + &comment(2, "Bob", "B2", "reply");
    let extended =
        r#"<w15:commentEx w15:paraId="A1"/><w15:commentEx w15:paraId="B2" w15:paraIdParent="A1"/>"#;

    let text = markdown_with(
        &commented(2, "x"),
        &[("comments", &comments), ("commentsExtended", extended)],
    );

    assert_eq!(text, "x[^c1]\n\n[^c1]: **Bob**: reply\n");
}

#[test]
fn a_reply_may_come_before_its_parent_in_the_text() {
    let comments = comment(1, "Ann", "A1", "parent") + &comment(2, "Bob", "B2", "reply");
    let extended =
        r#"<w15:commentEx w15:paraId="A1"/><w15:commentEx w15:paraId="B2" w15:paraIdParent="A1"/>"#;
    let body = commented(2, "r") + &commented(1, "p");

    let text = markdown_with(
        &body,
        &[("comments", &comments), ("commentsExtended", extended)],
    );

    assert_eq!(
        text,
        "r\n\np[^c1]\n\n[^c1]: **Ann**: parent\n\n    **Bob**: reply\n"
    );
}

#[test]
fn a_resolved_thread_marks_the_parent_author() {
    let comments = comment(1, "Ann", "A1", "done?") + &comment(2, "Bob", "B2", "yes");
    let extended = r#"<w15:commentEx w15:paraId="A1" w15:done="1"/><w15:commentEx w15:paraId="B2" w15:paraIdParent="A1" w15:done="1"/>"#;
    let body = commented(1, "x") + &commented(2, "");

    let text = markdown_with(
        &body,
        &[("comments", &comments), ("commentsExtended", extended)],
    );

    assert_eq!(
        text,
        "x[^c1]\n\n[^c1]: **Ann (resolved)**: done?\n\n    **Bob**: yes\n"
    );
}

#[test]
fn comment_paragraph_ids_come_from_the_last_paragraph() {
    let comments = r#"<w:comment w:id="1" w:author="Ann"><w:p><w:r><w:t>one</w:t></w:r></w:p><w:p w14:paraId="A1"><w:r><w:t>two</w:t></w:r></w:p></w:comment><w:comment w:id="2" w:author="Bob"><w:p w14:paraId="B2"><w:r><w:t>re</w:t></w:r></w:p></w:comment>"#;
    let extended = r#"<w15:commentEx w15:paraId="B2" w15:paraIdParent="A1"/>"#;
    let body = commented(1, "x") + &commented(2, "");

    let text = markdown_with(
        &body,
        &[("comments", comments), ("commentsExtended", extended)],
    );

    assert_eq!(
        text,
        "x[^c1]\n\n[^c1]: **Ann**: one\n\n    two\n\n    **Bob**: re\n"
    );
}

#[test]
fn comments_that_reply_in_a_cycle_do_not_loop() {
    let comments = comment(1, "Ann", "A1", "a") + &comment(2, "Bob", "B2", "b");
    let extended = r#"<w15:commentEx w15:paraId="A1" w15:paraIdParent="B2"/><w15:commentEx w15:paraId="B2" w15:paraIdParent="A1"/>"#;
    let body = commented(1, "x") + &commented(2, "y");

    let text = markdown_with(
        &body,
        &[("comments", &comments), ("commentsExtended", extended)],
    );

    assert!(text.contains("[^c1]: "));
}

#[test]
fn a_comment_in_a_header_is_numbered_after_the_body_comments() {
    let comments = comment(1, "Ann", "A1", "in header") + &comment(2, "Bob", "B2", "in body");
    let header = commented(1, "head");
    let body = commented(2, "text") + &final_section(&header_reference("default", "header1"));

    let text = markdown_with(&body, &[("comments", &comments), ("header1", &header)]);

    assert_eq!(
        text,
        "<!-- header -->\n\nhead[^c2]\n\n<!-- /header -->\n\ntext[^c1]\n\n[^c1]: **Bob**: in body\n[^c2]: **Ann**: in header\n"
    );
}

#[test]
fn a_large_header_on_many_tiny_pages_stays_linear() {
    let header = format!(
        "<w:p><w:r><w:t>{}</w:t></w:r></w:p>",
        "h".repeat(100 * 1024)
    );
    let page = r#"<w:p><w:r><w:br w:type="page"/><w:t>x</w:t></w:r></w:p>"#;
    let body = page.repeat(10_000) + &final_section(&header_reference("default", "header1"));
    let footer_reference = footer_reference("default", "footer1");
    let footer = header.clone();
    let body = body.replace("</w:sectPr>", &format!("{footer_reference}</w:sectPr>"));
    let xml_bytes = header.len() + footer.len() + body.len();

    let text = markdown_with(&body, &[("header1", &header), ("footer1", &footer)]);

    assert!(
        text.len() <= xml_bytes * 3,
        "{} > {}",
        text.len(),
        xml_bytes * 3
    );
    assert_eq!(text.matches("<!-- header -->").count(), 1);
    assert_eq!(text.matches("<!-- page ").count(), 10_000);
}

#[test]
fn relationship_lookups_stay_one_per_reference_however_many_relationships_there_are() {
    let many = 2000;
    let rels: String = (0..many)
        .map(|index| {
            format!(r#"<Relationship Id="rIdLink{index}" Type="{LINK_TYPE}" Target="https://x.y/{index}" TargetMode="External"/>"#)
        })
        .collect();
    let links: String = (0..many)
        .map(|index| {
            format!(r#"<w:hyperlink r:id="rIdLink{index}"><w:r><w:t>l</w:t></w:r></w:hyperlink>"#)
        })
        .collect();
    let references: String = std::iter::repeat_n(
        r#"<w:headerReference w:type="default" r:id="rId-header1"/>"#,
        many,
    )
    .collect();
    let body = format!("<w:p>{links}</w:p>") + &final_section(&references);
    let bytes = docx_with(&body, &[("rels", &rels), ("header1", &header_part("H"))]);

    crate::package::RELATIONSHIP_LOOKUPS.with(|lookups| lookups.set(0));
    let document = read_docx(&bytes);
    let lookups = crate::package::RELATIONSHIP_LOOKUPS.with(std::cell::Cell::get);

    assert_eq!(document.running.len(), 1);
    assert_eq!(lookups, many + 1);
}

const VML: &str = r#"xmlns:v="urn:schemas-microsoft-com:vml""#;

fn watermark(text: &str) -> String {
    format!(
        r#"<w:r><w:pict><v:shapetype {VML} id="t"/><v:shape {VML} id="w" type="t"><v:textpath {VML} style="font-family:Calibri" string="{text}"/></v:shape></w:pict></w:r>"#
    )
}

#[test]
fn page_number_properties_are_read_with_and_without_format_and_start() {
    let body = p("a")
        + &section_end(r#"<w:pgNumType w:fmt="lowerRoman" w:start="3"/>"#)
        + &p("b")
        + &section_end(r#"<w:pgNumType w:start="1"/>"#)
        + &p("c")
        + &section_end(r#"<w:pgNumType w:fmt="upperLetter"/>"#)
        + &p("d")
        + &final_section("");

    let document = read_docx(&docx(&body));

    let numbering: Vec<(Option<&str>, Option<u32>)> = document
        .sections
        .iter()
        .map(|section| (section.number_format.as_deref(), section.number_start))
        .collect();
    assert_eq!(
        numbering,
        [
            (Some("lowerRoman"), Some(3)),
            (None, Some(1)),
            (Some("upperLetter"), None),
            (None, None),
        ]
    );
}

#[test]
fn page_numbering_is_not_inherited_between_sections() {
    let body = p("a")
        + &section_end(r#"<w:pgNumType w:fmt="upperRoman" w:start="5"/>"#)
        + &p("b")
        + &final_section("");

    let document = read_docx(&docx(&body));

    let second = document.sections.get(1).unwrap();
    assert_eq!(
        (second.number_format.as_deref(), second.number_start),
        (None, None)
    );
}

#[test]
fn section_pages_is_recognized_in_simple_and_complex_fields() {
    let footer = r#"<w:p><w:fldSimple w:instr=" SECTIONPAGES "><w:r><w:t>9</w:t></w:r></w:fldSimple><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> sectionpages \* roman </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>88</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#;
    let body = p("a") + &final_section(&footer_reference("default", "footer1"));

    let document = read_docx(&docx_with(&body, &[("footer1", footer)]));

    let fields: Vec<PageField> = document
        .running
        .first()
        .into_iter()
        .flatten()
        .filter_map(|block| match block {
            Block::Paragraph(paragraph) => Some(&paragraph.inlines),
            _ => None,
        })
        .flatten()
        .filter_map(|inline| match inline {
            Inline::Page(field) => Some(*field),
            _ => None,
        })
        .collect();
    assert_eq!(
        fields,
        [
            PageField {
                value: PageValue::SectionPages,
                format: PageFormat::Decimal
            },
            PageField {
                value: PageValue::SectionPages,
                format: PageFormat::LowerRoman
            },
        ]
    );
}

#[test]
fn format_switches_are_parsed_and_other_switches_are_ignored() {
    let field = |instruction: &str| match page_field(instruction) {
        Some(Inline::Page(field)) => Some((field.value, field.format)),
        _ => None,
    };

    assert_eq!(
        [
            field(r"PAGE \* Arabic"),
            field(r"PAGE \* roman"),
            field(r"PAGE \* ROMAN"),
            field(r"PAGE \* Roman"),
            field(r"PAGE \* alphabetic"),
            field(r"PAGE \* ALPHABETIC"),
            field(r"PAGE \* Alphabetic"),
            field(r"PAGE \* MERGEFORMAT"),
            field(r"PAGE \# 0 \* CHARFORMAT"),
            field(r"NUMPAGES \* ROMAN"),
            field("PAGE"),
            field("PAGES"),
        ],
        [
            Some((PageValue::Page, PageFormat::Decimal)),
            Some((PageValue::Page, PageFormat::LowerRoman)),
            Some((PageValue::Page, PageFormat::UpperRoman)),
            Some((PageValue::Page, PageFormat::UpperRoman)),
            Some((PageValue::Page, PageFormat::LowerLetter)),
            Some((PageValue::Page, PageFormat::UpperLetter)),
            Some((PageValue::Page, PageFormat::UpperLetter)),
            Some((PageValue::Page, PageFormat::Section)),
            Some((PageValue::Page, PageFormat::Section)),
            Some((PageValue::Count, PageFormat::UpperRoman)),
            Some((PageValue::Page, PageFormat::Section)),
            None,
        ]
    );
}

#[test]
fn a_text_watermark_in_a_header_is_read_as_a_paragraph() {
    let header = format!("<w:p>{}</w:p>", watermark("  DRAFT  "));
    let body = p("a") + &final_section(&header_reference("default", "header1"));

    let document = read_docx(&docx_with(&body, &[("header1", &header)]));

    assert_eq!(running_text(&document, 0), "|DRAFT");
}

#[test]
fn wordart_in_the_body_is_read_after_its_paragraph() {
    let body = format!(
        "<w:p><w:r><w:t>before</w:t></w:r>{}<w:r><w:t>after</w:t></w:r></w:p>{}",
        watermark("Title Art"),
        p("next")
    );

    assert_eq!(markdown(&body), "beforeafter\n\nTitle Art\n\nnext\n");
}

#[test]
fn an_empty_text_path_shows_nothing() {
    assert_eq!(markdown(&format!("<w:p>{}</w:p>", watermark("   "))), "");
}

#[test]
fn a_shape_with_a_text_path_and_an_image_shows_both() {
    let body = format!(
        r#"<w:p><w:r><w:pict><v:shape {VML} alt="logo"><v:imagedata {VML} r:id="rId9"/><v:textpath {VML} string="SAMPLE"/></v:shape></w:pict></w:r></w:p>"#
    );

    let text = markdown(&body);

    assert!(text.contains("![logo]"), "{text}");
    assert!(text.contains("\n\nSAMPLE\n"), "{text}");
}

#[test]
fn a_symbol_for_a_control_character_shows_nothing() {
    let body = r#"<w:p><w:r><w:t>a</w:t><w:sym w:char="000E"/><w:sym w:char="0013"/><w:sym w:char="001F"/><w:sym w:char="0009"/><w:t>b</w:t></w:r></w:p>"#;

    assert_eq!(markdown(body), "a\tb\n");
}

const FORMAT_STYLES: &str = r#"<w:style w:type="character" w:styleId="Raised"><w:name w:val="Raised"/><w:rPr><w:vertAlign w:val="superscript"/></w:rPr></w:style><w:style w:type="character" w:styleId="RaisedKid"><w:name w:val="Raised Kid"/><w:basedOn w:val="Raised"/></w:style><w:style w:type="character" w:styleId="Flat"><w:name w:val="Flat"/><w:basedOn w:val="Raised"/><w:rPr><w:vertAlign w:val="baseline"/></w:rPr></w:style><w:style w:type="character" w:styleId="Loud"><w:name w:val="Loud"/><w:rPr><w:caps/></w:rPr></w:style><w:style w:type="character" w:styleId="Petite"><w:name w:val="Petite"/><w:rPr><w:smallCaps/></w:rPr></w:style><w:style w:type="character" w:styleId="PetiteKid"><w:name w:val="Petite Kid"/><w:basedOn w:val="Petite"/><w:rPr><w:smallCaps w:val="0"/></w:rPr></w:style><w:style w:type="character" w:styleId="CodeChar"><w:name w:val="Code Char"/></w:style><w:style w:type="character" w:styleId="Decoder"><w:name w:val="Decoder"/></w:style><w:style w:type="character" w:styleId="HtmlCode"><w:name w:val="HTML Code"/></w:style><w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="quote"/></w:style><w:style w:type="paragraph" w:styleId="Sharp"><w:name w:val="Intense Quote"/><w:basedOn w:val="Quote"/></w:style><w:style w:type="paragraph" w:styleId="QuoteHead"><w:name w:val="Quote Head"/><w:basedOn w:val="Quote"/><w:pPr><w:outlineLvl w:val="0"/></w:pPr></w:style><w:style w:type="paragraph" w:styleId="Code"><w:name w:val="Code"/></w:style><w:style w:type="paragraph" w:styleId="Source"><w:name w:val="Source Code"/></w:style><w:style w:type="paragraph" w:styleId="Pre"><w:name w:val="HTML Preformatted"/></w:style><w:style w:type="paragraph" w:styleId="PreKid"><w:name w:val="Listing"/><w:basedOn w:val="Pre"/></w:style><w:style w:type="paragraph" w:styleId="Encoder"><w:name w:val="Encoder"/></w:style>"#;

fn formatted(body: &str) -> String {
    markdown_with(body, &[("styles", FORMAT_STYLES)])
}

fn run(properties: &str, text: &str) -> String {
    format!(r#"<w:r><w:rPr>{properties}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

fn styled_paragraph(style: &str, content: &str) -> String {
    format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr>{content}</w:p>"#)
}

#[test]
fn superscript_and_subscript_wrap_the_text() {
    let body = format!(
        "<w:p>{}{}{}{}</w:p>",
        run("", "H"),
        run(r#"<w:vertAlign w:val="subscript"/>"#, "2"),
        run("", "O x"),
        run(r#"<w:vertAlign w:val="superscript"/>"#, "2"),
    );

    assert_eq!(markdown(&body), "H<sub>2</sub>O x<sup>2</sup>\n");
}

#[test]
fn superscript_nests_inside_bold_italic_and_strike() {
    let body = format!(
        "<w:p>{}</w:p>",
        run(
            r#"<w:b/><w:i/><w:strike/><w:vertAlign w:val="superscript"/>"#,
            "n"
        )
    );

    assert_eq!(markdown(&body), "~~***<sup>n</sup>***~~\n");
}

#[test]
fn vertical_alignment_follows_the_character_style_chain() {
    let body = format!(
        "<w:p>{}{}{}{}</w:p>",
        run(r#"<w:rStyle w:val="Raised"/>"#, "a"),
        run(r#"<w:rStyle w:val="RaisedKid"/>"#, "b"),
        run(r#"<w:rStyle w:val="Flat"/>"#, "c"),
        run(
            r#"<w:rStyle w:val="Raised"/><w:vertAlign w:val="subscript"/>"#,
            "d"
        ),
    );

    assert_eq!(formatted(&body), "<sup>ab</sup>c<sub>d</sub>\n");
}

#[test]
fn baseline_and_unknown_alignment_turn_it_off() {
    let body = format!(
        "<w:p>{}{}{}</w:p>",
        run(r#"<w:vertAlign w:val="baseline"/>"#, "a"),
        run(r#"<w:vertAlign w:val="sideways"/>"#, "b"),
        run(
            r#"<w:rStyle w:val="Raised"/><w:vertAlign w:val="baseline"/>"#,
            "c"
        ),
    );

    assert_eq!(formatted(&body), "abc\n");
}

#[test]
fn alignment_shows_in_headings_cells_and_links() {
    let heading = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr>{}</w:p>"#,
        run(r#"<w:vertAlign w:val="superscript"/>"#, "1st")
    );
    let cell = format!(
        "<w:tbl><w:tr><w:tc><w:p>{}</w:p></w:tc></w:tr></w:tbl>",
        run(r#"<w:vertAlign w:val="subscript"/>"#, "i")
    );
    let link = format!(
        r##"<w:p><w:bookmarkStart w:id="0" w:name="top"/><w:hyperlink w:anchor="top">{}</w:hyperlink></w:p>"##,
        run(r#"<w:vertAlign w:val="superscript"/>"#, "up")
    );

    let text = markdown_with(&(heading + &cell + &link), &[("styles", STYLES)]);

    assert!(text.starts_with("# <sup>1st</sup>\n"), "{text}");
    assert!(text.contains("<sub>i</sub>"), "{text}");
    assert!(text.contains("[<sup>up</sup>](#top)"), "{text}");
}

#[test]
fn caps_show_upper_case_text() {
    let body = format!(
        "<w:p>{}{}{}</w:p>",
        run("<w:caps/>", "straße "),
        run(r#"<w:rStyle w:val="Loud"/>"#, "loud "),
        run(r#"<w:rStyle w:val="Loud"/><w:caps w:val="0"/>"#, "quiet"),
    );

    assert_eq!(formatted(&body), "STRASSE LOUD quiet\n");
}

#[test]
fn small_caps_wrap_the_text_in_a_span() {
    let body = format!(
        "<w:p>{}{}</w:p>",
        run("", "a "),
        run("<w:smallCaps/>", "small")
    );

    assert_eq!(
        formatted(&body),
        "a <span style=\"font-variant: small-caps\">small</span>\n"
    );
}

#[test]
fn a_character_style_sets_small_caps_and_val_zero_turns_it_off() {
    let body = format!(
        "<w:p>{}{}{}{}</w:p>",
        run(r#"<w:rStyle w:val="Petite"/>"#, "a "),
        run(r#"<w:rStyle w:val="PetiteKid"/>"#, "b "),
        run(
            r#"<w:rStyle w:val="Petite"/><w:smallCaps w:val="0"/>"#,
            "c "
        ),
        run(r#"<w:smallCaps w:val="false"/>"#, "d"),
    );

    assert_eq!(
        formatted(&body),
        "<span style=\"font-variant: small-caps\">a</span> b c d\n"
    );
}

#[test]
fn caps_win_over_small_caps() {
    let body = format!(
        "<w:p>{}{}{}</w:p>",
        run("<w:caps/><w:smallCaps/>", "both "),
        run(r#"<w:rStyle w:val="Loud"/>"#, "x"),
        run(r#"<w:rStyle w:val="Petite"/><w:caps/>"#, "y")
    );

    assert_eq!(formatted(&body), "BOTH XY\n");
}

#[test]
fn small_caps_sit_inside_mark_and_outside_raised_text() {
    let body = format!(
        "<w:p>{}</w:p>",
        run(
            r#"<w:b/><w:u w:val="single"/><w:highlight w:val="yellow"/><w:smallCaps/><w:vertAlign w:val="superscript"/>"#,
            "n"
        )
    );

    assert_eq!(
        formatted(&body),
        "**<u><mark><span style=\"font-variant: small-caps\"><sup>n</sup></span></mark></u>**\n"
    );
}

#[test]
fn adjacent_small_caps_runs_share_one_span() {
    let body = format!(
        "<w:p>{}{}{}</w:p>",
        run("<w:smallCaps/>", "one "),
        run(r#"<w:rStyle w:val="Petite"/>"#, "two "),
        run("", "three")
    );

    assert_eq!(
        formatted(&body),
        "<span style=\"font-variant: small-caps\">one two</span> three\n"
    );
}

#[test]
fn small_caps_in_a_table_cell_and_a_link_stay_inline() {
    let cell = format!(
        "<w:tbl><w:tr><w:tc><w:p>{}</w:p></w:tc></w:tr></w:tbl>",
        run("<w:smallCaps/>", "a|b"),
    );
    let link = format!(
        r##"<w:p><w:bookmarkStart w:id="0" w:name="here"/><w:hyperlink w:anchor="here">{}</w:hyperlink></w:p>"##,
        run("<w:smallCaps/>", "see")
    );

    assert_eq!(
        formatted(&cell),
        "| <span style=\"font-variant: small-caps\">a\\|b</span> |\n| --- |\n"
    );
    assert_eq!(
        formatted(&link),
        "<a id=\"here\"></a>[<span style=\"font-variant: small-caps\">see</span>](#here)\n"
    );
}

#[test]
fn caps_inside_a_link_are_upper_case() {
    let body = format!(
        r##"<w:p><w:bookmarkStart w:id="0" w:name="here"/><w:hyperlink w:anchor="here">{}</w:hyperlink></w:p>"##,
        run("<w:caps/>", "see here")
    );

    assert_eq!(markdown(&body), "<a id=\"here\"></a>[SEE HERE](#here)\n");
}

#[test]
fn quote_paragraphs_become_one_block_quote() {
    let body = styled_paragraph("Quote", &run("", "first"))
        + &styled_paragraph("Sharp", &run("", "second"))
        + &p("after");

    assert_eq!(formatted(&body), "> first\n>\n> second\n\nafter\n");
}

#[test]
fn a_quote_keeps_its_line_breaks() {
    let body = styled_paragraph(
        "Quote",
        &format!("{}<w:r><w:br/></w:r>{}", run("", "one"), run("", "two")),
    );

    assert_eq!(formatted(&body), "> one\\\n> two\n");
}

#[test]
fn a_quote_style_does_not_make_a_heading_or_list_item_a_quote() {
    let body = styled_paragraph("QuoteHead", &run("", "head"))
        + r#"<w:p><w:pPr><w:pStyle w:val="Quote"/><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>item</w:t></w:r></w:p>"#;

    let text = markdown_with(
        &body,
        &[("styles", FORMAT_STYLES), ("numbering", NUMBERING)],
    );

    assert_eq!(text, "# head\n\n- item\n");
}

#[test]
fn a_code_character_style_makes_a_code_span() {
    let body = format!(
        "<w:p>{}{}{}{}</w:p>",
        run("", "call "),
        run(r#"<w:rStyle w:val="CodeChar"/>"#, "a_b"),
        run(r#"<w:rStyle w:val="HtmlCode"/><w:b/>"#, "*()"),
        run(r#"<w:rStyle w:val="Decoder"/>"#, " plain"),
    );

    assert_eq!(formatted(&body), "call `a_b*()` plain\n");
}

#[test]
fn a_code_span_uses_a_longer_backtick_run_than_its_text() {
    let body = format!(
        "<w:p>{}{}</w:p>",
        run(r#"<w:rStyle w:val="CodeChar"/>"#, "a``b`c"),
        run(r#"<w:rStyle w:val="CodeChar"/>"#, " `"),
    );

    assert_eq!(formatted(&body), "``` a``b`c ` ```\n");
}

#[test]
fn consecutive_code_paragraphs_form_one_fenced_block() {
    let body = p("before")
        + &styled_paragraph("Code", &run("<w:b/>", "let a = 1;"))
        + &styled_paragraph("Source", &run("", "\tb ~ *c* | $d"))
        + &styled_paragraph("PreKid", "")
        + &styled_paragraph("Pre", &run("", "end"))
        + &p("after");

    assert_eq!(
        formatted(&body),
        "before\n\n```\nlet a = 1;\n\tb ~ *c* | $d\n\nend\n```\n\nafter\n"
    );
}

#[test]
fn a_code_block_holding_three_backticks_gets_a_longer_fence() {
    let body = styled_paragraph("Code", &run("", "```rust"))
        + &styled_paragraph("Code", &run("", "x"))
        + &styled_paragraph("Code", &run("", "```"));

    assert_eq!(formatted(&body), "````\n```rust\nx\n```\n````\n");
}

#[test]
fn a_code_line_break_stays_inside_the_block() {
    let body = styled_paragraph(
        "Code",
        &format!("{}<w:r><w:br/></w:r>{}", run("", "a"), run("", "b")),
    );

    assert_eq!(formatted(&body), "```\na\nb\n```\n");
}

#[test]
fn a_run_font_set_directly_decides_code_over_its_style() {
    let body = format!(
        "<w:p>{}{}{}{}</w:p>",
        run("", "run "),
        run(
            r#"<w:rFonts w:ascii="Consolas" w:hAnsi="Consolas"/>"#,
            "ls -la"
        ),
        run(r#"<w:rFonts w:ascii="Georgia"/>"#, " now"),
        run(
            r#"<w:rStyle w:val="CodeChar"/><w:rFonts w:ascii="Georgia"/>"#,
            " plain",
        ),
    );

    assert_eq!(formatted(&body), "run `ls -la` now plain\n");
}

#[test]
fn a_style_without_the_word_code_is_not_code() {
    let body = styled_paragraph("Encoder", &run("", "plain"));

    assert_eq!(formatted(&body), "plain\n");
}

#[test]
fn dollar_signs_are_escaped_in_text() {
    assert_eq!(markdown(&p("$5 and $6")), "\\$5 and \\$6\n");
}

const MATH_NS: &str = r#"xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math""#;

fn math_run(text: &str) -> String {
    format!("<m:r><m:t>{text}</m:t></m:r>")
}

#[test]
fn inline_math_is_dollar_delimited_latex() {
    let body = format!(
        r#"<w:p><w:r><w:t>Let </w:t></w:r><m:oMath {MATH_NS}><m:sSup><m:e>{}</m:e><m:sup>{}</m:sup></m:sSup></m:oMath><w:r><w:t> be</w:t></w:r></w:p>"#,
        math_run("x"),
        math_run("2"),
    );

    assert_eq!(markdown(&body), "Let $x^{2}$ be\n");
}

#[test]
fn display_math_in_a_paragraph_splits_the_text_around_it() {
    let body = format!(
        r#"<w:p><w:r><w:t>before</w:t></w:r><m:oMathPara {MATH_NS}><m:oMath>{}</m:oMath></m:oMathPara><w:r><w:t>after</w:t></w:r></w:p>"#,
        math_run("a=b"),
    );

    assert_eq!(markdown(&body), "before\n\n$$\na=b\n$$\n\nafter\n");
}

#[test]
fn a_paragraph_of_only_display_math_is_just_the_block() {
    let body = format!(
        r#"<w:p><m:oMathPara {MATH_NS}><m:oMath>{}</m:oMath><m:oMath>{}</m:oMath></m:oMathPara></w:p>"#,
        math_run("a"),
        math_run("b"),
    );

    assert_eq!(markdown(&body), "$$\na \\\\ b\n$$\n");
}

#[test]
fn display_math_directly_in_the_body_is_kept() {
    let body = format!(
        r#"<m:oMathPara {MATH_NS}><m:oMath>{}</m:oMath></m:oMathPara>{}"#,
        math_run("E=mc"),
        p("after"),
    );

    assert_eq!(markdown(&body), "$$\nE=mc\n$$\n\nafter\n");
}

#[test]
fn display_math_in_a_table_cell_is_inline_with_escaped_bars() {
    let body = format!(
        r#"<w:tbl><w:tr><w:tc><m:oMathPara {MATH_NS}><m:oMath>{}</m:oMath></m:oMathPara></w:tc><w:tc>{}</w:tc></w:tr></w:tbl>"#,
        math_run("a|b"),
        p("x"),
    );

    assert!(markdown(&body).contains("| $a\\|b$ |"));
}

#[test]
fn display_math_in_a_list_item_stays_in_the_item() {
    let item = |content: &str| {
        format!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="2"/></w:numPr></w:pPr>{content}</w:p>"#
        )
    };
    let display = |text: &str| {
        format!(
            r#"<m:oMathPara {MATH_NS}><m:oMath>{}</m:oMath></m:oMathPara>"#,
            math_run(text)
        )
    };
    let body = format!(
        "{}{}{}",
        item(&format!(
            "<w:r><w:t>energy is</w:t><w:br/></w:r>{}<w:r><w:t>for mass</w:t></w:r>",
            display("E=mc")
        )),
        item(&display("a=b")),
        item("<w:r><w:t>last</w:t></w:r>"),
    );

    assert_eq!(
        markdown_with(&body, &[("styles", STYLES), ("numbering", NUMBERING)]),
        "1. energy is\n\n   $$\n   E=mc\n   $$\n\n   for mass\n2. $$\n   a=b\n   $$\n3. last\n"
    );
}

#[test]
fn a_link_to_a_bookmark_lands_on_its_anchor() {
    let body = r#"<w:p><w:hyperlink w:anchor="_Toc1"><w:r><w:t>Target</w:t></w:r></w:hyperlink><w:r><w:t xml:space="preserve"> and </w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> HYPERLINK \l "Note" </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>note</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r><w:r><w:t xml:space="preserve"> and </w:t></w:r><w:hyperlink w:anchor="missing"><w:r><w:t>nowhere</w:t></w:r></w:hyperlink></w:p><w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:bookmarkStart w:id="1" w:name="_Toc1"/><w:r><w:t>Target</w:t></w:r><w:bookmarkEnd w:id="1"/></w:p><w:p><w:bookmarkStart w:id="2" w:name="_GoBack"/><w:bookmarkStart w:id="3" w:name="Note"/><w:r><w:t>Body</w:t></w:r></w:p>"#;

    assert_eq!(
        markdown_with(body, &[("styles", STYLES)]),
        "[Target](#_Toc1) and [note](#Note) and nowhere\n\n# <a id=\"_Toc1\"></a>Target\n\n<a id=\"Note\"></a>Body\n"
    );
}

#[test]
fn list_depth_follows_the_level_when_indentation_is_the_same() {
    let numbering = r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/><w:pPr><w:ind w:start="0" w:hanging="0"/></w:pPr></w:lvl><w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="lowerLetter"/><w:lvlText w:val="%2)"/><w:pPr><w:ind w:start="0" w:hanging="0"/></w:pPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#;
    let body = [
        numbered(1, 0, "first"),
        numbered(1, 1, "sub"),
        numbered(1, 0, "second"),
    ]
    .concat();

    assert_eq!(
        markdown_with(&body, &[("numbering", numbering)]),
        "1. first\n   - a) sub\n2. second\n"
    );
}

#[test]
fn levels_compare_only_within_one_list_definition() {
    let numbering = r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/><w:pPr><w:ind w:left="360"/></w:pPr></w:lvl><w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="o"/><w:pPr><w:ind w:left="720"/></w:pPr></w:lvl></w:abstractNum><w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="o"/><w:pPr><w:ind w:left="720"/></w:pPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num>"#;
    let body = [
        numbered(1, 0, "top"),
        numbered(1, 1, "level one"),
        numbered(2, 0, "other list"),
        numbered(1, 1, "level one again"),
        numbered(2, 0, "other again"),
    ]
    .concat();

    assert_eq!(
        markdown_with(&body, &[("numbering", numbering)]),
        "1. top\n   - level one\n   - other list\n   - level one again\n   - other again\n"
    );
}

#[test]
fn bookmarks_around_tables_and_cross_references_link_up() {
    let body = r#"<w:p><w:r><w:t xml:space="preserve">See </w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> REF _Ref200 \h </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>Table 1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r><w:r><w:t xml:space="preserve"> and </w:t></w:r><w:hyperlink w:anchor="본문"><w:r><w:t>본문</w:t></w:r></w:hyperlink><w:r><w:t xml:space="preserve"> and </w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> REF _Ref300 </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>plain</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p><w:bookmarkStart w:id="1" w:name="_Ref200"/><w:tbl><w:tr><w:tc><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:bookmarkEnd w:id="1"/><w:p><w:bookmarkStart w:id="2" w:name="본문"/><w:r><w:t>Body</w:t></w:r></w:p>"#;

    assert_eq!(
        markdown(body),
        "See [Table 1](#_Ref200) and [본문](#본문) and plain\n\n<a id=\"_Ref200\"></a>\n\n| cell |\n| --- |\n\n<a id=\"본문\"></a>Body\n"
    );
}

#[test]
fn a_table_of_contents_entry_drops_its_page_number() {
    let body = r#"<w:p><w:hyperlink w:anchor="_Toc1"><w:r><w:t>Intro</w:t></w:r><w:r><w:tab/></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGEREF _Toc1 \h </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>3</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:hyperlink></w:p><w:p><w:hyperlink w:anchor="_Toc1"><w:r><w:t xml:space="preserve">Step	two</w:t></w:r></w:hyperlink></w:p><w:p><w:bookmarkStart w:id="1" w:name="_Toc1"/><w:r><w:t>Intro</w:t></w:r></w:p>"#;

    assert_eq!(
        markdown(body),
        "[Intro](#_Toc1)\n\n[Step\ttwo](#_Toc1)\n\n<a id=\"_Toc1\"></a>Intro\n"
    );
}

#[test]
fn a_drop_cap_joins_the_paragraph_it_starts() {
    let frame = |kind: &str| {
        format!(r#"<w:pPr><w:framePr w:dropCap="{kind}" w:lines="3" w:wrap="around"/></w:pPr>"#)
    };
    let body = format!(
        r#"<w:p>{}<w:r><w:t>O</w:t></w:r></w:p><w:p><w:r><w:t>nce upon a time.</w:t></w:r></w:p><w:p>{}<w:r><w:t>T</w:t></w:r></w:p><w:tbl><w:tr><w:tc><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p><w:pPr><w:framePr w:dropCap="none"/></w:pPr><w:r><w:t>Framed</w:t></w:r></w:p><w:p>{}<w:r><w:t>E</w:t></w:r></w:p>"#,
        frame("drop"),
        frame("margin"),
        frame("drop"),
    );

    assert_eq!(
        markdown(&body),
        "Once upon a time.\n\nT\n\n| cell |\n| --- |\n\nFramed\n\nE\n"
    );
}

#[test]
fn a_drop_cap_keeps_its_page_break_and_section_end() {
    let cap = |text: &str, before: &str, after: &str| {
        format!(
            r#"<w:p><w:pPr><w:framePr w:dropCap="drop" w:lines="3"/>{after}</w:pPr><w:r>{before}<w:t>{text}</w:t></w:r></w:p>"#
        )
    };
    let body = format!(
        "{}{}{}{}<w:p/>{}",
        p("first"),
        cap("N", "<w:lastRenderedPageBreak/>", ""),
        p("ext"),
        cap(
            "E",
            "",
            r#"<w:sectPr><w:type w:val="nextPage"/></w:sectPr>"#
        ),
        p("nd"),
    );

    assert_eq!(
        markdown(&body),
        "<!-- page 1 -->\n\nfirst\n\n<!-- page 2 -->\n\nNext\n\n<!-- page 3 -->\n\nEnd\n"
    );
}

#[test]
fn a_symbol_in_a_symbol_font_shows_its_unicode_glyph() {
    let body = r#"<w:p><w:r><w:sym w:font="Wingdings" w:char="F0FE"/><w:sym w:font="Symbol" w:char="F061"/><w:sym w:font="wingdings" w:char="F0A8"/><w:sym w:font="Symbol" w:char="F060"/><w:sym w:font="Arial" w:char="F061"/></w:r></w:p>"#;

    assert_eq!(markdown(body), "\u{2611}\u{3b1}\u{2610}\n");
}

#[test]
fn text_in_a_symbol_font_is_mapped_to_unicode() {
    let wingdings = r#"<w:rFonts w:ascii="Wingdings" w:hAnsi="Wingdings"/>"#;
    let symbol = r#"<w:rFonts w:ascii="Symbol"/>"#;
    let body = format!(
        "<w:p>{}{}{}{}</w:p>",
        run(wingdings, "&#xF0FE;&#xF0C0;x"),
        run(symbol, "ab&#x20AC;"),
        run(symbol, "&#xF067;"),
        run(r#"<w:rFonts w:ascii="Calibri"/>"#, "ab"),
    );

    assert_eq!(markdown(&body), "\u{2611}\u{3b1}\u{3b2}\u{20ac}\u{3b3}ab\n");
}

const DIAGRAM_NS: &str = r#"xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;
const CHART_NS: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;
const DIAGRAM_RELATIONSHIP: &str = r#"<Relationship Id="rIdDgm" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramData" Target="diagrams/data1.xml"/>"#;
const CHART_RELATIONSHIP: &str = r#"<Relationship Id="rIdChart" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" Target="charts/chart1.xml"/>"#;

fn diagram_drawing(id: &str) -> String {
    run_of(&drawing(
        "inline",
        "",
        &format!(
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/diagram"><dgm:relIds xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" r:dm="{id}"/></a:graphicData></a:graphic>"#
        ),
    ))
}

fn chart_drawing(id: &str) -> String {
    run_of(&drawing(
        "inline",
        "",
        &format!(
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="{id}"/></a:graphicData></a:graphic>"#
        ),
    ))
}

fn diagram_part(content: &str) -> String {
    format!(r#"<dgm:dataModel {DIAGRAM_NS}>{content}</dgm:dataModel>"#)
}

fn diagram_point(id: &str, kind: &str, text: &str) -> String {
    let kind = if kind.is_empty() {
        String::new()
    } else {
        format!(r#" type="{kind}""#)
    };
    format!(
        r#"<dgm:pt modelId="{id}"{kind}><dgm:t><a:bodyPr/><a:p><a:r><a:t>{text}</a:t></a:r></a:p></dgm:t></dgm:pt>"#
    )
}

fn connection(source: &str, destination: &str, order: &str) -> String {
    format!(r#"<dgm:cxn srcId="{source}" destId="{destination}" srcOrd="{order}"/>"#)
}

fn chart_part(chart: &str) -> String {
    format!(r#"<c:chartSpace {CHART_NS}><c:chart>{chart}</c:chart></c:chartSpace>"#)
}

fn series(name: &str, categories: &str, values: &str) -> String {
    format!(
        r#"<c:ser><c:tx><c:strRef><c:strCache><c:pt idx="0"><c:v>{name}</c:v></c:pt></c:strCache></c:strRef></c:tx><c:cat><c:strRef><c:strCache>{categories}</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:numCache>{values}</c:numCache></c:numRef></c:val></c:ser>"#
    )
}

fn point(index: &str, value: &str) -> String {
    format!(r#"<c:pt idx="{index}"><c:v>{value}</c:v></c:pt>"#)
}

fn markdown_with_graphic(body: &str, relationship: &str, path: &str, part: &str) -> String {
    markdown_with(body, &[("rels", relationship), (path, part)])
}

#[test]
fn a_diagram_becomes_a_nested_list_after_its_paragraph() {
    let points = [
        diagram_point("doc", "doc", ""),
        diagram_point("a", "", "Alpha"),
        diagram_point("b", "node", "Beta"),
        diagram_point("c", "", "Gamma"),
        diagram_point("d", "", "Delta"),
        diagram_point("e", "asst", "Aide"),
        diagram_point("f", "future", "Kept"),
        diagram_point("t", "sibTrans", "Hidden"),
        diagram_point("u", "parTrans", "Hidden"),
        diagram_point("p", "pres", "Hidden too"),
    ]
    .concat();
    let connections = [
        connection("doc", "b", "1"),
        connection("doc", "a", "0"),
        connection("a", "c", "0"),
        connection("c", "d", "0"),
        connection("d", "a", "0"),
        connection("a", "e", "1"),
        connection("b", "f", "0"),
        connection("a", "t", "2"),
        connection("a", "u", "3"),
        r#"<dgm:cxn srcId="a" destId="p" type="presOf" srcOrd="0"/>"#.to_string(),
    ]
    .concat();
    let part = diagram_part(&format!(
        "<dgm:ptLst>{points}</dgm:ptLst><dgm:cxnLst>{connections}</dgm:cxnLst>"
    ));

    assert_eq!(
        markdown_with_graphic(
            &diagram_drawing("rIdDgm"),
            DIAGRAM_RELATIONSHIP,
            "word/diagrams/data1.xml",
            &part
        ),
        "- Alpha\n  - Gamma\n    - Delta\n  - Aide\n- Beta\n  - Kept\n"
    );
}

#[test]
fn diagram_points_without_text_keep_the_depth_of_their_children() {
    let points = [
        diagram_point("doc", "doc", ""),
        diagram_point("a", "", ""),
        diagram_point("b", "", "Inner"),
        diagram_point("x", "", "Loose"),
    ]
    .concat();
    let connections = [connection("doc", "a", "0"), connection("a", "b", "0")].concat();
    let part = diagram_part(&format!(
        "<dgm:ptLst>{points}</dgm:ptLst><dgm:cxnLst>{connections}</dgm:cxnLst>"
    ));

    let document = read_docx(&docx_with(
        &diagram_drawing("rIdDgm"),
        &[
            ("rels", DIAGRAM_RELATIONSHIP),
            ("word/diagrams/data1.xml", &part),
        ],
    ));

    let depths: Vec<u8> = document
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Paragraph(Paragraph {
                role: Role::ListItem { depth, .. },
                ..
            }) => Some(*depth),
            _ => None,
        })
        .collect();
    assert_eq!(depths, [1, 0]);
}

#[test]
fn a_diagram_part_is_rendered_once_however_many_drawings_use_it() {
    let points = [
        diagram_point("doc", "doc", ""),
        diagram_point("a", "", "Alpha"),
    ]
    .concat();
    let part = diagram_part(&format!(
        "<dgm:ptLst>{points}</dgm:ptLst><dgm:cxnLst>{}</dgm:cxnLst>",
        connection("doc", "a", "0")
    ));
    let body = diagram_drawing("rIdDgm") + &diagram_drawing("rIdDgm");

    assert_eq!(
        markdown_with_graphic(
            &body,
            DIAGRAM_RELATIONSHIP,
            "word/diagrams/data1.xml",
            &part
        ),
        "- Alpha\n"
    );
}

#[test]
fn a_bar_chart_becomes_a_title_and_a_table() {
    let first = series(
        "Sales",
        &(point("0", "North") + &point("2", "West") + &point("1", "South")),
        &(point("0", "1.5") + &point("1", "2")),
    );
    let second = series(
        "",
        &(point("0", "North") + &point("1", "South")),
        &(point("2", "7") + &point("0", "3")),
    );
    let part = chart_part(&format!(
        r#"<c:title><c:tx><c:rich><a:p><a:r><a:t>Revenue</a:t></a:r></a:p><a:p><a:r><a:t>by region</a:t></a:r></a:p></c:rich></c:tx></c:title><c:plotArea><c:barChart>{first}{second}</c:barChart></c:plotArea>"#
    ));

    assert_eq!(
        markdown_with_graphic(
            &chart_drawing("rIdChart"),
            CHART_RELATIONSHIP,
            "word/charts/chart1.xml",
            &part
        ),
        "**Revenue by region**\n\n|  | Sales | Series 2 |\n| --- | --- | --- |\n| North | 1.5 | 3 |\n| South | 2 |\n| West |  | 7 |\n"
    );
}

fn axis(kind: &str, extra: &str, title: &str) -> String {
    format!(
        r#"<c:{kind}><c:axId val="1"/>{extra}<c:title><c:tx><c:rich><a:p><a:r><a:t>{title}</a:t></a:r></a:p></c:rich></c:tx></c:title></c:{kind}>"#
    )
}

fn chart_markdown(part: &str) -> String {
    markdown_with_graphic(
        &chart_drawing("rIdChart"),
        CHART_RELATIONSHIP,
        "word/charts/chart1.xml",
        part,
    )
}

#[test]
fn axis_titles_head_the_category_column_and_follow_the_table() {
    let one = series("Sales", &point("0", "North"), &point("0", "4"));
    let part = chart_part(&format!(
        "<c:plotArea><c:barChart>{one}</c:barChart>{}{}{}{}</c:plotArea>",
        axis("catAx", "", "Region"),
        axis("valAx", r#"<c:axPos val="l"/>"#, "Units"),
        axis("valAx", r#"<c:delete val="1"/>"#, "Hidden"),
        axis("serAx", "", "Year"),
    ));

    assert_eq!(
        chart_markdown(&part),
        "| Region | Sales |\n| --- | --- |\n| North | 4 |\n\n*Value axis:* Units\n\n*Series axis:* Year\n"
    );
}

#[test]
fn a_chart_without_series_still_names_its_category_axis() {
    let part = chart_part(&format!(
        "<c:plotArea><c:barChart/>{}{}</c:plotArea>",
        axis("catAx", "", "Region"),
        axis("valAx", "", "Units"),
    ));

    assert_eq!(
        chart_markdown(&part),
        "*Category axis:* Region\n\n*Value axis:* Units\n"
    );
}

#[test]
fn a_scatter_chart_puts_its_horizontal_value_axis_over_the_x_column() {
    let one = format!(
        r#"<c:ser><c:tx><c:v>Fit</c:v></c:tx><c:xVal><c:numRef><c:numCache>{}</c:numCache></c:numRef></c:xVal><c:yVal><c:numRef><c:numCache>{}</c:numCache></c:numRef></c:yVal></c:ser>"#,
        point("0", "1"),
        point("0", "9")
    );
    let part = chart_part(&format!(
        "<c:plotArea><c:scatterChart>{one}</c:scatterChart>{}{}</c:plotArea>",
        axis("valAx", r#"<c:axPos val="l"/>"#, "Speed"),
        axis("valAx", r#"<c:axPos val="b"/>"#, "Time"),
    ));

    assert_eq!(
        chart_markdown(&part),
        "| Time | Fit |\n| --- | --- |\n| 1 | 9 |\n\n*Value axis:* Speed\n"
    );
}

#[test]
fn a_multi_level_category_names_its_outer_group_on_the_first_leaf() {
    let categories = [
        "<c:lvl>",
        &point("2", "NY"),
        &point("0", "LA"),
        &point("1", "SF"),
        "</c:lvl><c:lvl>",
        &point("0", "West"),
        &point("2", "East"),
        "</c:lvl><c:lvl>",
        &point("0", "US"),
        &point("9", "Lost"),
        "</c:lvl>",
    ]
    .concat();
    let part = chart_part(&format!(
        r#"<c:plotArea><c:barChart><c:ser><c:cat><c:multiLvlStrRef><c:multiLvlStrCache>{categories}</c:multiLvlStrCache></c:multiLvlStrRef></c:cat><c:val><c:numRef><c:numCache>{}</c:numCache></c:numRef></c:val></c:ser></c:barChart></c:plotArea>"#,
        point("0", "1") + &point("1", "2") + &point("2", "3")
    ));

    assert_eq!(
        markdown_with_graphic(
            &chart_drawing("rIdChart"),
            CHART_RELATIONSHIP,
            "word/charts/chart1.xml",
            &part
        ),
        "|  | Series 1 |\n| --- | --- |\n| US / West / LA | 1 |\n| SF | 2 |\n| East / NY | 3 |\n"
    );
}

#[test]
fn a_chart_title_can_come_from_a_string_cache() {
    let part = chart_part(
        r#"<c:title><c:tx><c:strRef><c:strCache><c:pt idx="0"><c:v>Cached</c:v></c:pt></c:strCache></c:strRef></c:tx></c:title>"#,
    );

    assert_eq!(
        markdown_with_graphic(
            &chart_drawing("rIdChart"),
            CHART_RELATIONSHIP,
            "word/charts/chart1.xml",
            &part
        ),
        "**Cached**\n"
    );
}

#[test]
fn a_hostile_chart_index_allocates_one_row() {
    let part = chart_part(&format!(
        "<c:plotArea><c:lineChart>{}</c:lineChart></c:plotArea>",
        series(
            "S",
            &point("4000000000", "late"),
            &(point("4000000000", "9") + &point("99999999999999999999999", "skipped")),
        )
    ));

    assert_eq!(
        markdown_with_graphic(
            &chart_drawing("rIdChart"),
            CHART_RELATIONSHIP,
            "word/charts/chart1.xml",
            &part
        ),
        "|  | S |\n| --- | --- |\n| late | 9 |\n"
    );
}

#[test]
fn a_missing_chart_part_leaves_only_the_image() {
    assert_eq!(
        markdown_with(&chart_drawing("rIdChart"), &[("rels", CHART_RELATIONSHIP)]),
        markdown(&chart_drawing("rIdNone"))
    );
}

#[test]
fn a_chart_in_a_header_is_read() {
    let part = chart_part(&format!(
        "<c:plotArea><c:pieChart>{}</c:pieChart></c:plotArea>",
        series("S", &point("0", "A"), &point("0", "5"))
    ));
    let header = chart_drawing("rIdChart");
    let relationships = CHART_RELATIONSHIP;
    let section =
        r#"<w:sectPr><w:headerReference w:type="default" r:id="rId-header1"/></w:sectPr>"#;
    let document = read_docx(&docx_with(
        &format!("{}{section}", p("body")),
        &[
            ("header1", &header),
            ("header1-rels", relationships),
            ("word/charts/chart1.xml", &part),
        ],
    ));

    let running = document.running.first().unwrap();
    let table = running
        .iter()
        .find_map(|block| match block {
            Block::Table(table) => Some(table),
            _ => None,
        })
        .unwrap();
    assert_eq!(table.rows.len(), 2);
}

#[test]
fn ruby_text_shows_its_reading_guide() {
    let ruby = |base: &str, reading: &str| {
        format!(
            r#"<w:r><w:ruby><w:rubyPr><w:hps w:val="11"/></w:rubyPr><w:rt><w:r><w:t>{reading}</w:t></w:r></w:rt><w:rubyBase><w:r><w:t>{base}</w:t></w:r></w:rubyBase></w:ruby></w:r>"#
        )
    };
    let body = format!(
        "<w:p>{}{}{}</w:p><w:tbl><w:tr><w:tc><w:p>{}</w:p></w:tc></w:tr></w:tbl>",
        ruby("東京", "とうきょう"),
        ruby("に", ""),
        ruby("&lt;x&gt;", "*"),
        ruby("a|b", "c"),
    );

    assert_eq!(
        markdown(&body),
        "<ruby>東京<rt>とうきょう</rt></ruby>に<ruby>\\<x\\><rt>\\*</rt></ruby>\n\n| <ruby>a\\|b<rt>c</rt></ruby> |\n| --- |\n"
    );
}

#[test]
fn ruby_base_reads_symbols_and_tabs_like_any_run() {
    let body = r#"<w:p><w:r><w:ruby><w:rt><w:r><w:t>r</w:t></w:r></w:rt><w:rubyBase><w:r><w:rPr><w:rFonts w:ascii="Wingdings"/></w:rPr><w:t>&#xF0FC;</w:t></w:r><w:r><w:sym w:font="Symbol" w:char="F061"/><w:tab/><w:t>&#xE000;b</w:t></w:r></w:rubyBase></w:ruby></w:r></w:p>"#;

    assert_eq!(
        markdown(body),
        "<ruby>\u{2713}\u{3b1}\tb<rt>r</rt></ruby>\n"
    );
}

#[test]
fn run_content_outside_a_run_is_read_as_if_in_one() {
    let body = r#"<w:p><w:hyperlink w:anchor="top"><w:r><w:t>before</w:t></w:r><w:br/><w:r><w:t>after</w:t></w:r></w:hyperlink><w:tab/><w:t>loose</w:t></w:p>"#;

    assert_eq!(markdown(body), "before\\\nafter\tloose\n");
}

#[test]
fn a_rendered_page_break_after_a_manual_one_is_the_same_page() {
    let body = r#"<w:p><w:r><w:t>one</w:t><w:br w:type="page"/></w:r></w:p><w:p><w:r><w:lastRenderedPageBreak/><w:br w:type="page"/></w:r></w:p><w:p><w:r><w:lastRenderedPageBreak/><w:t>three</w:t></w:r></w:p>"#;

    assert_eq!(
        markdown(body),
        "<!-- page 1 -->\n\none\n\n<!-- page 3 -->\n\nthree\n"
    );
}

fn paged(text: &str) -> String {
    format!(
        r#"<w:p><w:r><w:t xml:space="preserve">{text} </w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>0</w:t></w:r></w:fldSimple></w:p>"#
    )
}

fn chapter_heading(text: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:numPr><w:ilvl w:val="0"/><w:numId w:val="2"/></w:numPr></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
    )
}

fn page_break() -> &'static str {
    r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#
}

#[test]
fn a_section_reads_its_start_from_its_own_type() {
    let body = p("a")
        + &section_end("")
        + &p("b")
        + &section_end(r#"<w:type w:val="continuous"/>"#)
        + &p("c")
        + &section_end(r#"<w:type w:val="oddPage"/>"#)
        + &p("d")
        + &final_section(r#"<w:type w:val="evenPage"/>"#);

    let document = read_docx(&docx(&body));

    let starts: Vec<SectionStart> = document
        .sections
        .iter()
        .map(|section| section.start)
        .collect();
    assert_eq!(
        starts,
        vec![
            SectionStart::NextPage,
            SectionStart::Continuous,
            SectionStart::OddPage,
            SectionStart::EvenPage
        ]
    );
}

#[test]
fn an_odd_page_section_break_skips_a_page_to_reach_an_odd_number() {
    let body = paged("a")
        + &section_end("")
        + &paged("b")
        + &final_section(r#"<w:type w:val="oddPage"/>"#);

    assert_eq!(
        markdown(&body),
        "<!-- page 1 -->\n\na 1\n\n<!-- page 3 -->\n\nb 3\n"
    );
}

#[test]
fn an_odd_page_section_break_after_an_even_page_adds_no_blank_page() {
    let body = paged("a")
        + page_break()
        + &paged("b")
        + &section_end("")
        + &paged("c")
        + &final_section(r#"<w:type w:val="oddPage"/>"#);

    assert_eq!(
        markdown(&body),
        "<!-- page 1 -->\n\na 1\n\n<!-- page 2 -->\n\nb 2\n\n<!-- page 3 -->\n\nc 3\n"
    );
}

#[test]
fn an_even_page_section_break_follows_the_page_after_the_last_odd_one() {
    let body = paged("a")
        + &section_end("")
        + &paged("b")
        + &section_end(r#"<w:type w:val="evenPage"/>"#)
        + &paged("c")
        + &final_section(r#"<w:type w:val="evenPage"/>"#);

    assert_eq!(
        markdown(&body),
        "<!-- page 1 -->\n\na 1\n\n<!-- page 2 -->\n\nb 2\n\n<!-- page 4 -->\n\nc 4\n"
    );
}

#[test]
fn a_page_number_restart_decides_the_parity_of_an_odd_page_break() {
    let kept = paged("a")
        + &section_end("")
        + &paged("b")
        + &final_section(r#"<w:type w:val="oddPage"/><w:pgNumType w:start="5"/>"#);
    let skipped = paged("a")
        + &section_end("")
        + &paged("b")
        + &final_section(r#"<w:type w:val="oddPage"/><w:pgNumType w:start="2"/>"#);

    assert_eq!(
        markdown(&kept),
        "<!-- page 1 -->\n\na 1\n\n<!-- page 2 -->\n\nb 5\n"
    );
    assert_eq!(
        markdown(&skipped),
        "<!-- page 1 -->\n\na 1\n\n<!-- page 3 -->\n\nb 2\n"
    );
}

fn counted(text: &str) -> String {
    format!(
        r#"<w:p><w:r><w:t xml:space="preserve">{text} </w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>0</w:t></w:r></w:fldSimple><w:r><w:t xml:space="preserve"> </w:t></w:r><w:fldSimple w:instr=" SECTIONPAGES "><w:r><w:t>0</w:t></w:r></w:fldSimple><w:r><w:t xml:space="preserve"> </w:t></w:r><w:fldSimple w:instr=" NUMPAGES "><w:r><w:t>0</w:t></w:r></w:fldSimple></w:p>"#
    )
}

#[test]
fn the_parity_blank_page_counts_in_the_previous_section() {
    let body = counted("a")
        + &section_end("")
        + &counted("b")
        + &final_section(r#"<w:type w:val="oddPage"/>"#);

    assert_eq!(
        markdown(&body),
        "<!-- page 1 -->\n\na 1 2 3\n\n<!-- page 3 -->\n\nb 3 1 3\n"
    );
}

#[test]
fn a_restart_applies_to_the_first_real_page_after_the_parity_blank_page() {
    let body = counted("a")
        + page_break()
        + &counted("b")
        + &section_end("")
        + &counted("c")
        + &final_section(r#"<w:type w:val="oddPage"/><w:pgNumType w:start="3"/>"#);
    let skipped = counted("a")
        + page_break()
        + &counted("b")
        + &section_end("")
        + &counted("c")
        + &final_section(r#"<w:type w:val="oddPage"/><w:pgNumType w:start="2"/>"#);

    assert_eq!(
        markdown(&body),
        "<!-- page 1 -->\n\na 1 2 3\n\n<!-- page 2 -->\n\nb 2 2 3\n\n<!-- page 3 -->\n\nc 3 1 3\n"
    );
    assert_eq!(
        markdown(&skipped),
        "<!-- page 1 -->\n\na 1 3 4\n\n<!-- page 2 -->\n\nb 2 3 4\n\n<!-- page 4 -->\n\nc 2 1 4\n"
    );
}

#[test]
fn a_continuous_section_adds_no_page_and_no_parity_page() {
    let body = paged("a")
        + &section_end("")
        + &paged("b")
        + &final_section(r#"<w:type w:val="continuous"/>"#);

    assert_eq!(markdown(&body), "a 1\n\nb 1\n");
}

#[test]
fn a_page_number_shows_the_chapter_of_the_latest_numbered_heading() {
    let body = chapter_heading("One")
        + &paged("a")
        + page_break()
        + &paged("b")
        + &chapter_heading("Two")
        + &paged("c")
        + page_break()
        + &paged("d")
        + &final_section(r#"<w:pgNumType w:chapStyle="1" w:chapSep="colon"/>"#);

    assert_eq!(
        markdown_with(&body, &[("styles", STYLES), ("numbering", NUMBERING)]),
        "<!-- page 1 -->\n\n# 1. One\n\na 1:1\n\n<!-- page 2 -->\n\nb 2:2\n\n# 2. Two\n\nc 2:2\n\n<!-- page 3 -->\n\nd 2:3\n"
    );
}

#[test]
fn a_chapter_separator_defaults_to_a_hyphen_and_has_four_other_forms() {
    let separators = [
        ("", "1-1"),
        ("hyphen", "1-1"),
        ("period", "1.1"),
        ("colon", "1:1"),
        ("emDash", "1\u{2014}1"),
        ("enDash", "1\u{2013}1"),
        ("other", "1-1"),
    ];
    for (name, expected) in separators {
        let attribute = if name.is_empty() {
            String::new()
        } else {
            format!(r#" w:chapSep="{name}""#)
        };
        let body = chapter_heading("One")
            + &paged("a")
            + &final_section(&format!(r#"<w:pgNumType w:chapStyle="1"{attribute}/>"#));

        assert_eq!(
            markdown_with(&body, &[("styles", STYLES), ("numbering", NUMBERING)]),
            format!("# 1. One\n\na {expected}\n")
        );
    }
}

#[test]
fn a_page_number_without_a_chapter_style_or_heading_shows_only_the_page() {
    let plain = chapter_heading("One") + &paged("a") + &final_section("");
    let before = paged("a") + &final_section(r#"<w:pgNumType w:chapStyle="1"/>"#);
    let past =
        chapter_heading("One") + &paged("a") + &final_section(r#"<w:pgNumType w:chapStyle="7"/>"#);
    let parts = [("styles", STYLES), ("numbering", NUMBERING)];

    assert_eq!(markdown_with(&plain, &parts), "# 1. One\n\na 1\n");
    assert_eq!(markdown_with(&before, &parts), "a 1\n");
    assert_eq!(markdown_with(&past, &parts), "# 1. One\n\na 1\n");
}

#[test]
fn a_chapter_label_is_cut_to_a_bounded_length() {
    let numbering = r#"<w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="Chapter %1: LONGLONGLONGLONGLONGLONGLONGLONGLONGLONGLONGLONGLONGLONGLONGLONGLONGLONG."/></w:lvl></w:abstractNum><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num>"#;
    let body =
        chapter_heading("One") + &paged("a") + &final_section(r#"<w:pgNumType w:chapStyle="1"/>"#);

    let text = markdown_with(&body, &[("styles", STYLES), ("numbering", numbering)]);

    let shown = text.split("a ").nth(1).unwrap().trim_end();
    assert!(shown.chars().count() <= 64 + "-1".len());
}

#[test]
fn many_parity_sections_and_long_chapter_labels_keep_the_output_linear() {
    let label = "L".repeat(200_000);
    let numbering = format!(
        r#"<w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="{label}%1"/></w:lvl></w:abstractNum><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num>"#
    );
    let sections = 3000;
    let mut body = chapter_heading("One");
    for _ in 0..sections {
        body += &paged("x");
        body += &section_end(r#"<w:type w:val="oddPage"/>"#);
    }
    body += &final_section(r#"<w:type w:val="oddPage"/><w:pgNumType w:chapStyle="1"/>"#);
    let input = body.len() + numbering.len();

    let text = markdown_with(&body, &[("styles", STYLES), ("numbering", &numbering)]);

    assert!(text.len() < input);
    assert!(text.len() < sections * 140);
    assert!(text.contains("<!-- page 5999 -->"));
    assert!(!text.contains(&"L".repeat(65)));
}

const LINK_RELATIONSHIP: &str = r#"<Relationship Id="rIdL" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="http://x.test/" TargetMode="External"/>"#;
const LINK_STYLES: &str = r#"<w:style w:type="character" w:styleId="Hyperlink"><w:name w:val="Hyperlink"/><w:rPr><w:u w:val="single"/></w:rPr></w:style><w:style w:type="character" w:styleId="Under"><w:name w:val="Under"/><w:rPr><w:u w:val="double"/></w:rPr></w:style><w:style w:type="character" w:styleId="Plain"><w:name w:val="Plain"/><w:basedOn w:val="Under"/><w:rPr><w:u w:val="none"/></w:rPr></w:style>"#;

fn underlined(body: &str) -> String {
    markdown_with(
        body,
        &[("styles", LINK_STYLES), ("rels", LINK_RELATIONSHIP)],
    )
}

#[test]
fn underlined_text_is_wrapped_in_u() {
    let body = format!(
        "<w:p>{}{}</w:p>",
        run("", "a "),
        run(r#"<w:u w:val="single"/>"#, "b"),
    );

    assert_eq!(underlined(&body), "a <u>b</u>\n");
}

#[test]
fn every_underline_value_but_none_underlines_and_a_bare_one_is_ignored() {
    let body = format!(
        "<w:p>{}{}{}{}</w:p>",
        run(r#"<w:u w:val="wave"/>"#, "a "),
        run(r#"<w:u w:val="dotted"/>"#, "b "),
        run(r#"<w:u w:val="none"/>"#, "c "),
        run("<w:u/>", "d"),
    );

    assert_eq!(underlined(&body), "<u>a b</u> c d\n");
}

#[test]
fn underline_nests_inside_emphasis_and_around_raised_text() {
    let body = format!(
        "<w:p>{}</w:p>",
        run(
            r#"<w:b/><w:strike/><w:u w:val="single"/><w:vertAlign w:val="superscript"/>"#,
            "n"
        ),
    );

    assert_eq!(underlined(&body), "~~**<u><sup>n</sup></u>**~~\n");
}

#[test]
fn underlined_text_is_escaped_like_other_text() {
    let body = format!("<w:p>{}</w:p>", run(r#"<w:u w:val="single"/>"#, "a*b&lt;c"));

    assert_eq!(underlined(&body), "<u>a\\*b\\<c</u>\n");
}

#[test]
fn a_character_style_underlines_and_none_turns_it_off() {
    let body = format!(
        "<w:p>{}{}{}</w:p>",
        run(r#"<w:rStyle w:val="Under"/>"#, "a "),
        run(r#"<w:rStyle w:val="Plain"/>"#, "b "),
        run(r#"<w:rStyle w:val="Under"/><w:u w:val="none"/>"#, "c"),
    );

    assert_eq!(underlined(&body), "<u>a</u> b c\n");
}

#[test]
fn a_run_in_a_hyperlink_gets_no_underline() {
    let body = format!(
        r#"<w:p><w:hyperlink r:id="rIdL">{}</w:hyperlink>{}{}</w:p>"#,
        run(r#"<w:u w:val="single"/>"#, "link"),
        run("", " "),
        run(r#"<w:u w:val="single"/>"#, "after"),
    );

    assert_eq!(underlined(&body), "[link](http://x.test/) <u>after</u>\n");
}

#[test]
fn the_hyperlink_character_style_gets_no_underline() {
    let body = format!(
        "<w:p>{}{}</w:p>",
        run(r#"<w:rStyle w:val="Hyperlink"/>"#, "styled "),
        run(
            r#"<w:rStyle w:val="Hyperlink"/><w:u w:val="single"/>"#,
            "direct"
        ),
    );

    assert_eq!(underlined(&body), "styled direct\n");
}

#[test]
fn a_hyperlink_field_gets_no_underline() {
    let body = format!(
        r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>HYPERLINK "http://y.test/"</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
        run(r#"<w:u w:val="single"/>"#, "field"),
    );

    assert_eq!(underlined(&body), "[field](http://y.test/)\n");
}

#[test]
fn underlined_text_inside_a_table_cell_keeps_its_pipes_escaped() {
    let body = format!(
        "<w:tbl><w:tr><w:tc><w:p>{}</w:p></w:tc></w:tr></w:tbl>",
        run(r#"<w:u w:val="single"/>"#, "a|b"),
    );

    assert_eq!(underlined(&body), "| <u>a\\|b</u> |\n| --- |\n");
}

#[test]
fn a_table_in_a_cell_with_merges_reads_as_inline_html() {
    let inner = r#"<w:tbl><w:tr><w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr><w:p><w:r><w:t>head</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p><w:r><w:t>a</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>b|c</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p/></w:tc><w:tc><w:p><w:r><w:t>d</w:t></w:r></w:p><w:p><w:r><w:t>e</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p/>"#;
    let body = format!(
        "<w:tbl><w:tr><w:tc><w:p><w:r><w:t>outer</w:t></w:r></w:p>{inner}</w:tc></w:tr></w:tbl>"
    );

    assert_eq!(
        markdown(&body),
        "| outer<br><table><tr><th colspan=\"2\">head</th></tr><tr><td rowspan=\"2\">a</td><td>b\\|c</td></tr><tr><td>d<br>e</td></tr></table> |\n| --- |\n"
    );
}

fn highlighted(body: &str) -> String {
    markdown_with(
        body,
        &[(
            "styles",
            r#"<w:style w:type="character" w:styleId="Mark"><w:name w:val="Mark"/><w:rPr><w:highlight w:val="yellow"/></w:rPr></w:style><w:style w:type="character" w:styleId="Unmark"><w:name w:val="Unmark"/><w:basedOn w:val="Mark"/><w:rPr><w:highlight w:val="none"/></w:rPr></w:style>"#,
        )],
    )
}

#[test]
fn highlighted_text_is_wrapped_in_mark() {
    let body = format!(
        "<w:p>{}{}</w:p>",
        run("", "a "),
        run(r#"<w:highlight w:val="yellow"/>"#, "b"),
    );

    assert_eq!(highlighted(&body), "a <mark>b</mark>\n");
}

#[test]
fn every_highlight_value_but_none_marks_and_a_bare_one_is_ignored() {
    let body = format!(
        "<w:p>{}{}{}</w:p>",
        run(r#"<w:highlight w:val="cyan"/>"#, "a "),
        run(r#"<w:highlight w:val="none"/>"#, "b "),
        run("<w:highlight/>", "c"),
    );

    assert_eq!(highlighted(&body), "<mark>a</mark> b c\n");
}

#[test]
fn shading_is_not_highlight() {
    let body = format!(
        "<w:p>{}</w:p>",
        run(
            r#"<w:shd w:val="clear" w:color="auto" w:fill="FFFF00"/>"#,
            "a"
        ),
    );

    assert_eq!(highlighted(&body), "a\n");
}

#[test]
fn highlight_nests_with_the_other_emphasis() {
    let body = format!(
        "<w:p>{}</w:p>",
        run(
            r#"<w:b/><w:u w:val="single"/><w:highlight w:val="green"/><w:vertAlign w:val="subscript"/>"#,
            "n"
        ),
    );

    assert_eq!(highlighted(&body), "**<u><mark><sub>n</sub></mark></u>**\n");
}

#[test]
fn a_character_style_highlight_is_not_read() {
    let body = format!(
        "<w:p>{}{}{}</w:p>",
        run(r#"<w:rStyle w:val="Mark"/>"#, "a "),
        run(r#"<w:rStyle w:val="Unmark"/>"#, "b "),
        run(
            r#"<w:rStyle w:val="Mark"/><w:highlight w:val="none"/>"#,
            "c"
        ),
    );

    assert_eq!(highlighted(&body), "a b c\n");
}

#[test]
fn highlight_in_a_table_cell_and_a_link_stays_inline() {
    let body = format!(
        "<w:tbl><w:tr><w:tc><w:p>{}</w:p></w:tc></w:tr></w:tbl>",
        run(r#"<w:highlight w:val="yellow"/>"#, "a|b"),
    );

    assert_eq!(highlighted(&body), "| <mark>a\\|b</mark> |\n| --- |\n");
}

fn paragraph_style_rpr(id: &str, name: &str, based_on: &str, properties: &str) -> String {
    format!(
        r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="{name}"/>{based_on}<w:rPr>{properties}</w:rPr></w:style>"#
    )
}

fn styled(styles: &str, body: &str) -> String {
    markdown_with(body, &[("styles", styles)])
}

fn in_paragraph_style(properties: &str, content: &str) -> String {
    let styles = paragraph_style_rpr("Custom", "Custom", "", properties);
    styled(&styles, &styled_paragraph("Custom", content))
}

#[test]
fn a_paragraph_style_gives_its_runs_bold_italic_and_strike() {
    assert_eq!(in_paragraph_style("<w:b/>", &run("", "x")), "**x**\n");
    assert_eq!(in_paragraph_style("<w:i/>", &run("", "x")), "*x*\n");
    assert_eq!(in_paragraph_style("<w:strike/>", &run("", "x")), "~~x~~\n");
    assert_eq!(in_paragraph_style("<w:dstrike/>", &run("", "x")), "~~x~~\n");
}

#[test]
fn a_paragraph_style_gives_its_runs_caps_and_small_caps() {
    assert_eq!(in_paragraph_style("<w:caps/>", &run("", "up")), "UP\n");
    assert_eq!(
        in_paragraph_style("<w:smallCaps/>", &run("", "small")),
        "<span style=\"font-variant: small-caps\">small</span>\n"
    );
}

#[test]
fn a_paragraph_style_gives_its_runs_underline_highlight_and_vertical_alignment() {
    assert_eq!(
        in_paragraph_style(r#"<w:u w:val="single"/>"#, &run("", "x")),
        "<u>x</u>\n"
    );
    assert_eq!(
        in_paragraph_style(r#"<w:highlight w:val="yellow"/>"#, &run("", "x")),
        "<mark>x</mark>\n"
    );
    assert_eq!(
        in_paragraph_style(r#"<w:vertAlign w:val="superscript"/>"#, &run("", "x")),
        "<sup>x</sup>\n"
    );
}

#[test]
fn a_paragraph_style_gives_runs_in_a_link_and_a_field_its_formatting_too() {
    let styles = paragraph_style_rpr("Custom", "Custom", "", "<w:b/>");
    let body = styled_paragraph(
        "Custom",
        &format!(
            r##"<w:bookmarkStart w:id="0" w:name="top"/><w:hyperlink w:anchor="top">{}</w:hyperlink>{}<w:fldSimple w:instr=" DATE ">{}</w:fldSimple>"##,
            run("", "link"),
            run("<w:b w:val=\"0\"/>", " and "),
            run("", "date")
        ),
    );

    let text = styled(&styles, &body);

    assert!(text.contains("[**link**](#top)"), "{text}");
    assert!(text.contains("and **date**"), "{text}");
}

#[test]
fn a_paragraph_style_reaches_its_runs_through_based_on() {
    let styles = format!(
        "{}{}",
        paragraph_style_rpr("Base", "Base", "", "<w:i/>"),
        paragraph_style_rpr("Kid", "Kid", r#"<w:basedOn w:val="Base"/>"#, "<w:b/>")
    );

    assert_eq!(
        styled(&styles, &styled_paragraph("Kid", &run("", "x"))),
        "***x***\n"
    );
}

#[test]
fn the_default_paragraph_style_formats_a_paragraph_without_a_style() {
    let styles = r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr><w:b/></w:rPr></w:style>"#;

    assert_eq!(
        styled(styles, &format!("<w:p>{}</w:p>", run("", "x"))),
        "**x**\n"
    );
}

#[test]
fn document_defaults_format_every_run() {
    let styles =
        r#"<w:docDefaults><w:rPrDefault><w:rPr><w:b/></w:rPr></w:rPrDefault></w:docDefaults>"#;

    assert_eq!(
        styled(styles, &format!("<w:p>{}</w:p>", run("", "x"))),
        "**x**\n"
    );
}

#[test]
fn a_character_style_toggles_off_what_the_paragraph_style_turned_on() {
    let styles = format!(
        "{}{}",
        paragraph_style_rpr("Custom", "Custom", "", "<w:b/>"),
        r#"<w:style w:type="character" w:styleId="Strong"><w:name w:val="Strong"/><w:rPr><w:b/></w:rPr></w:style><w:style w:type="character" w:styleId="Plain"><w:name w:val="Plain"/><w:rPr><w:b w:val="0"/></w:rPr></w:style>"#
    );
    let body = styled_paragraph(
        "Custom",
        &format!(
            "{}{}{}",
            run(r#"<w:rStyle w:val="Strong"/>"#, "off "),
            run(r#"<w:rStyle w:val="Plain"/>"#, "on "),
            run(r#"<w:rStyle w:val="Strong"/><w:b/>"#, "direct")
        ),
    );

    assert_eq!(styled(&styles, &body), "off **on direct**\n");
}

#[test]
fn a_character_style_with_bold_in_a_plain_paragraph_is_bold() {
    let styles = r#"<w:style w:type="character" w:styleId="Strong"><w:name w:val="Strong"/><w:rPr><w:b/></w:rPr></w:style>"#;

    assert_eq!(
        styled(
            styles,
            &format!("<w:p>{}</w:p>", run(r#"<w:rStyle w:val="Strong"/>"#, "x"))
        ),
        "**x**\n"
    );
}

#[test]
fn the_default_character_style_is_the_character_base() {
    let styles = r#"<w:style w:type="character" w:default="1" w:styleId="Plain"><w:name w:val="Default Paragraph Font"/><w:rPr><w:i/></w:rPr></w:style>"#;

    assert_eq!(
        styled(styles, &format!("<w:p>{}</w:p>", run("", "x"))),
        "*x*\n"
    );
}

#[test]
fn a_character_style_overrides_a_non_toggle_of_the_paragraph_style() {
    let styles = format!(
        "{}{}",
        paragraph_style_rpr(
            "Custom",
            "Custom",
            "",
            r#"<w:vertAlign w:val="superscript"/>"#
        ),
        r#"<w:style w:type="character" w:styleId="Flat"><w:name w:val="Flat"/><w:rPr><w:vertAlign w:val="baseline"/></w:rPr></w:style>"#
    );
    let body = styled_paragraph(
        "Custom",
        &format!(
            "{}{}",
            run("", "up "),
            run(r#"<w:rStyle w:val="Flat"/>"#, "flat")
        ),
    );

    assert_eq!(styled(&styles, &body), "<sup>up</sup> flat\n");
}

#[test]
fn direct_properties_override_the_paragraph_style_absolutely() {
    let styles = paragraph_style_rpr("Custom", "Custom", "", "<w:b/><w:i/>");
    let body = styled_paragraph(
        "Custom",
        &format!(
            "{}{}",
            run(r#"<w:b w:val="0"/>"#, "off "),
            run("<w:b/>", "on")
        ),
    );

    assert_eq!(styled(&styles, &body), "*off* ***on***\n");
}

#[test]
fn a_hyperlink_character_style_removes_the_paragraph_underline() {
    let styles = format!(
        "{}{}",
        paragraph_style_rpr("Custom", "Custom", "", r#"<w:u w:val="single"/>"#),
        r#"<w:style w:type="character" w:styleId="Hyperlink"><w:name w:val="Hyperlink"/></w:style>"#
    );
    let body = styled_paragraph(
        "Custom",
        &run(
            r#"<w:rStyle w:val="Hyperlink"/><w:u w:val="single"/>"#,
            "link",
        ),
    );

    assert_eq!(styled(&styles, &body), "link\n");
}

#[test]
fn a_heading_style_does_not_make_the_heading_bold() {
    let styles = r#"<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:rPr><w:b/><w:i/><w:u w:val="single"/></w:rPr></w:style>"#;

    assert_eq!(
        styled(styles, &styled_paragraph("Heading1", &run("", "Heading"))),
        "# Heading\n"
    );
}

#[test]
fn a_heading_style_still_upper_cases_and_raises_its_text() {
    let styles = r#"<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:rPr><w:b/><w:caps/><w:vertAlign w:val="superscript"/></w:rPr></w:style>"#;

    assert_eq!(
        styled(styles, &styled_paragraph("Heading1", &run("", "Heading"))),
        "# <sup>HEADING</sup>\n"
    );
}

#[test]
fn a_quote_style_does_not_italicize_the_quote() {
    let styles = r#"<w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="Quote"/><w:rPr><w:i/></w:rPr></w:style>"#;

    assert_eq!(
        styled(styles, &styled_paragraph("Quote", &run("", "said"))),
        "> said\n"
    );
}

#[test]
fn a_run_keeps_its_own_emphasis_inside_a_heading() {
    let styles = r#"<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:rPr><w:b/></w:rPr></w:style><w:style w:type="character" w:styleId="Strong"><w:name w:val="Strong"/><w:rPr><w:b/></w:rPr></w:style>"#;
    let body = styled_paragraph(
        "Heading1",
        &format!(
            "{}{}{}",
            run("", "plain "),
            run("<w:i/>", "slanted "),
            run(r#"<w:rStyle w:val="Strong"/>"#, "strong")
        ),
    );

    // A heading reads as emphasized through its hashes, so bold inside it is not written.
    assert_eq!(styled(styles, &body), "# plain *slanted* strong\n");
}

#[test]
fn a_body_break_keeps_its_place_before_the_next_block() {
    let cell = |text: &str| format!("<w:tbl><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>", p(text));
    let page = r#"<w:br w:type="page"/>"#;

    let before_table = format!("{}{page}{}{}", p("A"), cell("T"), p("B"));
    assert_eq!(
        markdown_with(&before_table, &[]),
        "<!-- page 1 -->\n\nA\n\n<!-- page 2 -->\n\n| T |\n| --- |\n\nB\n"
    );

    let before_table_in_control = format!(
        "{}{page}<w:sdt><w:sdtContent>{}</w:sdtContent></w:sdt>{}",
        p("A"),
        cell("T"),
        p("B")
    );
    assert_eq!(
        markdown_with(&before_table_in_control, &[]),
        "<!-- page 1 -->\n\nA\n\n<!-- page 2 -->\n\n| T |\n| --- |\n\nB\n"
    );

    let before_control = format!(
        "{}{page}<w:sdt><w:sdtContent>{}</w:sdtContent></w:sdt>{}",
        p("A"),
        p("IN"),
        p("B")
    );
    assert_eq!(
        markdown_with(&before_control, &[]),
        "<!-- page 1 -->\n\nA\n\n<!-- page 2 -->\n\nIN\n\nB\n"
    );

    let trailing_in_cell = format!(
        "{}<w:tbl><w:tr><w:tc>{}{page}</w:tc></w:tr></w:tbl>{}",
        p("A"),
        p("CELL"),
        p("B")
    );
    assert_eq!(
        markdown_with(&trailing_in_cell, &[]),
        "A\n\n| CELL |\n| --- |\n\nB\n"
    );
}

#[test]
fn a_numbered_heading_shows_its_list_label_as_word_does() {
    let sub_heading = r#"<w:p><w:pPr><w:pStyle w:val="Heading2"/><w:numPr><w:ilvl w:val="1"/><w:numId w:val="2"/></w:numPr></w:pPr><w:r><w:t>Scope</w:t></w:r></w:p>"#;
    let bulleted = r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Dot</w:t></w:r></w:p>"#;
    let in_cell = format!(
        "<w:tbl><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>",
        chapter_heading("Cell")
    );
    let body = chapter_heading("One") + sub_heading + bulleted + &in_cell;

    assert_eq!(
        markdown_with(&body, &[("styles", STYLES), ("numbering", NUMBERING)]),
        "# 1. One\n\n## (a) Scope\n\n# Dot\n\n| 2. Cell |\n| --- |\n"
    );
}

#[test]
fn a_long_level_text_gives_a_bounded_label_on_every_item() {
    let label = "L".repeat(200_000);
    let numbering = format!(
        r#"<w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="{label}%1"/></w:lvl></w:abstractNum><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num>"#
    );
    let items = 3000;
    let item = r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="2"/></w:numPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#;
    let body = chapter_heading("One") + &item.repeat(items);

    let text = markdown_with(&body, &[("styles", STYLES), ("numbering", &numbering)]);

    assert!(text.len() < items * 80);
    assert!(text.starts_with(&format!("# {} One\n", "L".repeat(64))));
}

fn form_field(data: &str, instruction: &str, result: &str) -> String {
    format!(
        r#"<w:p><w:r><w:t xml:space="preserve">a </w:t></w:r><w:r><w:fldChar w:fldCharType="begin"><w:ffData>{data}</w:ffData></w:fldChar></w:r><w:r><w:instrText xml:space="preserve"> {instruction} </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{result}<w:r><w:fldChar w:fldCharType="end"/></w:r><w:r><w:t xml:space="preserve"> b</w:t></w:r></w:p>"#
    )
}

#[test]
fn a_legacy_check_box_shows_its_state_as_a_box() {
    let cases = [
        ("<w:checkBox/>", "\u{2610}"),
        (
            r#"<w:checkBox><w:default w:val="1"/></w:checkBox>"#,
            "\u{2612}",
        ),
        (r#"<w:checkBox><w:default/></w:checkBox>"#, "\u{2612}"),
        (
            r#"<w:checkBox><w:default w:val="1"/><w:checked w:val="0"/></w:checkBox>"#,
            "\u{2610}",
        ),
        (
            r#"<w:checkBox><w:default w:val="0"/><w:checked/></w:checkBox>"#,
            "\u{2612}",
        ),
        (
            r#"<w:checkBox><w:checked w:val="false"/></w:checkBox>"#,
            "\u{2610}",
        ),
    ];
    for (data, shown) in cases {
        assert_eq!(
            markdown(&form_field(data, "FORMCHECKBOX", "")),
            format!("a {shown} b\n"),
            "{data}"
        );
    }
}

#[test]
fn a_legacy_drop_down_shows_its_chosen_entry() {
    let entries = r#"<w:listEntry w:val="first"/><w:listEntry w:val="second"/>"#;
    let cases = [
        (format!("<w:ddList>{entries}</w:ddList>"), "a first b\n"),
        (
            format!(r#"<w:ddList><w:result w:val="1"/>{entries}</w:ddList>"#),
            "a second b\n",
        ),
        (
            format!(r#"<w:ddList><w:default w:val="1"/>{entries}</w:ddList>"#),
            "a second b\n",
        ),
        (
            format!(r#"<w:ddList><w:result w:val="0"/><w:default w:val="1"/>{entries}</w:ddList>"#),
            "a first b\n",
        ),
        (
            format!(r#"<w:ddList><w:result w:val="7"/>{entries}</w:ddList>"#),
            "a  b\n",
        ),
        ("<w:ddList/>".to_string(), "a  b\n"),
    ];
    for (data, shown) in cases {
        assert_eq!(
            markdown(&form_field(&data, "FORMDROPDOWN", "")),
            shown,
            "{data}"
        );
    }
}

#[test]
fn a_form_field_value_replaces_its_stored_result() {
    let data = r#"<w:ddList><w:result w:val="1"/><w:listEntry w:val="first"/><w:listEntry w:val="second"/></w:ddList>"#;
    let result = r#"<w:r><w:t>stale</w:t></w:r>"#;

    assert_eq!(
        markdown(&form_field(data, "FORMDROPDOWN", result)),
        "a second b\n"
    );
}

#[test]
fn a_text_form_field_keeps_its_result() {
    let data = r#"<w:textInput><w:default w:val="typed"/></w:textInput>"#;
    let result = r#"<w:r><w:t>typed</w:t></w:r>"#;

    assert_eq!(
        markdown(&form_field(data, "FORMTEXT", result)),
        "a typed b\n"
    );
}

#[test]
fn form_data_under_another_field_shows_that_fields_result() {
    let data = r#"<w:checkBox><w:default w:val="1"/></w:checkBox>"#;
    let result = r#"<w:r><w:t>shown</w:t></w:r>"#;

    assert_eq!(markdown(&form_field(data, "QUOTE", result)), "a shown b\n");
}

const BULLETS: &str = r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="o"/><w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl><w:lvl w:ilvl="1"><w:numFmt w:val="bullet"/><w:lvlText w:val="o"/><w:pPr><w:ind w:left="1440" w:hanging="360"/></w:pPr></w:lvl></w:abstractNum><w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/><w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl><w:lvl w:ilvl="1"><w:start w:val="3"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%2."/><w:pPr><w:ind w:left="1440" w:hanging="360"/></w:pPr></w:lvl></w:abstractNum><w:abstractNum w:abstractNumId="2"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="upperRoman"/><w:lvlText w:val="%1."/><w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl><w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="upperLetter"/><w:lvlText w:val="%2."/><w:pPr><w:ind w:left="1440" w:hanging="360"/></w:pPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num><w:num w:numId="3"><w:abstractNumId w:val="2"/></w:num>"#;

fn indented(left: u32, text: &str) -> String {
    format!(r#"<w:p><w:pPr><w:ind w:left="{left}"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#)
}

fn listed(body: &[String]) -> String {
    markdown_with(&body.concat(), &[("numbering", BULLETS)])
}

#[test]
fn a_paragraph_indented_to_an_item_continues_it() {
    let body = [
        numbered(1, 0, "first"),
        indented(720, "note"),
        numbered(1, 0, "second"),
    ];

    assert_eq!(listed(&body), "- first\n\n  note\n\n- second\n");
}

#[test]
fn a_paragraph_indented_past_an_item_continues_the_deepest_item_it_reaches() {
    let body = [
        numbered(1, 0, "outer"),
        numbered(1, 1, "inner"),
        indented(1440, "under inner"),
        indented(720, "under outer"),
        numbered(1, 1, "inner again"),
    ];

    assert_eq!(
        listed(&body),
        "- outer\n  - inner\n\n    under inner\n\n  under outer\n\n  - inner again\n"
    );
}

#[test]
fn a_style_indent_continues_an_item() {
    let styles = format!(
        r#"{STYLES}<w:style w:type="paragraph" w:styleId="Note"><w:name w:val="Note"/><w:pPr><w:ind w:left="720"/></w:pPr></w:style>"#
    );
    let body = [
        numbered(1, 0, "first"),
        r#"<w:p><w:pPr><w:pStyle w:val="Note"/></w:pPr><w:r><w:t>styled</w:t></w:r></w:p>"#
            .to_string(),
    ]
    .concat();

    assert_eq!(
        markdown_with(&body, &[("numbering", BULLETS), ("styles", &styles)]),
        "- first\n\n  styled\n"
    );
}

#[test]
fn a_paragraph_short_of_the_item_text_ends_the_list() {
    let body = [
        numbered(1, 0, "first"),
        indented(360, "margin"),
        numbered(1, 0, "second"),
    ];

    assert_eq!(listed(&body), "- first\n\nmargin\n\n- second\n");
}

#[test]
fn an_empty_paragraph_leaves_the_list_as_it_is() {
    let body = [
        numbered(3, 0, "part"),
        numbered(3, 1, "clause"),
        p(""),
        numbered(3, 1, "next clause"),
    ];

    assert_eq!(
        listed(&body),
        "- I. part\n  - A. clause\n  - B. next clause\n"
    );
}

#[test]
fn a_labelled_item_nests_at_its_content_column() {
    let body = [
        numbered(3, 0, "part"),
        numbered(3, 1, "clause"),
        indented(1440, "detail"),
    ];

    assert_eq!(listed(&body), "- I. part\n  - A. clause\n\n    detail\n");
}

#[test]
fn a_nested_numbered_list_not_starting_at_one_opens_after_a_blank_line() {
    let body = [numbered(2, 0, "first"), numbered(2, 1, "third")];

    assert_eq!(listed(&body), "1. first\n\n   3. third\n");
}

#[test]
fn a_paragraph_indented_only_as_far_as_the_body_before_the_list_ends_it() {
    let body = [
        indented(720, "intro"),
        numbered(1, 0, "item"),
        indented(720, "after"),
        indented(720, "more"),
    ];

    assert_eq!(listed(&body), "intro\n\n- item\n\nafter\n\nmore\n");
}

#[test]
fn a_different_list_after_an_empty_paragraph_starts_on_its_own() {
    let body = [numbered(1, 0, "bullet"), p(""), numbered(2, 1, "third")];

    assert_eq!(listed(&body), "- bullet\n3. third\n");
}

#[test]
fn a_heading_clears_the_body_indent_before_the_next_list() {
    let body = [
        indented(720, "intro"),
        r#"<w:p><w:pPr><w:outlineLvl w:val="0"/></w:pPr><w:r><w:t>Part</w:t></w:r></w:p>"#
            .to_string(),
        numbered(1, 0, "item"),
        indented(720, "note"),
    ];

    assert_eq!(listed(&body), "intro\n\n# Part\n\n- item\n\n  note\n");
}

const STYLES_INNER: &str = r#"<w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/><w:rFonts w:ascii="Calibri"/></w:rPr></w:rPrDefault>
<w:pPrDefault><w:pPr><w:spacing w:after="160" w:line="259" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:styleId="Body"><w:name w:val="Body"/><w:qFormat/><w:pPr><w:spacing w:after="200"/><w:ind w:left="360"/></w:pPr><w:rPr><w:color w:val="1F4E79"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Accent" w:basedOn="Body"><w:name w:val="Accent"/><w:pPr><w:jc w:val="right"/></w:pPr></w:style>
<w:style w:type="character" w:styleId="StrongChar"><w:name w:val="Strong Char"/><w:rPr><w:b/><w:sz w:val="32"/></w:rPr></w:style>"#;

const THEME_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Office">
<a:themeElements><a:clrScheme name="Office">
<a:dk1><a:srgbClr val="1F4E79"/></a:dk1><a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1>
<a:dk2><a:srgbClr val="44546A"/></a:dk2><a:lt2><a:srgbClr val="E7E6E6"/></a:lt2>
<a:accent1><a:srgbClr val="2E74B5"/></a:accent1><a:accent2><a:srgbClr val="ED7D31"/></a:accent2>
</a:clrScheme></a:themeElements></a:theme>"#;

const THEME_RELS: &str = r#"<Relationship Id="rId-theme" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="theme/theme1.xml"/>"#;

fn style_at(document: &Document) -> &TextStyle {
    match document.blocks.first() {
        Some(Block::Paragraph(paragraph)) => match &paragraph.inlines[0] {
            Inline::Text { style, .. } => style,
            _ => panic!("expected a text inline"),
        },
        _ => panic!("expected a paragraph block"),
    }
}
fn paragraph_at(document: &Document) -> &Paragraph {
    match document.blocks.first() {
        Some(Block::Paragraph(paragraph)) => paragraph,
        _ => panic!("expected a paragraph block"),
    }
}

fn table_at(document: &Document) -> &Table {
    match document.blocks.first() {
        Some(Block::Table(table)) => table,
        _ => panic!("expected a table block"),
    }
}

#[test]
fn style_fidelity_run_direct_formatting() {
    let body = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Body"/></w:pPr>
<w:r><w:rPr><w:rFonts w:ascii="Consolas"/><w:color w:val="FF0000"/><w:sz w:val="28"/><w:shd w:val="clear" w:fill="FFFF00"/><w:spacing w:val="20"/></w:rPr><w:t>direct</w:t></w:r></w:p>"#
    );
    let document = read_docx(&docx_with(&body, &[("styles", STYLES_INNER)]));
    let paragraph = paragraph_at(&document);
    let style = style_at(&document);
    assert_eq!(style.font_family.as_deref(), Some("Consolas"));
    assert_eq!(style.font_size, Some(28));
    assert_eq!(style.color.as_deref(), Some("#FF0000"));
    assert_eq!(style.shading.as_deref(), Some("#FFFF00"));
    assert_eq!(style.letter_spacing, Some(20));
}

#[test]
fn style_fidelity_run_inherits_style_then_docdefaults() {
    let body =
        "<w:p><w:pPr><w:pStyle w:val=\"Body\"/></w:pPr><w:r><w:t>inherited</w:t></w:r></w:p>";
    let document = read_docx(&docx_with(body, &[("styles", STYLES_INNER)]));
    let style = style_at(&document);
    assert_eq!(style.font_size, Some(22));
    assert_eq!(style.font_family.as_deref(), Some("Calibri"));
    assert_eq!(style.color.as_deref(), Some("#1F4E79"));
}

#[test]
fn style_fidelity_run_style_chain_overrides_docdefault() {
    let body = "<w:p><w:pPr><w:pStyle w:val=\"Accent\"/></w:pPr><w:r><w:rPr><w:sz w:val=\"40\"/></w:rPr><w:t>t</w:t></w:r></w:p>";
    let document = read_docx(&docx_with(body, &[("styles", STYLES_INNER)]));
    let style = style_at(&document);
    assert_eq!(style.font_size, Some(40));
}

#[test]
fn style_fidelity_theme_colors_resolve() {
    let body =
        "<w:p><w:r><w:rPr><w:color w:themeColor=\"accent1\"/></w:rPr><w:t>t</w:t></w:r></w:p>";
    let parts = [
        ("styles", STYLES_INNER),
        ("rels", THEME_RELS),
        ("word/theme/theme1.xml", THEME_XML),
    ];
    let document = read_docx(&docx_with(body, &parts));
    let style = style_at(&document);
    assert_eq!(style.color.as_deref(), Some("#2E74B5"));
}

#[test]
fn style_fidelity_theme_sysclr_falls_back_to_lastclr() {
    let body = "<w:p><w:r><w:rPr><w:color w:themeColor=\"lt1\"/></w:rPr><w:t>t</w:t></w:r></w:p>";
    let parts = [
        ("styles", STYLES_INNER),
        ("rels", THEME_RELS),
        ("word/theme/theme1.xml", THEME_XML),
    ];
    let document = read_docx(&docx_with(body, &parts));
    let style = style_at(&document);
    assert_eq!(style.color.as_deref(), Some("#FFFFFF"));
}

#[test]
fn style_fidelity_paragraph_format() {
    let body = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Body"/><w:jc w:val="center"/><w:spacing w:before="120" w:after="60" w:line="360" w:lineRule="auto"/><w:ind w:left="720" w:right="360" w:firstLine="240"/></w:pPr><w:r><w:t>t</w:t></w:r></w:p>"#
    );
    let document = read_docx(&docx_with(&body, &[("styles", STYLES_INNER)]));
    let paragraph = paragraph_at(&document);
    assert_eq!(paragraph.alignment, Alignment::Center);
    assert_eq!(paragraph.space_before, Some(120));
    assert_eq!(paragraph.space_after, Some(60));
    assert_eq!(paragraph.line_height, Some(360));
    assert_eq!(paragraph.indent_left, Some(720));
    assert_eq!(paragraph.indent_right, Some(360));
    assert_eq!(paragraph.indent_first_line, Some(240));
}

#[test]
fn style_fidelity_style_chain_format_wins_over_docdefault() {
    let body = "<w:p><w:pPr><w:pStyle w:val=\"Body\"/></w:pPr><w:r><w:t>t</w:t></w:r></w:p>";
    let document = read_docx(&docx_with(body, &[("styles", STYLES_INNER)]));
    let paragraph = paragraph_at(&document);
    assert_eq!(paragraph.space_after, Some(200));
    assert_eq!(paragraph.line_height, Some(259));
    assert_eq!(paragraph.indent_left, Some(360));
}

#[test]
fn style_fidelity_table_layout() {
    let body = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="pct"/><w:jc w:val="center"/><w:tblCellMar><w:left w:w="108" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr>
<w:tr><w:trPr><w:trHeight w:val="567"/><w:tblHeader/></w:trPr><w:tc><w:tcPr><w:tcW w:w="2400" w:type="dxa"/><w:tcMar><w:left w:w="57" w:type="dxa"/><w:top w:w="57" w:type="dxa"/></w:tcMar><w:shd w:val="clear" w:fill="EEEEEE"/><w:vAlign w:val="center"/></w:tcPr><w:p><w:r><w:t>h</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
    );
    let document = read_docx(&docx(&body));
    let table = table_at(&document);
    assert_eq!(table.width, Some(5000));
    assert_eq!(table.alignment, Some(Alignment::Center));
    assert_eq!(table.cell_margin, Some(108));
    let row = &table.rows[0];
    assert!(row.is_header);
    assert_eq!(row.height, Some(567));
    let cell = &row.cells[0];
    assert_eq!(cell.width, Some(2400));
    assert_eq!(cell.padding, Some(57));
    assert_eq!(cell.shading.as_deref(), Some("#EEEEEE"));
    assert_eq!(cell.vertical_align, Some(VerticalAlign::Center));
}

#[test]
fn style_fidelity_section_layout() {
    let body = "<w:p><w:r><w:t>t</w:t></w:r></w:p><w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\" w:orient=\"landscape\"/><w:pgMar w:top=\"1440\" w:right=\"1800\" w:bottom=\"1440\" w:left=\"1800\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr>";
    let document = read_docx(&docx(body));
    let section = &document.sections[0];
    assert_eq!(section.page_width, Some(11906));
    assert_eq!(section.page_height, Some(16838));
    assert_eq!(section.orientation, Some(Orientation::Landscape));
    assert_eq!(section.margin_top, Some(1440));
    assert_eq!(section.margin_right, Some(1800));
    assert_eq!(section.margin_bottom, Some(1440));
    assert_eq!(section.margin_left, Some(1800));
}

#[test]
fn style_fidelity_styles_absent_keeps_defaults() {
    let body = "<w:p><w:r><w:t>t</w:t></w:r></w:p>";
    let document = read_docx(&docx(body));
    let paragraph = paragraph_at(&document);
    assert_eq!(paragraph.alignment, Alignment::Left);
    assert_eq!(paragraph.space_before, None);
    assert_eq!(style_at(&document).font_size, None);
    assert_eq!(style_at(&document).font_family, None);
}

#[test]
fn style_fidelity_markdown_includes_style_spans() {
    let body = "<w:p><w:r><w:rPr><w:b/><w:color w:val=\"7030A0\"/><w:sz w:val=\"30\"/></w:rPr><w:t>styled</w:t></w:r></w:p>";
    let flags = RenderFlags {
        include_styles: true,
        ..RenderFlags::default()
    };
    let text = read_docx(&docx(body)).to_markdown(flags).text;
    assert!(
        text.contains(
            "<span style=\"font-weight:bold;font-size:15pt;color:#7030A0\">styled</span>"
        ),
        "{text}"
    );
}

#[test]
fn style_fidelity_markdown_without_styles_is_plain() {
    let body =
        "<w:p><w:r><w:rPr><w:b/><w:color w:val=\"7030A0\"/></w:rPr><w:t>styled</w:t></w:r></w:p>";
    let text = markdown(&body);
    assert_eq!(text, "**styled**\n");
}

#[test]
fn style_fidelity_markdown_style_span_merges_adjacent_runs() {
    let body = "<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>a</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>b</w:t></w:r></w:p>";
    let flags = RenderFlags {
        include_styles: true,
        ..RenderFlags::default()
    };
    let text = read_docx(&docx(body)).to_markdown(flags).text;
    assert_eq!(text, "<span style=\"font-weight:bold\">ab</span>\n");
}
