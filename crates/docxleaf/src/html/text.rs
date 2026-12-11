use crate::xml::is_document_char;

const WINDOWS_1252: [char; 32] = [
    '\u{20ac}', '\u{81}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{2c6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8d}', '\u{17d}', '\u{8f}',
    '\u{90}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{2dc}', '\u{2122}', '\u{161}', '\u{203a}', '\u{153}', '\u{9d}', '\u{17e}', '\u{178}',
];

pub(crate) fn windows_1252(byte: u8) -> char {
    match byte {
        0x80..=0x9f => WINDOWS_1252
            .get(usize::from(byte - 0x80))
            .copied()
            .unwrap_or('\u{fffd}'),
        _ => char::from(byte),
    }
}

pub(crate) fn decode(bytes: &[u8]) -> String {
    let text = if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(rest).into_owned()
    } else if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        utf16(rest, u16::from_le_bytes)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        utf16(rest, u16::from_be_bytes)
    } else {
        match std::str::from_utf8(bytes) {
            Ok(text) => text.to_string(),
            Err(_) => bytes.iter().map(|byte| windows_1252(*byte)).collect(),
        }
    };
    if text.chars().all(is_document_char) {
        text
    } else {
        text.chars()
            .filter(|character| is_document_char(*character))
            .collect()
    }
}

fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let (pairs, _) = bytes.as_chunks::<2>();
    char::decode_utf16(pairs.iter().map(|pair| unit(*pair)))
        .map(|decoded| decoded.unwrap_or('\u{fffd}'))
        .collect()
}

pub(crate) fn first_html_part(message: &[u8]) -> Option<Vec<u8>> {
    let (headers, body) = split_headers(message);
    let content_type = header(headers, "content-type").unwrap_or_default();
    let media = media_type(&content_type);
    if !media.starts_with("multipart/") {
        return (media.is_empty() || media == "text/html")
            .then(|| transfer_decode(body, header(headers, "content-transfer-encoding")));
    }
    let boundary = parameter(&content_type, "boundary")?;
    let delimiter = format!("--{boundary}");
    let mut parts = split_parts(body, delimiter.as_bytes());
    parts.find_map(|part| {
        let (headers, body) = split_headers(part);
        let content_type = header(headers, "content-type").unwrap_or_default();
        (media_type(&content_type) == "text/html")
            .then(|| transfer_decode(body, header(headers, "content-transfer-encoding")))
    })
}

fn split_headers(message: &[u8]) -> (&[u8], &[u8]) {
    let mut at = 0;
    while at < message.len() {
        let line_end = message
            .get(at..)
            .and_then(|rest| rest.iter().position(|byte| *byte == b'\n'))
            .map_or(message.len(), |found| at + found);
        let line = message.get(at..line_end).unwrap_or_default();
        let next = (line_end + 1).min(message.len());
        if line.iter().all(|byte| *byte == b'\r') {
            return (
                message.get(..at).unwrap_or_default(),
                message.get(next..).unwrap_or_default(),
            );
        }
        at = next;
    }
    (message, &[])
}

fn header(headers: &[u8], name: &str) -> Option<String> {
    let text = String::from_utf8_lossy(headers);
    let mut found: Option<String> = None;
    let mut collecting = false;
    for line in text.split('\n') {
        let line = line.trim_end_matches('\r');
        if line.starts_with([' ', '\t']) {
            if collecting && let Some(value) = &mut found {
                value.push(' ');
                value.push_str(line.trim());
            }
            continue;
        }
        if found.is_some() {
            collecting = false;
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case(name) {
            found = Some(value.trim().to_string());
            collecting = true;
        }
    }
    found
}

fn media_type(content_type: &str) -> String {
    content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

fn parameter(content_type: &str, name: &str) -> Option<String> {
    content_type.split(';').skip(1).find_map(|part| {
        let (key, value) = part.split_once('=')?;
        key.trim()
            .eq_ignore_ascii_case(name)
            .then(|| value.trim().trim_matches('"').to_string())
    })
}

fn split_parts<'m>(body: &'m [u8], delimiter: &'m [u8]) -> impl Iterator<Item = &'m [u8]> {
    let mut starts = Vec::new();
    let mut at = 0;
    while at < body.len() {
        let line_end = body
            .get(at..)
            .and_then(|rest| rest.iter().position(|byte| *byte == b'\n'))
            .map_or(body.len(), |found| at + found);
        let line = body.get(at..line_end).unwrap_or_default();
        if line.starts_with(delimiter) {
            starts.push((at, (line_end + 1).min(body.len())));
        }
        at = line_end + 1;
    }
    let ends: Vec<usize> = starts.iter().skip(1).map(|(start, _)| *start).collect();
    starts
        .into_iter()
        .zip(ends)
        .filter_map(move |((_, content), end)| body.get(content..end))
        .map(without_line_end)
}

fn without_line_end(part: &[u8]) -> &[u8] {
    let part = part.strip_suffix(b"\n").unwrap_or(part);
    part.strip_suffix(b"\r").unwrap_or(part)
}

fn transfer_decode(body: &[u8], encoding: Option<String>) -> Vec<u8> {
    match encoding.map(|encoding| encoding.to_ascii_lowercase()) {
        Some(encoding) if encoding == "quoted-printable" => quoted_printable(body),
        Some(encoding) if encoding == "base64" => base64(body),
        _ => body.to_vec(),
    }
}

fn quoted_printable(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len());
    let mut at = 0;
    while let Some(byte) = body.get(at).copied() {
        if byte != b'=' {
            out.push(byte);
            at += 1;
            continue;
        }
        match (body.get(at + 1).copied(), body.get(at + 2).copied()) {
            (Some(b'\r'), Some(b'\n')) => at += 3,
            (Some(b'\n'), _) => at += 2,
            (Some(high), Some(low)) => match (hex(high), hex(low)) {
                (Some(high), Some(low)) => {
                    out.push(high * 16 + low);
                    at += 3;
                }
                _ => {
                    out.push(b'=');
                    at += 1;
                }
            },
            _ => {
                out.push(b'=');
                at += 1;
            }
        }
    }
    out
}

fn hex(byte: u8) -> Option<u8> {
    char::from(byte)
        .to_digit(16)
        .and_then(|digit| u8::try_from(digit).ok())
}

pub(crate) fn base64(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() / 4 * 3);
    let mut buffer: u32 = 0;
    let mut bits = 0;
    for byte in body {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => continue,
        };
        buffer = ((buffer << 6) | u32::from(value)) & 0x3_ffff;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.extend(u8::try_from((buffer >> bits) & 0xff).ok());
        }
    }
    out
}

#[cfg(test)]
#[path = "text.test.rs"]
mod tests;
