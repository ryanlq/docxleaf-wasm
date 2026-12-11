use super::*;

const PACKAGE_OPEN: &str =
    r#"<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage">"#;

#[test]
fn xml_and_binary_parts_come_out_with_their_content_types() {
    let xml = format!(
        r#"{PACKAGE_OPEN}<pkg:part pkg:name="/word/a.xml" pkg:contentType="text/xml"><pkg:xmlData><a xmlns="urn:a">one</a></pkg:xmlData></pkg:part><pkg:part pkg:name="/word/b.bin" pkg:contentType="image/png"><pkg:binaryData>aGk=</pkg:binaryData></pkg:part></pkg:package>"#
    );
    let parts = parts(xml.as_bytes(), &Limits::default()).unwrap();
    assert_eq!(
        parts[0],
        (
            "/word/a.xml".to_string(),
            br#"<a xmlns="urn:a">one</a>"#.to_vec()
        )
    );
    assert_eq!(parts[1], ("/word/b.bin".to_string(), b"hi".to_vec()));
    let types = String::from_utf8(parts[2].1.clone()).unwrap();
    assert!(types.contains(r#"<Override PartName="/word/a.xml" ContentType="text/xml"/>"#));
    assert!(types.contains(r#"<Override PartName="/word/b.bin" ContentType="image/png"/>"#));
}

#[test]
fn only_a_package_root_is_a_flat_package() {
    assert!(is_package(
        format!("{PACKAGE_OPEN}</pkg:package>").as_bytes()
    ));
    assert!(!is_package(b"<html><body/></html>"));
    assert!(parts(b"<package/>", &Limits::default()).is_none());
}

#[test]
fn too_many_parts_are_not_read() {
    let limits = Limits {
        max_entries: 3,
        ..Limits::default()
    };
    let part = r#"<pkg:part pkg:name="/p.xml"><pkg:xmlData><p/></pkg:xmlData></pkg:part>"#;
    let xml = format!("{PACKAGE_OPEN}{}</pkg:package>", part.repeat(5));
    assert!(parts(xml.as_bytes(), &limits).is_none());
    let xml = format!("{PACKAGE_OPEN}{}</pkg:package>", part.repeat(2));
    assert_eq!(parts(xml.as_bytes(), &limits).unwrap().len(), 3);
}
