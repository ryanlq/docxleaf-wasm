use super::*;

#[test]
fn byte_order_marks_choose_the_encoding() {
    assert_eq!(decode(b"\xef\xbb\xbfcaf\xc3\xa9"), "café");
    assert_eq!(decode(b"\xff\xfeh\x00i\x00"), "hi");
    assert_eq!(decode(b"\xfe\xff\x00h\x00i"), "hi");
}

#[test]
fn bytes_that_are_not_utf8_read_as_windows_1252() {
    assert_eq!(decode(b"caf\xe9 \x93q\x94"), "café \u{201c}q\u{201d}");
}

#[test]
fn characters_outside_a_document_are_dropped() {
    assert_eq!(decode(b"a\x01b\x0ec"), "abc");
}

#[test]
fn a_plain_html_message_is_its_own_part() {
    let message = b"Content-Type: text/html\r\n\r\n<p>x</p>";
    assert_eq!(first_html_part(message), Some(b"<p>x</p>".to_vec()));
}

#[test]
fn folded_headers_and_quoted_boundaries_are_read() {
    let message = concat!(
        "Content-Type: multipart/related;\r\n",
        "\tboundary=\"----=_x\"\r\n\r\n",
        "preamble\r\n",
        "------=_x\r\n",
        "Content-Type: image/png\r\n\r\n",
        "png\r\n",
        "------=_x\r\n",
        "Content-Type: TEXT/HTML\r\n\r\n",
        "<p>found</p>\r\n",
        "------=_x--\r\n",
    );
    assert_eq!(
        first_html_part(message.as_bytes()),
        Some(b"<p>found</p>".to_vec())
    );
}

#[test]
fn a_message_without_html_has_no_part() {
    assert_eq!(first_html_part(b"Content-Type: text/plain\r\n\r\nhi"), None);
}

#[test]
fn quoted_printable_keeps_bad_escapes() {
    assert_eq!(quoted_printable(b"a=3Db=\r\nc=ZZ="), b"a=bc=ZZ=".to_vec());
}

#[test]
fn base64_skips_whitespace_and_stops_at_padding() {
    assert_eq!(base64(b"aGVs\r\nbG8=\r\n"), b"hello".to_vec());
}
