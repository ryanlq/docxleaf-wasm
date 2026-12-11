use std::cell::RefCell;

use crate::anchors;
use crate::cfb;
use crate::cfb::Compound;
use crate::error::Error;
use crate::error::ErrorKind;
use crate::limits::Limits;
use crate::model::Comment;
use crate::model::Document;
use crate::model::Note;

use references::Reference;

mod bookmarks;
mod boxes;
mod build;
mod characters;
mod fields;
mod lists;
mod modifiers;
mod objects;
mod pictures;
mod properties;
mod references;
mod running;
mod sections;
mod text;
mod word6;

const WORD_DOCUMENT: &str = "WordDocument";
const DATA: &str = "Data";
const IDENT: u16 = 0xA5EC;
const FIRST_TABLE_FORMAT: u16 = 0x00C1;
const ENCRYPTED: u16 = 0x0100;
const TABLE_ONE: u16 = 0x0200;
const FIB_BASE: usize = 32;
const MAIN_LENGTH: usize = 3;
const STORIES: usize = 8;
const FOOTNOTE_STORY: usize = 1;
const HEADER_STORY: usize = 2;
const COMMENT_STORY: usize = 4;
const HEADER_STORIES: usize = 22;
const BOOKMARK_NAMES: usize = 42;
const MAIN_SHAPES: usize = 80;
const DRAWINGS: usize = 100;
const TEXT_BOX_TEXTS: usize = 112;
const TEXT_BOX_STORY: usize = 6;
const MAIN_FIELDS: usize = 32;
const FONTS: usize = 30;
const FONT_NAME: usize = 39;
const HEADER_FIELDS: usize = 34;
const FOOTNOTE_FIELDS: usize = 36;
const COMMENT_FIELDS: usize = 38;
const ENDNOTE_FIELDS: usize = 96;
const TEXT_BOX_FIELDS: usize = 114;
const HEADER_TEXT_BOX_FIELDS: usize = 118;
const HEADER_TEXT_BOX_TEXTS: usize = 116;
const HEADER_TEXT_BOX_STORY: usize = 7;
const HEADER_SHAPES: usize = 82;
const BOOKMARK_STARTS: usize = 44;
const DOCUMENT_PROPERTIES: usize = 62;
const FACING_PAGES: u8 = 0x01;
const ENDNOTE_STORY: usize = 5;
const COMMENT_REFERENCES: usize = 8;
const COMMENT_TEXTS: usize = 10;
const COMMENT_AUTHORS: usize = 72;
const FOOTNOTE_REFERENCES: usize = 4;
const FOOTNOTE_TEXTS: usize = 6;
const ENDNOTE_REFERENCES: usize = 92;
const ENDNOTE_TEXTS: usize = 94;
const STYLE_SHEET: usize = 2;
const SECTIONS: usize = 12;
const CHARACTER_BINS: usize = 24;
const PARAGRAPH_BINS: usize = 26;
const CLX: usize = 66;
const LISTS: usize = 146;
const LIST_INSTANCES: usize = 148;
const LEVELS_PER_TABLE: usize = 3;

#[cfg(test)]
thread_local! {
    static WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
fn worked(steps: usize) {
    WORK.with(|work| work.set(work.get().saturating_add(steps)));
}

#[cfg(test)]
fn work() -> usize {
    WORK.with(std::cell::Cell::get) + crate::grid::work()
}

#[cfg(test)]
#[path = "doc.test.rs"]
mod tests;

pub(crate) fn is_word_document(bytes: &[u8]) -> bool {
    cfb::is_compound(bytes) && cfb::stream_size(bytes, WORD_DOCUMENT).is_some()
}

pub(crate) fn read(bytes: &[u8], limits: &Limits, embed: bool) -> Result<Document, Error> {
    let compound = Compound::open(bytes).ok_or_else(damaged)?;
    let mut total = 0u64;
    let word = stream(&compound, WORD_DOCUMENT, limits, &mut total)?;
    let (word, table, data, fib) = if word6::is_word6(&word) {
        if u16_at(&word, 0x0A).ok_or_else(damaged)? & ENCRYPTED != 0 {
            return Err(encrypted());
        }
        let upgraded = word6::upgrade(&word).ok_or_else(damaged)?;
        let added = upgraded.word.len().saturating_sub(word.len())
            + upgraded.table.len()
            + upgraded.data.len();
        charge(&mut total, u64::try_from(added).unwrap_or(u64::MAX), limits)?;
        (upgraded.word, upgraded.table, upgraded.data, upgraded.fib)
    } else {
        let fib = Fib::read(&word)?;
        let table = stream(&compound, fib.table, limits, &mut total)?;
        let data = match compound.find(&[DATA]) {
            Some(_) => stream(&compound, DATA, limits, &mut total)?,
            None => Vec::new(),
        };
        (word, table, data, fib)
    };
    let objects = objects::Objects::new(&compound, bytes.len(), limits.max_depth);
    let text = text::read(&word, &table, &fib).ok_or_else(damaged)?;
    let drawings = pictures::Drawings::read(&table, fib.pair(DRAWINGS));
    let shown = RefCell::new(pictures::Shown::new(table.len().saturating_add(data.len())));
    let paragraphs = properties::Paragraphs::read(&word, &table, &data, fib.pair(PARAGRAPH_BINS));
    let characters = characters::Characters::read(&word, &table, fib.pair(CHARACTER_BINS));
    let modifiers = modifiers::Modifiers::read(slice(&table, fib.pair(CLX)).unwrap_or_default());
    let styles = properties::Styles::read(&table, fib.pair(STYLE_SHEET));
    let sections = sections::Sections::read(&word, &table, fib.pair(SECTIONS));
    let numbering = lists::numbering(&table, fib.pair(LISTS), fib.pair(LIST_INSTANCES));
    let references = references::References::read(
        &table,
        fib.stories(FOOTNOTE_REFERENCES, FOOTNOTE_TEXTS, FOOTNOTE_STORY),
        fib.stories(ENDNOTE_REFERENCES, ENDNOTE_TEXTS, ENDNOTE_STORY),
        fib.stories(COMMENT_REFERENCES, COMMENT_TEXTS, COMMENT_STORY),
        fib.pair(COMMENT_AUTHORS),
    );
    let bookmarks = bookmarks::read(&table, fib.pair(BOOKMARK_NAMES), fib.pair(BOOKMARK_STARTS));
    let field_kinds = fields::FieldKinds::read(
        &table,
        &[
            (fib.pair(MAIN_FIELDS), 0),
            (fib.pair(FOOTNOTE_FIELDS), fib.story_start(FOOTNOTE_STORY)),
            (fib.pair(HEADER_FIELDS), fib.story_start(HEADER_STORY)),
            (fib.pair(COMMENT_FIELDS), fib.story_start(COMMENT_STORY)),
            (fib.pair(ENDNOTE_FIELDS), fib.story_start(ENDNOTE_STORY)),
            (fib.pair(TEXT_BOX_FIELDS), fib.story_start(TEXT_BOX_STORY)),
            (
                fib.pair(HEADER_TEXT_BOX_FIELDS),
                fib.story_start(HEADER_TEXT_BOX_STORY),
            ),
        ],
    );
    let context = build::Context {
        text: &text,
        data: &data,
        drawings: &drawings,
        shown: &shown,
        objects: &objects,
        fields: &field_kinds,
        fonts: &fonts(&table, fib.pair(FONTS)),
        bookmarks: &bookmarks,
        paragraphs: &paragraphs,
        characters: &characters,
        modifiers: &modifiers,
        styles: &styles,
        numbering: &numbering,
        sections: &sections,
        deepest: (limits.max_depth / LEVELS_PER_TABLE).max(1),
    };
    let boxes = boxes::TextBoxes::read(
        &table,
        &boxes::Places {
            texts: fib.pair(TEXT_BOX_TEXTS),
            story: (fib.story_start(TEXT_BOX_STORY), fib.lengths[TEXT_BOX_STORY]),
            shapes: fib.pair(MAIN_SHAPES),
            anchored: 0,
        },
        &drawings,
    );
    let header_boxes = boxes::TextBoxes::read(
        &table,
        &boxes::Places {
            texts: fib.pair(HEADER_TEXT_BOX_TEXTS),
            story: (
                fib.story_start(HEADER_TEXT_BOX_STORY),
                fib.lengths[HEADER_TEXT_BOX_STORY],
            ),
            shapes: fib.pair(HEADER_SHAPES),
            anchored: fib.story_start(HEADER_STORY),
        },
        &drawings,
    );
    let mut main = build::story(
        &context,
        (0, fib.lengths[0]),
        Some(&references),
        Some(&boxes),
    );
    let mut notes = Vec::new();
    let mut comments = Vec::new();
    let mut author_budget = table.len();
    for reference in main.references {
        let blocks = references
            .text(reference)
            .map(|range| build::story(&context, range, None, None).blocks)
            .unwrap_or_default();
        match reference {
            Reference::Note(kind, _) => notes.push(Note { kind, blocks }),
            Reference::Comment(index) => {
                let author = references.author(index);
                let shown = author.len() <= author_budget;
                author_budget = author_budget.saturating_sub(author.len());
                comments.push(Comment {
                    author: if shown { author } else { "" }.to_string(),
                    blocks,
                    ..Comment::default()
                });
            }
        }
    }
    let (running, slots) = running::read(
        &table,
        fib.pair(HEADER_STORIES),
        (fib.story_start(HEADER_STORY), fib.lengths[HEADER_STORY]),
        sections.count(),
        |range| build::story(&context, range, None, Some(&header_boxes)).blocks,
    );
    for range in boxes.untaken().into_iter().chain(header_boxes.untaken()) {
        let mut blocks = build::story(&context, range, None, None).blocks;
        main.blocks.append(&mut blocks);
    }
    let even_and_odd_headers = slice(&table, fib.pair(DOCUMENT_PROPERTIES))
        .and_then(<[u8]>::first)
        .is_some_and(|flags| flags & FACING_PAGES != 0);
    let mut document = Document {
        blocks: main.blocks,
        notes,
        comments,
        running,
        sections: sections.model(&slots),
        even_and_odd_headers,
        pictures: Vec::new(),
    };
    anchors::resolve(&mut document);
    let budget =
        usize::try_from(limits.max_total_bytes.saturating_sub(total)).unwrap_or(usize::MAX);
    pictures::resolve(
        &mut document,
        pictures::Embedding {
            streams: [&word, &table, &data],
            objects: &objects,
            embed,
            budget,
        },
    );
    Ok(document)
}

struct Fib {
    table: &'static str,
    lengths: [u32; STORIES],
    blob: Vec<(u32, u32)>,
}

impl Fib {
    fn read(word: &[u8]) -> Result<Self, Error> {
        let ident = u16_at(word, 0).ok_or_else(damaged)?;
        let version = u16_at(word, 2).ok_or_else(damaged)?;
        if version < FIRST_TABLE_FORMAT {
            return Err(Error::new(
                ErrorKind::CompoundFile,
                "the file is a Word document older than Word 6, which docxleaf does not read",
            ));
        }
        if ident != IDENT {
            return Err(damaged());
        }
        let flags = u16_at(word, 0x0A).ok_or_else(damaged)?;
        if flags & ENCRYPTED != 0 {
            return Err(encrypted());
        }
        let shorts = usize::from(u16_at(word, FIB_BASE).ok_or_else(damaged)?);
        let longs_at = FIB_BASE + 2 + shorts * 2;
        let longs = usize::from(u16_at(word, longs_at).ok_or_else(damaged)?);
        let mut lengths = [0; STORIES];
        for (index, length) in lengths.iter_mut().enumerate() {
            *length = u32_at(word, longs_at + 2 + (MAIN_LENGTH + index) * 4).unwrap_or(0);
        }
        u32_at(word, longs_at + 2 + MAIN_LENGTH * 4).ok_or_else(damaged)?;
        let blob_at = longs_at + 2 + longs * 4;
        let pairs = usize::from(u16_at(word, blob_at).ok_or_else(damaged)?);
        let blob = (0..pairs * 2)
            .map_while(|index| u32_at(word, blob_at + 2 + index * 4))
            .collect::<Vec<u32>>()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[start, length]| (*start, *length))
            .collect();
        let fib = Self {
            table: if flags & TABLE_ONE != 0 {
                "1Table"
            } else {
                "0Table"
            },
            lengths,
            blob,
        };
        for index in [CLX, STYLE_SHEET, SECTIONS, PARAGRAPH_BINS, CHARACTER_BINS] {
            if index / 2 >= fib.blob.len() {
                return Err(damaged());
            }
        }
        Ok(fib)
    }

    fn pair(&self, index: usize) -> (u32, u32) {
        self.blob.get(index / 2).copied().unwrap_or_default()
    }

    fn story_start(&self, story: usize) -> u32 {
        self.lengths[..story]
            .iter()
            .fold(0u32, |sum, length| sum.saturating_add(*length))
    }

    fn total_length(&self) -> u32 {
        let others = self.lengths[1..].iter().any(|length| *length > 0);
        self.story_start(STORIES).saturating_add(u32::from(others))
    }

    fn stories(&self, references: usize, texts: usize, story: usize) -> references::Plcs {
        references::Plcs {
            references: self.pair(references),
            texts: self.pair(texts),
            story: (self.story_start(story), self.lengths[story]),
        }
    }
}

fn stream(
    compound: &Compound<'_>,
    name: &str,
    limits: &Limits,
    total: &mut u64,
) -> Result<Vec<u8>, Error> {
    let index = compound.find(&[name]).ok_or_else(damaged)?;
    let size = compound.size(index).ok_or_else(damaged)?;
    if size > limits.max_part_bytes {
        return Err(Error::new(
            ErrorKind::LimitExceeded,
            format!(
                "the {name} stream holds {size} bytes, more than the limit of {}",
                limits.max_part_bytes
            ),
        ));
    }
    charge(total, size, limits)?;
    let max = usize::try_from(size).unwrap_or(usize::MAX);
    compound.read(index, max).ok_or_else(damaged)
}

fn charge(total: &mut u64, size: u64, limits: &Limits) -> Result<(), Error> {
    *total = total.saturating_add(size);
    if *total > limits.max_total_bytes {
        return Err(Error::new(
            ErrorKind::LimitExceeded,
            format!(
                "the .doc file holds more than the limit of {} bytes",
                limits.max_total_bytes
            ),
        ));
    }
    Ok(())
}

fn encrypted() -> Error {
    Error::new(
        ErrorKind::CompoundFile,
        "the .doc file is password-protected",
    )
}

fn damaged() -> Error {
    Error::new(ErrorKind::CompoundFile, "the .doc file is damaged")
}

fn bounds(plc: &[u8], (start, length): (u32, u32)) -> Vec<u32> {
    let mut reached = 0;
    plc.as_chunks::<4>()
        .0
        .iter()
        .map(|cp| {
            reached = u32::from_le_bytes(*cp).min(length).max(reached);
            start.saturating_add(reached)
        })
        .collect()
}

fn fonts(table: &[u8], pair: (u32, u32)) -> Vec<String> {
    let mut entries = slice(table, pair)
        .and_then(|sttb| sttb.get(4..))
        .unwrap_or_default();
    let mut names = Vec::new();
    while let Some((size, rest)) = entries.split_first() {
        #[cfg(test)]
        worked(1);
        let Some(entry) = rest.get(..usize::from(*size)) else {
            break;
        };
        let units: Vec<u16> = entry
            .get(FONT_NAME..)
            .unwrap_or_default()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .take_while(|unit| *unit != 0)
            .collect();
        names.push(String::from_utf16_lossy(&units));
        entries = &rest[usize::from(*size)..];
    }
    names
}

fn slice(bytes: &[u8], (start, length): (u32, u32)) -> Option<&[u8]> {
    let start = usize::try_from(start).ok()?;
    bytes.get(start..start.checked_add(usize::try_from(length).ok()?)?)
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let pair = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([pair[0], pair[1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let quad = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([quad[0], quad[1], quad[2], quad[3]]))
}
