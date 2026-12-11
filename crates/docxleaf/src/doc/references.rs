use crate::model::NoteKind;
use crate::xml::is_document_char;

use super::u16_at;
use super::u32_at;

const NOTE_ENTRY: usize = 2;
const COMMENT_ENTRY: usize = 30;
const AUTHOR_INDEX: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reference {
    Note(NoteKind, usize),
    Comment(usize),
}

#[derive(Default)]
pub(super) struct References {
    at: Vec<(u32, Reference)>,
    footnotes: Vec<u32>,
    endnotes: Vec<u32>,
    comments: Vec<u32>,
    authors: Vec<String>,
    comment_authors: Vec<u16>,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Plcs {
    pub(super) references: (u32, u32),
    pub(super) texts: (u32, u32),
    pub(super) story: (u32, u32),
}

impl References {
    pub(super) fn read(
        table: &[u8],
        footnotes: Plcs,
        endnotes: Plcs,
        comments: Plcs,
        owners: (u32, u32),
    ) -> Self {
        let mut found = Self::default();
        let notes = [
            (NoteKind::Footnote, footnotes),
            (NoteKind::Endnote, endnotes),
        ];
        for (kind, plcs) in notes {
            for (cp, index, _) in entries(table, plcs.references, NOTE_ENTRY) {
                found.at.push((cp, Reference::Note(kind, index)));
            }
            let starts = starts(table, plcs);
            match kind {
                NoteKind::Footnote => found.footnotes = starts,
                NoteKind::Endnote => found.endnotes = starts,
            }
        }
        for (cp, index, entry) in entries(table, comments.references, COMMENT_ENTRY) {
            found.at.push((cp, Reference::Comment(index)));
            found
                .comment_authors
                .push(u16_at(entry, AUTHOR_INDEX).unwrap_or(u16::MAX));
        }
        found.comments = starts(table, comments);
        found.authors = authors(super::slice(table, owners).unwrap_or_default());
        found.at.sort_by_key(|(cp, _)| *cp);
        found
    }

    pub(super) fn at(&self) -> &[(u32, Reference)] {
        &self.at
    }

    pub(super) fn text(&self, reference: Reference) -> Option<(u32, u32)> {
        let (starts, index) = match reference {
            Reference::Note(NoteKind::Footnote, index) => (&self.footnotes, index),
            Reference::Note(NoteKind::Endnote, index) => (&self.endnotes, index),
            Reference::Comment(index) => (&self.comments, index),
        };
        let start = *starts.get(index)?;
        let end = *starts.get(index + 1)?;
        (start < end).then_some((start, end))
    }

    pub(super) fn author(&self, comment: usize) -> &str {
        self.comment_authors
            .get(comment)
            .and_then(|author| self.authors.get(usize::from(*author)))
            .map_or("", String::as_str)
    }
}

fn entries(
    table: &[u8],
    plc: (u32, u32),
    size: usize,
) -> impl Iterator<Item = (u32, usize, &[u8])> {
    let plc = super::slice(table, plc).unwrap_or_default();
    let count = plc.len().saturating_sub(4) / (4 + size);
    let data = (count + 1) * 4;
    (0..count).filter_map(move |index| {
        #[cfg(test)]
        super::worked(1);
        let cp = u32_at(plc, index * 4)?;
        let entry = plc.get(data + index * size..data + (index + 1) * size)?;
        Some((cp, index, entry))
    })
}

fn starts(table: &[u8], plcs: Plcs) -> Vec<u32> {
    super::bounds(
        super::slice(table, plcs.texts).unwrap_or_default(),
        plcs.story,
    )
}

fn authors(mut owners: &[u8]) -> Vec<String> {
    let mut authors = Vec::new();
    while let Some(length) = u16_at(owners, 0) {
        #[cfg(test)]
        super::worked(1);
        let end = 2 + usize::from(length) * 2;
        let Some(units) = owners.get(2..end) else {
            break;
        };
        let units: Vec<u16> = units
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        authors.push(
            String::from_utf16_lossy(&units)
                .chars()
                .filter(|character| is_document_char(*character))
                .collect(),
        );
        owners = &owners[end..];
    }
    authors
}
