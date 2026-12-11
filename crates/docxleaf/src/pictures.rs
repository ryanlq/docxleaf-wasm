use std::collections::HashMap;

use crate::anchors::for_each_inlines;
use crate::error::Error;
use crate::model::Document;
use crate::model::ImageTarget;
use crate::model::Inline;
use crate::model::Picture;
use crate::model::PictureSource;
use crate::package::Package;

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

const CONTENT_TYPES: [(&str, &str); 14] = [
    ("image/png", "image/png"),
    ("image/jpeg", "image/jpeg"),
    ("image/jpg", "image/jpeg"),
    ("image/pjpeg", "image/jpeg"),
    ("image/gif", "image/gif"),
    ("image/bmp", "image/bmp"),
    ("image/tiff", "image/tiff"),
    ("image/webp", "image/webp"),
    ("image/svg+xml", "image/svg+xml"),
    ("image/x-emf", "image/emf"),
    ("image/emf", "image/emf"),
    ("image/x-wmf", "image/wmf"),
    ("image/wmf", "image/wmf"),
    ("image/x-png", "image/png"),
];

const EXTENSIONS: [(&str, &str); 12] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("jpe", "image/jpeg"),
    ("gif", "image/gif"),
    ("bmp", "image/bmp"),
    ("tif", "image/tiff"),
    ("tiff", "image/tiff"),
    ("webp", "image/webp"),
    ("svg", "image/svg+xml"),
    ("emf", "image/emf"),
    ("wmf", "image/wmf"),
];

struct Embedder<'p, 'a> {
    package: &'p mut Package<'a>,
    known: HashMap<String, Option<usize>>,
    pictures: Vec<Picture>,
    failure: Option<Error>,
}

impl Embedder<'_, '_> {
    fn picture_of(&mut self, part: &str) -> Result<Option<usize>, Error> {
        if let Some(found) = self.known.get(part) {
            return Ok(*found);
        }
        let found = match mime_of(self.package, part)? {
            Some(mime) => {
                self.pictures.push(Picture {
                    source: PictureSource::Part(part.to_string()),
                    mime,
                });
                Some(self.pictures.len().saturating_sub(1))
            }
            None => None,
        };
        self.known.insert(part.to_string(), found);
        Ok(found)
    }

    fn visit(&mut self, inlines: &mut [Inline]) {
        for inline in inlines {
            match inline {
                Inline::Image {
                    target: Some(target @ ImageTarget::Part(_)),
                    ..
                } => {
                    if self.failure.is_some() {
                        continue;
                    }
                    let ImageTarget::Part(part) = &*target else {
                        continue;
                    };
                    match self.picture_of(&part.clone()) {
                        Ok(Some(index)) => *target = ImageTarget::Embedded(index),
                        Ok(None) => {}
                        Err(error) => self.failure = Some(error),
                    }
                }
                Inline::Link { inlines, .. } => self.visit(inlines),
                _ => {}
            }
        }
    }
}

pub(crate) fn embed(document: &mut Document, package: &mut Package<'_>) -> Result<(), Error> {
    let mut embedder = Embedder {
        package,
        known: HashMap::new(),
        pictures: Vec::new(),
        failure: None,
    };
    for_each_inlines(document, &mut |inlines, _| embedder.visit(inlines));
    if let Some(error) = embedder.failure {
        return Err(error);
    }
    document.pictures = embedder.pictures;
    Ok(())
}

pub(crate) fn definitions(
    mut package: Option<&mut Package<'_>>,
    pictures: &[Picture],
    used: &[usize],
) -> Result<String, Error> {
    let mut out = String::new();
    for (position, index) in used.iter().enumerate() {
        let Some(picture) = pictures.get(*index) else {
            continue;
        };
        let bytes = match (&picture.source, package.as_deref_mut()) {
            (PictureSource::Part(part), Some(package)) => {
                package.part_bytes(part)?.unwrap_or_default()
            }
            (PictureSource::Part(_), None) => Vec::new(),
            (PictureSource::Bytes(bytes), _) => bytes.clone(),
        };
        out.push_str(&format!(
            "[image-{}]: data:{};base64,",
            position.saturating_add(1),
            picture.mime
        ));
        encode(&bytes, &mut out);
        out.push('\n');
    }
    Ok(out)
}

fn mime_of(package: &mut Package<'_>, part: &str) -> Result<Option<&'static str>, Error> {
    if !package.has_part(part) {
        return Ok(None);
    }
    let declared = package
        .content_type(part)?
        .and_then(|declared| known_content_type(&declared));
    Ok(declared.or_else(|| known_extension(part)))
}

fn known_content_type(declared: &str) -> Option<&'static str> {
    let bare = declared
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    CONTENT_TYPES
        .iter()
        .find(|(name, _)| *name == bare)
        .map(|(_, mime)| *mime)
}

fn known_extension(part: &str) -> Option<&'static str> {
    let (_, extension) = part.rsplit_once('.')?;
    let extension = extension.to_ascii_lowercase();
    EXTENSIONS
        .iter()
        .find(|(name, _)| *name == extension)
        .map(|(_, mime)| *mime)
}

fn encode(bytes: &[u8], out: &mut String) {
    out.reserve(bytes.len().div_ceil(3).saturating_mul(4));
    for chunk in bytes.chunks(3) {
        let first = chunk.first().copied().unwrap_or(0);
        let second = chunk.get(1).copied();
        let third = chunk.get(2).copied();
        let bits = (u32::from(first) << 16)
            | (u32::from(second.unwrap_or(0)) << 8)
            | u32::from(third.unwrap_or(0));
        let symbol = |shift: u32| {
            let index = usize::try_from((bits >> shift) & 0x3F).unwrap_or(0);
            char::from(BASE64.get(index).copied().unwrap_or(b'A'))
        };
        out.push(symbol(18));
        out.push(symbol(12));
        out.push(if second.is_some() { symbol(6) } else { '=' });
        out.push(if third.is_some() { symbol(0) } else { '=' });
    }
}

#[cfg(test)]
#[path = "pictures.test.rs"]
mod tests;
