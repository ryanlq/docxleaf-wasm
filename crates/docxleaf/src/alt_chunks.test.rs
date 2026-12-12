use crate::fixture::docx_with_media;
use crate::fixture::read;

const CHUNK_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/aFChunk";

fn chunk_body(id: &str) -> String {
    format!(r#"<w:altChunk r:id="{id}"/>"#)
}

fn p(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

fn with_chunks(body: &str, chunks: &[(&str, &str, &[u8])]) -> String {
    let mut relationships = String::new();
    let mut media: Vec<(String, &[u8])> = Vec::new();
    let mut types = String::new();
    for (index, (name, content_type, bytes)) in chunks.iter().enumerate() {
        relationships.push_str(&format!(
            r#"<Relationship Id="chunk{index}" Type="{CHUNK_TYPE}" Target="{name}"/>"#
        ));
        media.push((format!("word/{name}"), bytes));
        types.push_str(&format!(
            r#"<Override PartName="/word/{name}" ContentType="{content_type}"/>"#
        ));
    }
    let media: Vec<(&str, &[u8])> = media
        .iter()
        .map(|(name, bytes)| (name.as_str(), *bytes))
        .collect();
    let bytes = docx_with_media(body, &[("rels", &relationships)], &media, &types);
    read(&bytes)
        .unwrap()
        .to_markdown(crate::options::RenderFlags::default())
        .text
}

fn html(markup: &str) -> String {
    with_chunks(
        &chunk_body("chunk0"),
        &[("chunk.htm", "text/html", markup.as_bytes())],
    )
}

#[test]
fn an_html_chunk_renders_in_place() {
    let body = p("before") + &chunk_body("chunk0") + &p("after");
    let text = with_chunks(
        &body,
        &[(
            "chunk.htm",
            "text/html",
            b"<html><body><h1>Title</h1><p>Some <b>bold</b> and <i>slanted</i> text.</p></body></html>",
        )],
    );
    assert_eq!(
        text,
        "before\n\n# Title\n\nSome **bold** and *slanted* text.\n\nafter\n"
    );
}

#[test]
fn hidden_html_stays_hidden_as_word_shows_it() {
    let text = html(concat!(
        "<style>.gone { display: none } p.back { display: block }</style>",
        "<p>shown <span style=\"display:none\">inline</span>end</p>",
        "<div class=\"gone\">by class</div>",
        "<div style=\"display:none\"><p>plain</p><p style=\"display:block\">revealed</p><p class=\"back\">by rule</p></div>",
    ));
    assert_eq!(text, "shown end\n\nrevealed\n\nby rule\n");
}

#[test]
fn a_hidden_list_item_keeps_its_number() {
    let text = html("<ol><li>one</li><li style=\"display:none\">two</li><li>three<li>four</ol>");
    assert_eq!(text, "1. one\n3. three\n4. four\n");
}

#[test]
fn nested_lists_indent_under_their_item() {
    let text = html("<ul><li>top<ul><li>inner</li></ul></li><li>next</li></ul>");
    assert_eq!(text, "- top\n  - inner\n- next\n");
}

#[test]
fn a_hidden_cell_keeps_its_slot_and_a_hidden_row_goes() {
    let text = html(concat!(
        "<table><tr><td style=\"display:none\">gone</td><td>kept</td></tr>",
        "<tr style=\"display:none\"><td>row</td><td>row</td></tr>",
        "<tr><td>a</td><td>b</td></tr></table>",
    ));
    assert_eq!(text, "|  | kept |\n| --- | --- |\n| a | b |\n");
}

#[test]
fn a_self_closed_div_in_xhtml_holds_what_follows() {
    let text = with_chunks(
        &chunk_body("chunk0"),
        &[(
            "chunk.xhtml",
            "application/xhtml+xml",
            br#"<html xmlns="http://www.w3.org/1999/xhtml"><body><p>first</p><div style="display:none"/><p>after</p></body></html>"#,
        )],
    );
    assert_eq!(text, "first\n");
}

#[test]
fn preformatted_lines_become_code() {
    let text = html("<pre>let a = 1;\nlet b = 2;</pre>");
    assert_eq!(text, "```\nlet a = 1;\nlet b = 2;\n```\n");
}

#[test]
fn links_and_images_keep_their_targets() {
    let text = html(
        "<p><a href=\"https://example.com/\">site</a> <img src=\"https://example.com/a.png\" alt=\"pic\"><img src=\"file:///c:/secret.png\"></p>",
    );
    assert_eq!(
        text,
        "[site](https://example.com/) ![pic](https://example.com/a.png)![]()\n"
    );
}

#[test]
fn named_entities_decode() {
    let text = html("<p>Milj&ouml; &amp; caf&eacute; &mdash; &euro;5 &unknown;</p>");
    assert_eq!(text, "Miljö & café \u{2014} €5 \\&unknown;\n");
}

#[test]
fn a_plain_text_chunk_reads_as_lines() {
    let text = with_chunks(
        &chunk_body("chunk0"),
        &[("chunk.txt", "text/plain", b"line one\r\nline two\r\n")],
    );
    assert_eq!(text, "line one\n\nline two\n");
}

#[test]
fn an_mht_chunk_reads_only_its_first_html_part() {
    let mht = concat!(
        "MIME-Version: 1.0\r\n",
        "Content-Type: multipart/related; boundary=\"edge\"\r\n\r\n",
        "--edge\r\n",
        "Content-Type: text/html; charset=\"utf-8\"\r\n",
        "Content-Transfer-Encoding: quoted-printable\r\n\r\n",
        "<p>caf=C3=A9 with a soft=\r\n break</p>\r\n",
        "--edge\r\n",
        "Content-Type: text/html\r\n\r\n",
        "<p>second part</p>\r\n",
        "--edge--\r\n",
    );
    let text = with_chunks(
        &chunk_body("chunk0"),
        &[("chunk.mht", "message/rfc822", mht.as_bytes())],
    );
    assert_eq!(text, "café with a soft break\n");
}

#[test]
fn a_base64_mht_part_decodes() {
    let mht = concat!(
        "Content-Type: multipart/related; boundary=edge\r\n\r\n",
        "--edge\r\n",
        "Content-Type: text/html\r\n",
        "Content-Transfer-Encoding: base64\r\n\r\n",
        "PHA+aGVsbG88L3A+\r\n",
        "--edge--\r\n",
    );
    let text = with_chunks(
        &chunk_body("chunk0"),
        &[("chunk.mht", "message/rfc822", mht.as_bytes())],
    );
    assert_eq!(text, "hello\n");
}

#[test]
fn an_unknown_chunk_type_is_skipped() {
    let body = p("before") + &chunk_body("chunk0") + &p("after");
    let text = with_chunks(
        &body,
        &[("chunk.bin", "application/octet-stream", b"\x00hi")],
    );
    assert_eq!(text, "before\n\nafter\n");
}

#[test]
fn an_rtf_chunk_renders_in_place_with_its_notes() {
    let body = p("before") + &chunk_body("chunk0") + &p("after");
    let rtf = br"{\rtf1{\stylesheet{\s1 heading 1;}}\pard\s1 Title\par\pard Text{\footnote\pard Note.}\par}";
    let text = with_chunks(&body, &[("chunk.rtf", "text/plain", rtf)]);
    assert_eq!(
        text,
        "before\n\n# Title\n\nText[^1]\n\nafter\n\n[^1]: Note.\n"
    );
}

#[test]
fn a_missing_chunk_part_is_skipped() {
    let body = p("before") + &chunk_body("nothing") + &p("after");
    let text = with_chunks(&body, &[]);
    assert_eq!(text, "before\n\nafter\n");
}

#[test]
fn a_chunk_used_many_times_renders_once() {
    let body = chunk_body("chunk0").repeat(10_000);
    let text = html("<p>once</p>");
    assert_eq!(text, "once\n");
    let markup = "<p>once</p>".repeat(1000);
    let text = with_chunks(&body, &[("chunk.htm", "text/html", markup.as_bytes())]);
    assert_eq!(text.matches("once").count(), 1000);
}

#[test]
fn deep_html_nesting_stays_bounded() {
    let depth = 200_000;
    let markup = "<div><span>".repeat(depth) + "deep" + &"</span></div>".repeat(depth);
    let text = html(&markup);
    assert_eq!(text, "deep\n");
}

#[test]
fn text_past_the_depth_limit_is_kept() {
    let markup = "<span>".repeat(1000) + "inside<p>END MARKER</p>";
    let text = html(&markup);
    assert_eq!(text, "inside\n\nEND MARKER\n");
}

#[test]
fn an_end_tag_past_the_depth_limit_closes_its_own_start_tag() {
    let markup = "<b>".repeat(300) + "x" + &"</b>".repeat(300) + "plain";
    let text = html(&format!("<p>{markup}</p>"));
    assert_eq!(text, "**x**plain\n");
}

#[test]
fn character_references_cannot_make_control_characters() {
    let text = html("<p>a&#14;b&#x1F;c&#15;d&#x0E;e&#7;f</p>");
    assert_eq!(text, "a\u{fffd}b\u{fffd}c\u{fffd}d\u{fffd}e\u{fffd}f\n");
}

#[test]
fn many_css_rules_and_elements_stay_linear() {
    let rules: String = (0..20_000)
        .map(|index| format!(".c{index}, #i{index}, p.c{index} {{ display: none }}\n"))
        .collect();
    let paragraphs: String = (0..20_000)
        .map(|index| format!("<p class=\"x{index} y\">t{index}</p>"))
        .collect();
    let markup = format!("<style>{rules}</style>{paragraphs}");
    let text = html(&markup);
    assert!(text.len() < markup.len());
    assert_eq!(text.matches('t').count(), 20_000);
}

#[test]
fn a_header_chunk_reference_is_ignored() {
    let body = p("body");
    let text = with_chunks(&body, &[("chunk.htm", "text/html", b"<p>unused</p>")]);
    assert_eq!(text, "body\n");
}

const DOCX_CHUNK: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn flat(body: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage"><pkg:part pkg:name="/_rels/.rels" pkg:contentType="application/vnd.openxmlformats-package.relationships+xml"><pkg:xmlData><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{R_NS}/officeDocument" Target="word/document.xml"/></Relationships></pkg:xmlData></pkg:part><pkg:part pkg:name="/word/document.xml" pkg:contentType="{DOCX_CHUNK}"><pkg:xmlData><w:document xmlns:w="{W_NS}" xmlns:r="{R_NS}"><w:body>{body}</w:body></w:document></pkg:xmlData></pkg:part></pkg:package>"#
    )
}

#[test]
fn a_document_chunk_reads_its_body_in_place() {
    let inner = crate::fixture::docx_with(
        &(p("inner")
            + r#"<w:p><w:r><w:t>noted</w:t></w:r><w:r><w:footnoteReference w:id="1"/></w:r></w:p>"#),
        &[(
            "footnotes",
            r#"<w:footnote w:id="1"><w:p><w:r><w:t>inner note</w:t></w:r></w:p></w:footnote>"#,
        )],
    );
    let body = p("before") + &chunk_body("chunk0") + &p("after");
    let text = with_chunks(&body, &[("chunk.docx", DOCX_CHUNK, &inner)]);
    assert_eq!(
        text,
        "before\n\ninner\n\nnoted[^1]\n\nafter\n\n[^1]: inner note\n"
    );
}

#[test]
fn a_flat_package_chunk_reads_its_body_in_place() {
    let text = with_chunks(
        &chunk_body("chunk0"),
        &[(
            "chunk.xml",
            "application/xml",
            flat(&p("flat body")).as_bytes(),
        )],
    );
    assert_eq!(text, "flat body\n");
}

#[test]
fn a_chunk_inside_a_chunk_is_not_read() {
    let nested_rels =
        format!(r#"<Relationship Id="deeper" Type="{CHUNK_TYPE}" Target="deeper.htm"/>"#);
    let inner = crate::fixture::docx_with_media(
        &(p("outer chunk") + &chunk_body("deeper")),
        &[("rels", &nested_rels)],
        &[("word/deeper.htm", b"<p>too deep</p>")],
        r#"<Override PartName="/word/deeper.htm" ContentType="text/html"/>"#,
    );
    let text = with_chunks(&chunk_body("chunk0"), &[("chunk.docx", DOCX_CHUNK, &inner)]);
    assert_eq!(text, "outer chunk\n");
}

#[test]
fn a_damaged_document_chunk_is_skipped() {
    let text = with_chunks(
        &(p("kept") + &chunk_body("chunk0")),
        &[("chunk.docx", DOCX_CHUNK, b"PK not a zip")],
    );
    assert_eq!(text, "kept\n");
}

#[test]
fn a_document_chunk_shares_the_limits_of_the_file() {
    let inner = crate::fixture::docx(&p(&"x".repeat(200_000)));
    let body = chunk_body("chunk0");
    let chunks: [(&str, &str, &[u8]); 1] = [("chunk.docx", DOCX_CHUNK, &inner)];
    let mut relationships = String::new();
    let mut types = String::new();
    for (index, (name, content_type, _)) in chunks.iter().enumerate() {
        relationships.push_str(&format!(
            r#"<Relationship Id="chunk{index}" Type="{CHUNK_TYPE}" Target="{name}"/>"#
        ));
        types.push_str(&format!(
            r#"<Override PartName="/word/{name}" ContentType="{content_type}"/>"#
        ));
    }
    let bytes = docx_with_media(
        &body,
        &[("rels", &relationships)],
        &[("word/chunk.docx", &inner)],
        &types,
    );
    let limits = crate::limits::Limits {
        max_total_bytes: 150_000,
        ..crate::limits::Limits::default()
    };
    let mut package = crate::package::Package::open(&bytes, &limits).unwrap();
    let error = crate::body::read(&mut package).unwrap_err();
    assert_eq!(error.kind(), crate::error::ErrorKind::LimitExceeded);
}
