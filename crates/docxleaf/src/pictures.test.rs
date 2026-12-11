use super::*;
use crate::error::ErrorKind;
use crate::fixture::docx_with_media;
use crate::limits::Limits;
use crate::options::Options;
use crate::to_markdown_with;

const DRAWING_NS: &str = r#"xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;
const IMAGE_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
const LINK_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";

fn relationship(id: &str, target: &str) -> String {
    format!(r#"<Relationship Id="{id}" Type="{IMAGE_TYPE}" Target="{target}"/>"#)
}

fn picture(alt: &str, id: &str) -> String {
    format!(
        r#"<w:drawing {DRAWING_NS}><wp:inline><wp:docPr id="1" name="x" descr="{alt}"/><a:graphic><a:graphicData><a:blip r:embed="{id}"/></a:graphicData></a:graphic></wp:inline></w:drawing>"#
    )
}

fn paragraph(content: &str) -> String {
    format!("<w:p><w:r>{content}</w:r></w:p>")
}

fn embedding() -> Options {
    Options::default().embed_images(true)
}

fn convert(
    body: &str,
    parts: &[(&str, &str)],
    media: &[(&str, &[u8])],
    types: &str,
    options: &Options,
) -> Result<String, Error> {
    to_markdown_with(&docx_with_media(body, parts, media, types), options)
}

fn text_of(body: &str, rels: &str, media: &[(&str, &[u8])], options: &Options) -> String {
    convert(body, &[("rels", rels)], media, "", options).unwrap()
}

fn encoded(bytes: &[u8]) -> String {
    let mut out = String::new();
    encode(bytes, &mut out);
    out
}

#[test]
fn base64_follows_the_rfc_4648_vectors() {
    for (plain, expected) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(encoded(plain.as_bytes()), expected);
    }
    assert_eq!(encoded(&[0xFB, 0xFF, 0xBF]), "+/+/");
}

#[test]
fn known_types_come_from_the_content_type_and_then_the_extension() {
    for (declared, mime) in [
        ("image/png", "image/png"),
        ("IMAGE/JPEG; q=1", "image/jpeg"),
        ("image/gif", "image/gif"),
        ("image/bmp", "image/bmp"),
        ("image/tiff", "image/tiff"),
        ("image/webp", "image/webp"),
        ("image/svg+xml", "image/svg+xml"),
        ("image/x-emf", "image/emf"),
        ("image/x-wmf", "image/wmf"),
    ] {
        assert_eq!(known_content_type(declared), Some(mime));
    }
    for (part, mime) in [
        ("word/media/a.PNG", "image/png"),
        ("word/media/a.jpg", "image/jpeg"),
        ("word/media/a.jpeg", "image/jpeg"),
        ("word/media/a.gif", "image/gif"),
        ("word/media/a.bmp", "image/bmp"),
        ("word/media/a.tif", "image/tiff"),
        ("word/media/a.tiff", "image/tiff"),
        ("word/media/a.webp", "image/webp"),
        ("word/media/a.svg", "image/svg+xml"),
        ("word/media/a.emf", "image/emf"),
        ("word/media/a.wmf", "image/wmf"),
    ] {
        assert_eq!(known_extension(part), Some(mime));
    }
    assert_eq!(known_content_type("application/pdf"), None);
    assert_eq!(known_extension("word/media/a.pdf"), None);
    assert_eq!(known_extension("word/media/noextension"), None);
}

#[test]
fn images_stay_a_path_by_default() {
    let body = paragraph(&picture("A cat", "rId1"));
    let rels = relationship("rId1", "media/a.png");

    let text = text_of(
        &body,
        &rels,
        &[("word/media/a.png", b"abc")],
        &Options::default(),
    );

    assert_eq!(text, "![A cat](word/media/a.png)\n");
}

#[test]
fn an_embedded_image_is_a_reference_and_one_definition() {
    let body = paragraph(&picture("A cat", "rId1"));
    let rels = relationship("rId1", "media/a.png");

    let text = text_of(&body, &rels, &[("word/media/a.png", b"abc")], &embedding());

    assert_eq!(
        text,
        "![A cat][image-1]\n\n[image-1]: data:image/png;base64,YWJj\n"
    );
}

#[test]
fn a_picture_used_twice_has_one_definition() {
    let body = format!(
        "{}{}",
        paragraph(&picture("one", "rId1")),
        paragraph(&picture("two", "rId1"))
    );
    let rels = relationship("rId1", "media/a.png");

    let text = text_of(&body, &rels, &[("word/media/a.png", b"abc")], &embedding());

    assert_eq!(
        text,
        "![one][image-1]\n\n![two][image-1]\n\n[image-1]: data:image/png;base64,YWJj\n"
    );
}

#[test]
fn definitions_are_numbered_in_order_of_first_use() {
    let body = format!(
        "{}{}{}",
        paragraph(&picture("b", "rId2")),
        paragraph(&picture("a", "rId1")),
        paragraph(&picture("b again", "rId2"))
    );
    let rels = format!(
        "{}{}",
        relationship("rId1", "media/a.png"),
        relationship("rId2", "media/b.gif")
    );
    let media: [(&str, &[u8]); 2] = [("word/media/a.png", b"A"), ("word/media/b.gif", b"BB")];

    let text = text_of(&body, &rels, &media, &embedding());

    assert_eq!(
        text,
        "![b][image-1]\n\n![a][image-2]\n\n![b again][image-1]\n\n[image-1]: data:image/gif;base64,QkI=\n[image-2]: data:image/png;base64,QQ==\n"
    );
}

#[test]
fn a_header_picture_is_numbered_where_it_shows_and_repeats_with_one_definition() {
    let header = paragraph(&picture("logo", "rIdH"));
    let header_rels = relationship("rIdH", "media/h.png");
    let body = format!(
        "{}<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>{}<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>{}<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rId-header1\"/></w:sectPr>",
        paragraph(&picture("body", "rId1")),
        paragraph(&picture("body", "rId1")),
        paragraph(&picture("body", "rId1")),
    );
    let rels = relationship("rId1", "media/a.png");
    let media: [(&str, &[u8]); 2] = [("word/media/a.png", b"A"), ("word/media/h.png", b"HH")];

    let text = convert(
        &body,
        &[
            ("rels", &rels),
            ("header1", &header),
            ("header1-rels", &header_rels),
        ],
        &media,
        "",
        &embedding(),
    )
    .unwrap();

    assert_eq!(text.matches("![logo][image-1]").count(), 3);
    assert_eq!(text.matches("![body][image-2]").count(), 3);
    assert_eq!(text.matches("]: data:").count(), 2);
    assert!(text.ends_with(
        "[image-1]: data:image/png;base64,SEg=\n[image-2]: data:image/png;base64,QQ==\n"
    ));
}

#[test]
fn a_missing_part_keeps_the_path() {
    let body = paragraph(&picture("gone", "rId1"));
    let rels = relationship("rId1", "media/gone.png");

    assert_eq!(
        text_of(&body, &rels, &[], &embedding()),
        "![gone](word/media/gone.png)\n"
    );
}

#[test]
fn an_external_picture_keeps_its_url() {
    let body = paragraph(&picture("far", "rId1"));
    let rels = format!(
        r#"<Relationship Id="rId1" Type="{IMAGE_TYPE}" Target="media/a.png" TargetMode="External"/>"#
    );

    let text = text_of(&body, &rels, &[("word/media/a.png", b"abc")], &embedding());

    assert_eq!(text, "![far](media/a.png)\n");
}

#[test]
fn a_part_of_an_unknown_type_keeps_the_path() {
    let body = paragraph(&picture("odd", "rId1"));
    let rels = relationship("rId1", "media/a.dat");

    let text = text_of(&body, &rels, &[("word/media/a.dat", b"abc")], &embedding());

    assert_eq!(text, "![odd](word/media/a.dat)\n");
}

#[test]
fn a_declared_content_type_gives_the_type_of_a_part_with_another_extension() {
    let body = paragraph(&picture("odd", "rId1"));
    let rels = relationship("rId1", "media/a.dat");
    let types = r#"<Override PartName="/word/media/a.dat" ContentType="image/webp"/>"#;

    let text = convert(
        &body,
        &[("rels", &rels)],
        &[("word/media/a.dat", b"abc")],
        types,
        &embedding(),
    )
    .unwrap();

    assert_eq!(
        text,
        "![odd][image-1]\n\n[image-1]: data:image/webp;base64,YWJj\n"
    );
}

#[test]
fn a_default_content_type_applies_by_extension_and_an_unknown_one_falls_back_to_it() {
    let body = format!(
        "{}{}",
        paragraph(&picture("a", "rId1")),
        paragraph(&picture("b", "rId2"))
    );
    let rels = format!(
        "{}{}",
        relationship("rId1", "media/a.img"),
        relationship("rId2", "media/b.png")
    );
    let types = r#"<Default Extension="img" ContentType="image/x-wmf"/><Default Extension="png" ContentType="application/octet-stream"/>"#;
    let media: [(&str, &[u8]); 2] = [("word/media/a.img", b"A"), ("word/media/b.png", b"B")];

    let text = convert(&body, &[("rels", &rels)], &media, types, &embedding()).unwrap();

    assert!(text.contains("[image-1]: data:image/wmf;base64,QQ==\n"));
    assert!(text.contains("[image-2]: data:image/png;base64,Qg==\n"));
}

#[test]
fn embedded_images_work_in_cells_links_and_notes_with_the_same_escaping() {
    let linked = format!(
        r#"<w:hyperlink r:id="rIdL"><w:r>{}</w:r></w:hyperlink>"#,
        picture("a]b", "rId1")
    );
    let body = format!(
        "<w:tbl><w:tr><w:tc><w:p><w:r>{}</w:r></w:p></w:tc></w:tr></w:tbl><w:p>{linked}</w:p><w:p><w:r><w:footnoteReference w:id=\"1\"/></w:r></w:p>",
        picture("a|b", "rId1")
    );
    let rels = format!(
        r#"{}<Relationship Id="rIdL" Type="{LINK_TYPE}" Target="http://x.test/" TargetMode="External"/>"#,
        relationship("rId1", "media/a.png")
    );
    let note = format!(
        r#"<w:footnote w:id="1"><w:p><w:r>{}</w:r></w:p></w:footnote>"#,
        picture("n", "rId1")
    );
    let note_rels = relationship("rId1", "media/a.png");

    let text = convert(
        &body,
        &[
            ("rels", &rels),
            ("footnotes", &note),
            ("footnotes-rels", &note_rels),
        ],
        &[("word/media/a.png", b"abc")],
        "",
        &embedding(),
    )
    .unwrap();

    assert_eq!(
        text,
        "| ![a\\|b][image-1] |\n| --- |\n\n[![a\\]b][image-1]](http://x.test/)\n\n[^1]\n\n[^1]: ![n][image-1]\n\n[image-1]: data:image/png;base64,YWJj\n"
    );
}

#[test]
fn a_picture_used_many_times_appears_once_in_the_output() {
    let size = 3 * 1024 * 1024;
    let big = vec![0u8; size];
    let uses = 300;
    let body: String = (0..uses)
        .map(|_| paragraph(&picture("x", "rId1")))
        .collect();
    let rels = relationship("rId1", "media/a.png");

    let text = text_of(&body, &rels, &[("word/media/a.png", &big)], &embedding());

    let copy = size.div_ceil(3) * 4;
    assert_eq!(text.matches("base64,").count(), 1);
    assert_eq!(text.matches("![x][image-1]").count(), uses);
    assert!(text.len() >= copy);
    assert!(text.len() < copy + uses * 20 + 100);
}

#[test]
fn the_bytes_of_an_embedded_picture_count_once_against_the_total_limit() {
    let size = 1024 * 1024;
    let big = vec![7u8; size];
    let uses = 100;
    let body: String = (0..uses)
        .map(|_| paragraph(&picture("x", "rId1")))
        .collect();
    let rels = relationship("rId1", "media/a.png");
    let media: [(&str, &[u8]); 1] = [("word/media/a.png", &big)];
    let tight = Limits {
        max_total_bytes: 512 * 1024,
        ..Limits::default()
    };
    let roomy = Limits {
        max_total_bytes: size as u64 + 256 * 1024,
        ..Limits::default()
    };

    let refused = convert(
        &body,
        &[("rels", &rels)],
        &media,
        "",
        &embedding().limits(tight.clone()),
    );
    let paths = convert(
        &body,
        &[("rels", &rels)],
        &media,
        "",
        &Options::default().limits(tight),
    );
    let allowed = convert(
        &body,
        &[("rels", &rels)],
        &media,
        "",
        &embedding().limits(roomy),
    );

    assert_eq!(refused.unwrap_err().kind(), ErrorKind::LimitExceeded);
    assert!(paths.is_ok());
    assert!(allowed.is_ok());
}

#[test]
fn the_part_limit_refuses_an_oversized_embedded_picture() {
    let body = paragraph(&picture("x", "rId1"));
    let rels = relationship("rId1", "media/a.png");
    let limits = Limits {
        max_part_bytes: 1000,
        ..Limits::default()
    };

    let result = convert(
        &body,
        &[("rels", &rels)],
        &[("word/media/a.png", &[1u8; 2000])],
        "",
        &embedding().limits(limits),
    );

    assert_eq!(result.unwrap_err().kind(), ErrorKind::LimitExceeded);
}

#[test]
fn a_picture_that_nothing_shows_is_not_read() {
    let body = paragraph(&picture("x", "rId1"));
    let rels = format!(
        "{}{}",
        relationship("rId1", "media/a.png"),
        relationship("rId2", "media/unused.png")
    );
    let big = vec![9u8; 1024 * 1024];
    let limits = Limits {
        max_total_bytes: 300 * 1024,
        ..Limits::default()
    };
    let media: [(&str, &[u8]); 2] = [
        ("word/media/a.png", b"abc"),
        ("word/media/unused.png", &big),
    ];

    let text = convert(
        &body,
        &[("rels", &rels)],
        &media,
        "",
        &embedding().limits(limits),
    );

    assert!(text.is_ok());
}
