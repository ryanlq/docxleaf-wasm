use std::collections::HashMap;
use std::collections::HashSet;

use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

use crate::anchors::for_each_inlines;
use crate::model;
use crate::model::Document;
use crate::model::ImageTarget;
use crate::model::Inline;
use crate::model::PictureSource;

use super::objects::Objects;
use super::u16_at;
use super::u32_at;

const RECORD: usize = 8;
const CONTAINER: u16 = 0x000F;
const STORE: u16 = 0xF001;
const SHAPE_CONTAINER: u16 = 0xF004;
const GROUP: u16 = 0xF003;
const ENTRY: u16 = 0xF007;
const SHAPE_ID: u16 = 0xF00A;
const PROPERTIES: u16 = 0xF00B;
const MORE_PROPERTIES: u16 = 0xF121;
const LAST_PROPERTIES: u16 = 0xF122;
const PICTURE_PROPERTY: u16 = 0x0104;
const DESCRIPTION_PROPERTY: u16 = 0x0381;
const WORD_ART_PROPERTY: u16 = 0x00C0;
const PROPERTY_ID: u16 = 0x3FFF;
const COMPLEX: u16 = 0x8000;
const PROPERTY: usize = 6;
const ENTRY_HEADER: usize = 36;
const ENTRY_SIZE: usize = 20;
const ENTRY_DELAY: usize = 28;
const ENTRY_NAME: usize = 33;
const PICTURE_HEADER: usize = 0x44;
const SHAPE_FILE: u16 = 0x0066;
const METAFILE_HEADER: usize = 34;
const UID: usize = 16;
const DEFLATE: u8 = 0;
const BITMAP_FILE_HEADER: usize = 14;
const MAX_NESTING: usize = 64;
const DRAWING_LOCATION: usize = 1;
const OBJECT: char = 'o';

#[derive(Clone, Default)]
pub(super) struct Shape {
    pub(super) alt: String,
    pub(super) picture: Option<usize>,
    pub(super) text: String,
}

#[derive(Default)]
pub(super) struct Drawings {
    shapes: HashMap<u32, Shape>,
    tops: HashMap<u32, u32>,
    members: HashMap<u32, Vec<u32>>,
    store: Vec<Option<Blip>>,
}

#[derive(Clone, Copy)]
pub(super) struct Blip {
    stream: Stream,
    at: usize,
    length: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stream {
    Word,
    Table,
    Data,
}

pub(super) struct Picture {
    pub(super) bytes: Vec<u8>,
    pub(super) mime: &'static str,
}

pub(super) struct Shown {
    inline: HashMap<u32, Option<(String, Option<Blip>)>>,
    groups: HashSet<u32>,
    budget: usize,
}

impl Shown {
    pub(super) fn new(budget: usize) -> Self {
        Self {
            inline: HashMap::new(),
            groups: HashSet::new(),
            budget,
        }
    }

    pub(super) fn inline(&mut self, data: &[u8], offset: u32) -> Option<(String, Option<Blip>)> {
        let found = self
            .inline
            .entry(offset)
            .or_insert_with(|| inline(data, offset).map(|(shape, blip)| (shape.alt, blip)))
            .clone()?;
        Some((self.alt(&found.0), found.1))
    }

    pub(super) fn first_group(&mut self, top: u32) -> bool {
        self.groups.insert(top)
    }

    pub(super) fn alt(&mut self, alt: &str) -> String {
        if alt.len() > self.budget {
            return String::new();
        }
        self.budget -= alt.len();
        alt.to_string()
    }
}

pub(super) fn object_key(id: u32) -> String {
    format!("{OBJECT}{id}")
}

impl Blip {
    pub(super) fn key(self) -> String {
        let stream = match self.stream {
            Stream::Word => 'w',
            Stream::Table => 't',
            Stream::Data => 'd',
        };
        format!("{stream}{}:{}", self.at, self.length)
    }

    pub(super) fn from_key(key: &str) -> Option<Self> {
        let mut characters = key.chars();
        let stream = match characters.next()? {
            'w' => Stream::Word,
            't' => Stream::Table,
            'd' => Stream::Data,
            _ => return None,
        };
        let (at, length) = characters.as_str().split_once(':')?;
        Some(Self {
            stream,
            at: at.parse().ok()?,
            length: length.parse().ok()?,
        })
    }
}

impl Drawings {
    pub(super) fn read(table: &[u8], (start, length): (u32, u32)) -> Self {
        let mut drawings = Self::default();
        let Some(content) = super::slice(table, (start, length)) else {
            return drawings;
        };
        let base = usize::try_from(start).unwrap_or(0);
        let Some((_, _, first_at, first)) = records(content).next() else {
            return drawings;
        };
        for (header, kind, at, body) in records(first) {
            if header & CONTAINER == CONTAINER && kind == STORE {
                let store_at = base + first_at + at;
                drawings.store = records(body)
                    .map(|(_, kind, at, entry)| {
                        (kind == ENTRY)
                            .then(|| stored_blip(entry, store_at + at))
                            .flatten()
                    })
                    .collect();
            }
        }
        let mut at = first_at + first.len();
        while let Some(rest) = content.get(at + DRAWING_LOCATION..) {
            let Some((_, _, _, body)) = records(rest).next() else {
                break;
            };
            collect_shapes(body, 0, &mut drawings.shapes);
            outside(body, 0, &mut drawings);
            at += DRAWING_LOCATION + RECORD + body.len();
        }
        drawings
    }

    pub(super) fn top(&self, shape: u32) -> u32 {
        self.tops.get(&shape).copied().unwrap_or(shape)
    }

    pub(super) fn members(&self, top: u32) -> &[u32] {
        self.members.get(&top).map_or(&[], Vec::as_slice)
    }

    pub(super) fn shape(&self, id: u32) -> Option<&Shape> {
        self.shapes.get(&id)
    }

    pub(super) fn stored(&self, index: usize) -> Option<Blip> {
        self.store.get(index.checked_sub(1)?).copied().flatten()
    }
}

fn inline(data: &[u8], offset: u32) -> Option<(Shape, Option<Blip>)> {
    let at = usize::try_from(offset).ok()?;
    let length = usize::try_from(u32_at(data, at)?).ok()?;
    let picture = data.get(at..at.checked_add(length)?)?;
    if usize::from(u16_at(picture, 4)?) != PICTURE_HEADER {
        return None;
    }
    let mut start = PICTURE_HEADER;
    if u16_at(picture, 6)? == SHAPE_FILE {
        start += 1 + usize::from(*picture.get(start)?);
    }
    let mut shape = None;
    let mut blip = None;
    for (header, kind, body_at, body) in records(picture.get(start..)?) {
        if header & CONTAINER == CONTAINER && kind == SHAPE_CONTAINER && shape.is_none() {
            shape = Some(shape_of(body, 0).1);
        } else if kind == ENTRY && blip.is_none() {
            blip = embedded(body).map(|(from, length)| Blip {
                stream: Stream::Data,
                at: at + start + body_at + from,
                length,
            });
        }
    }
    Some((shape.unwrap_or_default(), blip))
}

pub(super) fn picture(blip: Blip, streams: [&[u8]; 3], budget: &mut usize) -> Option<Picture> {
    let [word, table, data] = streams;
    let stream = match blip.stream {
        Stream::Word => word,
        Stream::Table => table,
        Stream::Data => data,
    };
    let record = stream.get(blip.at..blip.at.checked_add(blip.length)?)?;
    let instance = u16_at(record, 0)? >> 4;
    let kind = u16_at(record, 2)?;
    let body = record.get(RECORD..)?;
    let uids = if instance & 1 == 1 { 2 * UID } else { UID };
    let (mime, metafile) = match kind {
        0xF01A => ("image/emf", true),
        0xF01B => ("image/wmf", true),
        0xF01D | 0xF02A => ("image/jpeg", false),
        0xF01E => ("image/png", false),
        0xF01F => ("image/bmp", false),
        0xF029 => ("image/tiff", false),
        _ => return None,
    };
    if record.len() > *budget {
        return None;
    }
    let (bytes, charged) = if metafile {
        let header = body.get(uids..uids + METAFILE_HEADER)?;
        let raw = body.get(uids + METAFILE_HEADER..)?;
        if header.get(32) == Some(&DEFLATE) {
            let claimed = usize::try_from(u32_at(header, 0)?).ok()?;
            if claimed > *budget {
                return None;
            }
            *budget -= claimed;
            #[cfg(test)]
            super::worked(claimed);
            let mut bytes = decompress_to_vec_zlib_with_limit(raw, claimed).ok()?;
            *budget += claimed - bytes.len();
            bytes.shrink_to_fit();
            (bytes, true)
        } else {
            (raw.to_vec(), false)
        }
    } else {
        let raw = body.get(uids + 1..)?;
        if kind == 0xF01F {
            (bitmap_file(raw)?, false)
        } else {
            (raw.to_vec(), false)
        }
    };
    if !charged {
        *budget = budget.saturating_sub(bytes.len());
    }
    Some(Picture { bytes, mime })
}

fn bitmap_file(dib: &[u8]) -> Option<Vec<u8>> {
    let header = usize::try_from(u32_at(dib, 0)?).ok()?;
    let bits = u16_at(dib, 14)?;
    let used = u32_at(dib, 32).unwrap_or(0);
    let colors = if used > 0 {
        usize::try_from(used).ok()?
    } else if bits <= 8 {
        1 << bits
    } else {
        0
    };
    let offset = BITMAP_FILE_HEADER + header + colors * 4;
    let mut file = b"BM".to_vec();
    file.extend_from_slice(
        &u32::try_from(BITMAP_FILE_HEADER + dib.len())
            .ok()?
            .to_le_bytes(),
    );
    file.extend_from_slice(&[0; 4]);
    file.extend_from_slice(&u32::try_from(offset).ok()?.to_le_bytes());
    file.extend_from_slice(dib);
    Some(file)
}

fn stored_blip(entry: &[u8], entry_at: usize) -> Option<Blip> {
    if let Some((from, length)) = embedded(entry) {
        return Some(Blip {
            stream: Stream::Table,
            at: entry_at + from,
            length,
        });
    }
    let length = usize::try_from(u32_at(entry, ENTRY_SIZE)?).ok()?;
    let at = usize::try_from(u32_at(entry, ENTRY_DELAY)?).ok()?;
    (length > 0).then_some(Blip {
        stream: Stream::Word,
        at,
        length,
    })
}

fn embedded(entry: &[u8]) -> Option<(usize, usize)> {
    let from = ENTRY_HEADER + usize::from(*entry.get(ENTRY_NAME)?);
    let length = usize::try_from(u32_at(entry, from + 4)?).ok()?;
    let total = RECORD.checked_add(length)?;
    entry.get(from..from.checked_add(total)?)?;
    Some((from, total))
}

fn records(bytes: &[u8]) -> impl Iterator<Item = (u16, u16, usize, &[u8])> {
    let mut at = 0;
    std::iter::from_fn(move || {
        #[cfg(test)]
        super::worked(1);
        let header = u16_at(bytes, at)?;
        let kind = u16_at(bytes, at + 2)?;
        let length = usize::try_from(u32_at(bytes, at + 4)?).ok()?;
        let body_at = at + RECORD;
        let body = bytes.get(body_at..body_at.checked_add(length)?)?;
        at = body_at + length;
        Some((header, kind, body_at, body))
    })
}

fn collect_shapes(bytes: &[u8], depth: usize, shapes: &mut HashMap<u32, Shape>) {
    if depth > MAX_NESTING {
        return;
    }
    for (header, kind, _, body) in records(bytes) {
        if header & CONTAINER != CONTAINER {
            continue;
        }
        if kind == SHAPE_CONTAINER {
            let (id, shape) = shape_of(body, depth + 1);
            if let Some(id) = id {
                shapes.entry(id).or_insert(shape);
            }
        } else {
            collect_shapes(body, depth + 1, shapes);
        }
    }
}

fn outside(bytes: &[u8], depth: usize, drawings: &mut Drawings) {
    if depth > MAX_NESTING {
        return;
    }
    for (header, kind, _, body) in records(bytes) {
        if header & CONTAINER != CONTAINER {
            continue;
        }
        if kind == GROUP {
            for (_, child, _, inner) in records(body) {
                if child != GROUP && child != SHAPE_CONTAINER {
                    continue;
                }
                let mut found = Vec::new();
                inside(inner, depth + 1, &mut found);
                let Some((top, rest)) = found.split_first() else {
                    continue;
                };
                if drawings.tops.contains_key(top) {
                    continue;
                }
                for shape in &found {
                    drawings.tops.entry(*shape).or_insert(*top);
                }
                if !rest.is_empty() {
                    drawings.members.insert(*top, rest.to_vec());
                }
            }
        } else {
            outside(body, depth + 1, drawings);
        }
    }
}

fn inside(bytes: &[u8], depth: usize, found: &mut Vec<u32>) {
    if depth > MAX_NESTING {
        return;
    }
    for (header, kind, _, body) in records(bytes) {
        if kind == SHAPE_ID {
            found.extend(u32_at(body, 0));
        } else if header & CONTAINER == CONTAINER {
            inside(body, depth + 1, found);
        }
    }
}

fn shape_of(bytes: &[u8], depth: usize) -> (Option<u32>, Shape) {
    let mut id = None;
    let mut shape = Shape::default();
    if depth > MAX_NESTING {
        return (id, shape);
    }
    for (header, kind, _, body) in records(bytes) {
        match kind {
            SHAPE_ID => id = id.or(u32_at(body, 0)),
            PROPERTIES | MORE_PROPERTIES | LAST_PROPERTIES => {
                properties(body, usize::from(header >> 4), &mut shape);
            }
            _ => {}
        }
    }
    (id, shape)
}

fn properties(table: &[u8], count: usize, shape: &mut Shape) {
    let count = count.min(table.len() / PROPERTY);
    let mut complex = count * PROPERTY;
    for index in 0..count {
        #[cfg(test)]
        super::worked(1);
        let (Some(tag), Some(value)) = (
            u16_at(table, index * PROPERTY),
            u32_at(table, index * PROPERTY + 2),
        ) else {
            break;
        };
        let size = usize::try_from(value).unwrap_or(usize::MAX);
        let extra = if tag & COMPLEX != 0 { size } else { 0 };
        match tag & PROPERTY_ID {
            PICTURE_PROPERTY if tag & COMPLEX == 0 => {
                shape.picture = usize::try_from(value).ok();
            }
            DESCRIPTION_PROPERTY if tag & COMPLEX != 0 => {
                if let Some(text) = table.get(complex..complex.saturating_add(size)) {
                    shape.alt = described(text);
                }
            }
            WORD_ART_PROPERTY if tag & COMPLEX != 0 => {
                if let Some(text) = table.get(complex..complex.saturating_add(size)) {
                    shape.text = described(text).trim().to_string();
                }
            }
            _ => {}
        }
        complex = complex.saturating_add(extra);
    }
}

fn described(text: &[u8]) -> String {
    let units: Vec<u16> = text
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0)
        .collect();
    String::from_utf16_lossy(&units)
        .chars()
        .filter(|character| !character.is_control())
        .collect()
}

pub(super) struct Embedding<'s> {
    pub(super) streams: [&'s [u8]; 3],
    pub(super) objects: &'s Objects<'s>,
    pub(super) embed: bool,
    pub(super) budget: usize,
}

pub(super) fn resolve(document: &mut Document, mut embedding: Embedding<'_>) {
    let mut known: HashMap<String, Option<usize>> = HashMap::new();
    let mut pictures = Vec::new();
    for_each_inlines(document, &mut |inlines, _| {
        visit(inlines, &mut embedding, &mut known, &mut pictures);
    });
    document.pictures = pictures;
}

fn visit(
    inlines: &mut [Inline],
    embedding: &mut Embedding<'_>,
    known: &mut HashMap<String, Option<usize>>,
    pictures: &mut Vec<model::Picture>,
) {
    for inline in inlines {
        match inline {
            Inline::Image { target, .. } => {
                let Some(ImageTarget::Part(key)) = target.take() else {
                    continue;
                };
                if !embedding.embed {
                    continue;
                }
                let index = *known.entry(key).or_insert_with_key(|key| {
                    let found = match key.strip_prefix(OBJECT) {
                        Some(id) => {
                            let bytes = embedding
                                .objects
                                .preview(id.parse().ok()?, embedding.budget)?;
                            embedding.budget = embedding.budget.saturating_sub(bytes.len());
                            Picture {
                                bytes,
                                mime: "image/wmf",
                            }
                        }
                        None => picture(
                            Blip::from_key(key)?,
                            embedding.streams,
                            &mut embedding.budget,
                        )?,
                    };
                    pictures.push(model::Picture {
                        source: PictureSource::Bytes(found.bytes),
                        mime: found.mime,
                    });
                    Some(pictures.len() - 1)
                });
                *target = index.map(ImageTarget::Embedded);
            }
            Inline::Link { inlines, .. } => visit(inlines, embedding, known, pictures),
            _ => {}
        }
    }
}
