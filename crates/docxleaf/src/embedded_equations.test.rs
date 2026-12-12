use crate::fixture::compound;
use crate::fixture::docx_with_media;
use crate::fixture::read;

const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn equation_native(records: &[u8]) -> Vec<u8> {
    let mut body = vec![5, 1, 0, 6, 9];
    body.extend_from_slice(b"DSMT6\0");
    body.push(0);
    body.extend_from_slice(records);
    body.push(0);
    let mut bytes = vec![0u8; 28];
    bytes[0] = 28;
    bytes[8..12].copy_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
    bytes.extend(body);
    bytes
}

fn x_squared() -> Vec<u8> {
    compound(
        "Equation Native",
        &equation_native(&[
            1, 0, 2, 0, 0x83, b'x', 0, 3, 0, 28, 0, 0, 1, 1, 1, 0, 2, 0, 0x88, b'2', 0, 0, 0, 0,
        ]),
    )
}

fn object(program: &str, ole: &str) -> String {
    format!(
        r#"<w:r><w:object xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"><v:shape id="s1" style="width:20pt;height:12pt"><v:imagedata r:id="picture" o:title=""/></v:shape><o:OLEObject Type="Embed" ProgID="{program}" ShapeID="s1" DrawAspect="Content" ObjectID="_1" r:id="{ole}"/></w:object></w:r>"#
    )
}

fn markdown(body: &str, embedding: &[u8]) -> String {
    let relationships = format!(
        r#"<Relationship Id="picture" Type="{RELATIONSHIPS}/image" Target="media/image1.wmf"/><Relationship Id="ole1" Type="{RELATIONSHIPS}/oleObject" Target="embeddings/oleObject1.bin"/><Relationship Id="ole2" Type="{RELATIONSHIPS}/oleObject" Target="embeddings/oleObject1.bin"/>"#
    );
    let bytes = docx_with_media(
        body,
        &[("rels", &relationships)],
        &[
            ("word/media/image1.wmf", b"wmf"),
            ("word/embeddings/oleObject1.bin", embedding),
        ],
        "",
    );
    read(&bytes)
        .unwrap()
        .to_markdown(crate::options::RenderFlags::default())
        .text
}

fn paragraph(runs: &str) -> String {
    format!(r#"<w:p><w:r><w:t xml:space="preserve">area </w:t></w:r>{runs}</w:p>"#)
}

#[test]
fn an_equation_object_reads_as_latex() {
    let text = markdown(&paragraph(&object("Equation.DSMT4", "ole1")), &x_squared());
    assert_eq!(text, "area $x^{2}$\n");
}

#[test]
fn an_equation_editor_3_object_reads_as_latex() {
    let text = markdown(&paragraph(&object("Equation.3", "ole1")), &x_squared());
    assert_eq!(text, "area $x^{2}$\n");
}

#[test]
fn other_embedded_objects_keep_their_picture() {
    let text = markdown(&paragraph(&object("Excel.Sheet.12", "ole1")), &x_squared());
    assert_eq!(text, "area ![](word/media/image1.wmf)\n");
}

#[test]
fn an_equation_that_cannot_be_read_keeps_its_picture() {
    for embedding in [
        b"not a compound file".to_vec(),
        compound("Contents", b"x"),
        compound("Equation Native", &equation_native(&[1, 0, 50])),
    ] {
        let text = markdown(&paragraph(&object("Equation.DSMT4", "ole1")), &embedding);
        assert_eq!(text, "area ![](word/media/image1.wmf)\n");
    }
}

#[test]
fn equations_side_by_side_stay_apart() {
    let runs = object("Equation.DSMT4", "ole1") + &object("Equation.DSMT4", "ole2");
    let text = markdown(&paragraph(&runs), &x_squared());
    assert_eq!(text, "area $x^{2}$ $x^{2}$\n");
}

fn picture() -> String {
    r#"<w:r><w:pict xmlns:v="urn:schemas-microsoft-com:vml"><v:shape id="s2" style="width:20pt;height:12pt"><v:imagedata r:id="picture"/></v:shape></w:pict></w:r>"#.to_string()
}

fn text(text: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

#[test]
fn a_picture_of_an_equation_reads_as_that_equation() {
    let runs = object("Equation.3", "ole1") + &text(" and ") + &picture();
    let text = markdown(&paragraph(&runs), &x_squared());
    assert_eq!(text, "area $x^{2}$ and $x^{2}$\n");
}

#[test]
fn a_picture_of_an_equation_reads_as_that_equation_before_the_object_too() {
    let runs = picture() + &text(" and ") + &object("Equation.3", "ole1");
    let text = markdown(&paragraph(&runs), &x_squared());
    assert_eq!(text, "area $x^{2}$ and $x^{2}$\n");
}

#[test]
fn a_picture_of_a_long_equation_stays_a_picture() {
    let long = long_equation(300);
    let runs = object("Equation.3", "ole1") + &text(" and ") + &picture();
    let text = markdown(&paragraph(&runs), &long);
    assert_eq!(
        text,
        format!(
            "area ${}$ and ![](word/media/image1.wmf)\n",
            "x".repeat(300)
        )
    );
}

#[test]
fn a_picture_of_another_image_stays_a_picture() {
    let runs = object("Excel.Sheet.12", "ole1") + &text(" and ") + &picture();
    let text = markdown(&paragraph(&runs), &x_squared());
    assert_eq!(
        text,
        "area ![](word/media/image1.wmf) and ![](word/media/image1.wmf)\n"
    );
}

fn long_equation(length: usize) -> Vec<u8> {
    let mut records = vec![1, 0];
    for _ in 0..length {
        records.extend_from_slice(&[2, 0, 0x83, b'x', 0]);
    }
    records.push(0);
    compound("Equation Native", &equation_native(&records))
}

#[test]
fn a_picture_of_two_different_equations_stays_a_picture() {
    let relationships = format!(
        r#"<Relationship Id="picture" Type="{RELATIONSHIPS}/image" Target="media/image1.wmf"/><Relationship Id="ole1" Type="{RELATIONSHIPS}/oleObject" Target="embeddings/oleObject1.bin"/><Relationship Id="ole2" Type="{RELATIONSHIPS}/oleObject" Target="embeddings/oleObject2.bin"/>"#
    );
    let runs =
        object("Equation.3", "ole1") + &object("Equation.3", "ole2") + &text(" and ") + &picture();
    let bytes = docx_with_media(
        &paragraph(&runs),
        &[("rels", &relationships)],
        &[
            ("word/media/image1.wmf", b"wmf"),
            ("word/embeddings/oleObject1.bin", &x_squared()),
            ("word/embeddings/oleObject2.bin", &long_equation(3)),
        ],
        "",
    );
    let text = read(&bytes)
        .unwrap()
        .to_markdown(crate::options::RenderFlags::default())
        .text;
    assert_eq!(text, "area $x^{2}$ $xxx$ and ![](word/media/image1.wmf)\n");
}

#[test]
fn repeated_pictures_of_an_equation_stay_within_the_size_of_the_input() {
    let store = format!(
        r#"<d:data xmlns:d="urn:data"><d:items>{}</d:items></d:data>"#,
        "<d:item/>".repeat(1 << 14)
    );
    let relationships = format!(
        r#"<Relationship Id="picture" Type="{RELATIONSHIPS}/image" Target="media/image1.wmf"/><Relationship Id="ole1" Type="{RELATIONSHIPS}/oleObject" Target="embeddings/oleObject1.bin"/><Relationship Id="store" Type="{RELATIONSHIPS}/customXml" Target="../customXml/item1.xml"/>"#
    );
    let section = format!(
        r#"<w:sdt xmlns:w15="http://schemas.microsoft.com/office/word/2012/wordml"><w:sdtPr><w15:dataBinding w:prefixMappings="xmlns:d='urn:data'" w:xpath="/d:data[1]/d:items[1]/d:item"/><w15:repeatingSection/></w:sdtPr><w:sdtContent><w:sdt><w:sdtPr><w15:repeatingSectionItem/></w:sdtPr><w:sdtContent><w:p>{}</w:p></w:sdtContent></w:sdt></w:sdtContent></w:sdt>"#,
        picture()
    );
    let body = paragraph(&object("Equation.3", "ole1")) + &section;
    let bytes = docx_with_media(
        &body,
        &[("rels", &relationships)],
        &[
            ("word/media/image1.wmf", b"wmf"),
            ("word/embeddings/oleObject1.bin", &long_equation(250)),
            ("customXml/item1.xml", store.as_bytes()),
        ],
        "",
    );
    let text = read(&bytes)
        .unwrap()
        .to_markdown(crate::options::RenderFlags::default())
        .text;
    let equation = format!("${}$", "x".repeat(250));
    let shown = text.matches(&equation).count();
    assert!(shown > 4, "{shown} {}", text.len());
    assert!(text.contains("![](word/media/image1.wmf)"));
    assert!(
        text.len() < 4 * (body.len() + store.len()) + (1 << 21),
        "{}",
        text.len()
    );
}
