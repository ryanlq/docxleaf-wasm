use quick_xml::NsReader;
use quick_xml::escape::escape;
use quick_xml::events::BytesStart;
use quick_xml::events::Event;
use quick_xml::name::Namespace;
use quick_xml::name::ResolveResult;

use crate::html::text::base64;
use crate::limits::Limits;
use crate::xml::decode;

const PACKAGE: &str = "http://schemas.microsoft.com/office/2006/xmlPackage";
const CONTENT_TYPES: &str = "[Content_Types].xml";

pub(crate) fn is_package(bytes: &[u8]) -> bool {
    let Ok(text) = decode(bytes) else {
        return false;
    };
    let mut reader = NsReader::from_str(&text);
    loop {
        match reader.read_resolved_event() {
            Ok((namespace, Event::Start(start) | Event::Empty(start))) => {
                return is_package_name(&namespace, &start, "package");
            }
            Ok((_, Event::Eof)) | Err(_) => return false,
            Ok(_) => {}
        }
    }
}

pub(crate) fn parts(bytes: &[u8], limits: &Limits) -> Option<Vec<(String, Vec<u8>)>> {
    let text = decode(bytes).ok()?;
    let mut reader = NsReader::from_str(&text);
    let mut parts: Vec<(String, Vec<u8>)> = Vec::new();
    let mut types = String::from(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
    );
    let mut part: Option<String> = None;
    let mut depth = 0usize;
    loop {
        if parts.len() >= limits.max_entries {
            return None;
        }
        let (namespace, event) = reader.read_resolved_event().ok()?;
        match event {
            Event::Start(start) => {
                if depth == 0 && !is_package_name(&namespace, &start, "package") {
                    return None;
                }
                if is_package_name(&namespace, &start, "part") {
                    let name = attribute(&start, "name")?;
                    if let Some(content_type) = attribute(&start, "contentType") {
                        types.push_str(&format!(
                            r#"<Override PartName="/{}" ContentType="{}"/>"#,
                            escape(name.trim_start_matches('/')),
                            escape(content_type)
                        ));
                    }
                    part = Some(name);
                } else if let Some(name) = part.as_ref() {
                    let end = start.to_end().into_owned();
                    if is_package_name(&namespace, &start, "xmlData") {
                        let span = reader.read_to_end(end.name()).ok()?;
                        let start = usize::try_from(span.start).ok()?;
                        let stop = usize::try_from(span.end).ok()?;
                        let data = text.get(start..stop)?.trim();
                        parts.push((name.clone(), data.as_bytes().to_vec()));
                        continue;
                    }
                    if is_package_name(&namespace, &start, "binaryData") {
                        let data = reader.read_text(end.name()).ok()?;
                        parts.push((name.clone(), base64(data.as_bytes())));
                        continue;
                    }
                }
                depth += 1;
                if depth > limits.max_depth {
                    return None;
                }
            }
            Event::Empty(_) if depth == 0 => return None,
            Event::End(_) => {
                depth = depth.checked_sub(1)?;
                if depth == 1 {
                    part = None;
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    types.push_str("</Types>");
    parts.push((CONTENT_TYPES.to_string(), types.into_bytes()));
    Some(parts)
}

fn is_package_name(namespace: &ResolveResult<'_>, start: &BytesStart<'_>, local: &str) -> bool {
    matches!(namespace, ResolveResult::Bound(Namespace(uri)) if *uri == PACKAGE)
        && start.local_name().into_inner() == local
}

fn attribute(start: &BytesStart<'_>, local: &str) -> Option<String> {
    start
        .attributes()
        .flatten()
        .find(|attribute| attribute.key.local_name().into_inner() == local)
        .and_then(|attribute| {
            attribute
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .ok()
                .map(|value| value.into_owned())
        })
}

#[cfg(test)]
#[path = "flat.test.rs"]
mod tests;
