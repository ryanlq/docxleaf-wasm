use std::borrow::Cow;

use super::entities;
use super::text::windows_1252;
use crate::xml::is_document_char;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Token<'s> {
    Text(&'s str),
    Start(Tag),
    End(String),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Tag {
    pub(crate) name: String,
    pub(crate) attributes: Vec<(String, String)>,
}

impl Tag {
    pub(crate) fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

const RAW_TEXT: [&str; 7] = [
    "script", "style", "title", "textarea", "xmp", "noscript", "template",
];

pub(crate) struct Tokens<'s> {
    text: &'s str,
    at: usize,
    raw: Option<String>,
}

impl<'s> Tokens<'s> {
    pub(crate) fn new(text: &'s str) -> Self {
        Self {
            text,
            at: 0,
            raw: None,
        }
    }

    fn rest(&self) -> &'s str {
        self.text.get(self.at..).unwrap_or_default()
    }

    fn raw_text(&mut self, name: &str) -> &'s str {
        let rest = self.rest();
        let mut from = 0;
        while let Some(found) = rest.get(from..).and_then(|tail| tail.find("</")) {
            let start = from + found;
            let after = rest.get(start + 2..).unwrap_or_default();
            let matches = after
                .get(..name.len())
                .is_some_and(|candidate| candidate.eq_ignore_ascii_case(name))
                && !after
                    .as_bytes()
                    .get(name.len())
                    .is_some_and(u8::is_ascii_alphanumeric);
            if matches {
                self.at += start;
                return rest.get(..start).unwrap_or_default();
            }
            from = start + 2;
        }
        self.at = self.text.len();
        rest
    }

    fn skip_past(&mut self, end: &str) {
        let rest = self.rest();
        self.at = match rest.find(end) {
            Some(found) => self.at + found + end.len(),
            None => self.text.len(),
        };
    }

    fn start_tag(&mut self) -> Option<Tag> {
        let bytes = self.text.as_bytes();
        let mut at = self.at + 1;
        let name_start = at;
        while bytes
            .get(at)
            .is_some_and(|byte| !byte.is_ascii_whitespace() && !matches!(byte, b'/' | b'>'))
        {
            at += 1;
        }
        let name = self.text.get(name_start..at)?.to_ascii_lowercase();
        let mut attributes = Vec::new();
        loop {
            while bytes
                .get(at)
                .is_some_and(|byte| byte.is_ascii_whitespace() || *byte == b'/')
            {
                at += 1;
            }
            match bytes.get(at) {
                None => {
                    self.at = self.text.len();
                    return None;
                }
                Some(b'>') => {
                    self.at = at + 1;
                    return Some(Tag { name, attributes });
                }
                Some(_) => {}
            }
            let key_start = at;
            at += 1;
            while bytes.get(at).is_some_and(|byte| {
                !byte.is_ascii_whitespace() && !matches!(byte, b'=' | b'>' | b'/')
            }) {
                at += 1;
            }
            let key = self.text.get(key_start..at)?.to_ascii_lowercase();
            while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
                at += 1;
            }
            let mut value = String::new();
            if bytes.get(at) == Some(&b'=') {
                at += 1;
                while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
                    at += 1;
                }
                let raw = match bytes.get(at) {
                    Some(quote @ (b'"' | b'\'')) => {
                        let start = at + 1;
                        let end = self
                            .text
                            .get(start..)?
                            .find(char::from(*quote))
                            .map_or(self.text.len(), |found| start + found);
                        at = (end + 1).min(self.text.len());
                        self.text.get(start..end)?
                    }
                    _ => {
                        let start = at;
                        while bytes
                            .get(at)
                            .is_some_and(|byte| !byte.is_ascii_whitespace() && *byte != b'>')
                        {
                            at += 1;
                        }
                        self.text.get(start..at)?
                    }
                };
                value = decode_entities(raw).into_owned();
            }
            if !attributes.iter().any(|(existing, _)| *existing == key) {
                attributes.push((key, value));
            }
        }
    }

    fn end_tag(&mut self) -> Option<String> {
        let bytes = self.text.as_bytes();
        let start = self.at + 2;
        let mut at = start;
        while bytes
            .get(at)
            .is_some_and(|byte| !byte.is_ascii_whitespace() && !matches!(byte, b'/' | b'>'))
        {
            at += 1;
        }
        let name = self.text.get(start..at)?.to_ascii_lowercase();
        self.skip_past(">");
        Some(name)
    }
}

impl<'s> Iterator for Tokens<'s> {
    type Item = Token<'s>;

    fn next(&mut self) -> Option<Token<'s>> {
        if let Some(name) = self.raw.take() {
            let text = self.raw_text(&name);
            if !text.is_empty() {
                return Some(Token::Text(text));
            }
        }
        loop {
            let rest = self.rest();
            if rest.is_empty() {
                return None;
            }
            let Some(open) = rest.find('<') else {
                self.at = self.text.len();
                return Some(Token::Text(rest));
            };
            if open > 0 {
                self.at += open;
                return Some(Token::Text(rest.get(..open).unwrap_or_default()));
            }
            let after = rest.as_bytes().get(1).copied();
            match after {
                Some(b'!') if rest.starts_with("<!--") => {
                    self.at += 4;
                    self.skip_past("-->");
                }
                Some(b'!' | b'?') => self.skip_past(">"),
                Some(b'/') => {
                    if rest.as_bytes().get(2).is_some_and(u8::is_ascii_alphabetic) {
                        if let Some(name) = self.end_tag() {
                            return Some(Token::End(name));
                        }
                    } else {
                        self.skip_past(">");
                    }
                }
                Some(byte) if byte.is_ascii_alphabetic() => {
                    let tag = self.start_tag()?;
                    if RAW_TEXT.contains(&tag.name.as_str()) {
                        self.raw = Some(tag.name.clone());
                    }
                    return Some(Token::Start(tag));
                }
                _ => {
                    self.at += 1;
                    return Some(Token::Text("<"));
                }
            }
        }
    }
}

const MAX_ENTITY_CHARS: usize = 10;

pub(crate) fn decode_entities(text: &str) -> Cow<'_, str> {
    if !text.contains('&') {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(rest.get(..at).unwrap_or_default());
        let after = rest.get(at + 1..).unwrap_or_default();
        match entity(after) {
            Some((character, used)) => {
                out.push(character);
                rest = after.get(used..).unwrap_or_default();
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

fn entity(after: &str) -> Option<(char, usize)> {
    if let Some(number) = after.strip_prefix('#') {
        let (digits, radix, skip) = match number.strip_prefix(['x', 'X']) {
            Some(hex) => (hex, 16, 2),
            None => (number, 10, 1),
        };
        let length = digits
            .bytes()
            .take_while(|byte| char::from(*byte).is_digit(radix))
            .count();
        if length == 0 {
            return None;
        }
        let value = digits.bytes().take(length).fold(0u32, |value, byte| {
            let digit = char::from(byte).to_digit(radix).unwrap_or(0);
            value.saturating_mul(radix).saturating_add(digit)
        });
        let used = skip + length + usize::from(digits.as_bytes().get(length) == Some(&b';'));
        let character = match value {
            0x80..=0x9f => windows_1252(u8::try_from(value).ok()?),
            _ => char::from_u32(value)
                .filter(|character| is_document_char(*character))
                .unwrap_or('\u{fffd}'),
        };
        return Some((character, used));
    }
    let length = after
        .bytes()
        .take(MAX_ENTITY_CHARS)
        .take_while(u8::is_ascii_alphanumeric)
        .count();
    let name = after.get(..length)?;
    if after.as_bytes().get(length) != Some(&b';') {
        return None;
    }
    entities::named(name).map(|character| (character, length + 1))
}

#[cfg(test)]
#[path = "tokens.test.rs"]
mod tests;
