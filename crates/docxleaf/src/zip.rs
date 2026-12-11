use std::collections::HashMap;

use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::decompress_to_vec_with_limit;

use crate::error::Error;
use crate::error::ErrorKind;
use crate::limits::Limits;

const COMPOUND_FILE_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const END_OF_CENTRAL_DIRECTORY: u32 = 0x0605_4b50;
const ZIP64_LOCATOR: u32 = 0x0706_4b50;
const ZIP64_END_OF_CENTRAL_DIRECTORY: u32 = 0x0606_4b50;
const CENTRAL_HEADER: u32 = 0x0201_4b50;
const LOCAL_HEADER: u32 = 0x0403_4b50;
const END_RECORD_LENGTH: usize = 22;
const LOCATOR_LENGTH: usize = 20;
const MAX_COMMENT_LENGTH: usize = 65535;
const CENTRAL_HEADER_LENGTH: usize = 46;
const LOCAL_HEADER_LENGTH: usize = 30;
const ZIP64_EXTRA_ID: u16 = 1;
const SATURATED_16: u16 = 0xFFFF;
const SATURATED_32: u32 = 0xFFFF_FFFF;
const FLAG_ENCRYPTED: u16 = 1;
const METHOD_STORED: u16 = 0;
const METHOD_DEFLATED: u16 = 8;

#[derive(Debug)]
struct Entry {
    name: String,
    method: u16,
    flags: u16,
    crc: u32,
    compressed_size: u64,
    uncompressed_size: u64,
    local_offset: u64,
}

#[cfg(test)]
thread_local! {
    pub(crate) static ENTRY_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(Debug)]
pub(crate) struct Archive<'a> {
    source: Source<'a>,
    max_part_bytes: u64,
    max_total_bytes: u64,
    produced: u64,
}

#[derive(Debug)]
enum Source<'a> {
    Zip {
        bytes: &'a [u8],
        entries: Vec<Entry>,
        index: HashMap<String, usize>,
    },
    Loose(HashMap<String, Vec<u8>>),
}

struct Directory {
    entries: u64,
    offset: u64,
}

impl<'a> Archive<'a> {
    pub(crate) fn open(bytes: &'a [u8], limits: &Limits) -> Result<Self, Error> {
        if bytes.starts_with(&COMPOUND_FILE_MAGIC) {
            return Err(Error::new(
                ErrorKind::CompoundFile,
                "the file is an OLE compound file but not a Word document, such as a password-protected DOCX file",
            ));
        }
        let end = find_end_record(bytes)?;
        let directory = read_directory_location(bytes, end)?;
        if directory.entries > limits.max_entries as u64 {
            return Err(Error::new(
                ErrorKind::LimitExceeded,
                format!(
                    "the archive lists {} entries, more than the limit of {}",
                    directory.entries, limits.max_entries
                ),
            ));
        }
        let entries = read_entries(bytes, &directory)?;
        let index = index_entries(&entries);
        Ok(Self::with_source(
            Source::Zip {
                bytes,
                entries,
                index,
            },
            limits,
        ))
    }

    pub(crate) fn loose(parts: Vec<(String, Vec<u8>)>, limits: &Limits) -> Self {
        let parts = parts
            .into_iter()
            .map(|(name, data)| (key(&name), data))
            .collect();
        Self::with_source(Source::Loose(parts), limits)
    }

    fn with_source(source: Source<'a>, limits: &Limits) -> Self {
        Self {
            source,
            max_part_bytes: limits.max_part_bytes,
            max_total_bytes: limits.max_total_bytes,
            produced: 0,
        }
    }

    pub(crate) fn contains(&self, name: &str) -> bool {
        let wanted = key(name);
        match &self.source {
            Source::Zip { index, .. } => index.contains_key(&wanted),
            Source::Loose(parts) => parts.contains_key(&wanted),
        }
    }

    pub(crate) fn produced(&self) -> u64 {
        self.produced
    }

    pub(crate) fn add_produced(&mut self, bytes: u64) {
        self.produced = self.produced.saturating_add(bytes);
    }

    pub(crate) fn read(&mut self, name: &str) -> Result<Option<Vec<u8>>, Error> {
        let wanted = key(name);
        let data = match &self.source {
            Source::Zip {
                bytes,
                entries,
                index,
            } => {
                let Some(entry) = index.get(&wanted).and_then(|at| entries.get(*at)) else {
                    return Ok(None);
                };
                #[cfg(test)]
                ENTRY_READS.with(|reads| reads.set(reads.get().saturating_add(1)));
                self.extract(bytes, entry)?
            }
            Source::Loose(parts) => {
                let Some(data) = parts.get(&wanted) else {
                    return Ok(None);
                };
                self.check_size(name, data.len() as u64)?;
                data.clone()
            }
        };
        self.produced = self.produced.saturating_add(data.len() as u64);
        Ok(Some(data))
    }

    fn extract(&self, bytes: &[u8], entry: &Entry) -> Result<Vec<u8>, Error> {
        let name = &entry.name;
        if entry.flags & FLAG_ENCRYPTED != 0 {
            return Err(bad_zip(format!("the entry {name} is encrypted")));
        }
        if entry.method != METHOD_STORED && entry.method != METHOD_DEFLATED {
            return Err(bad_zip(format!(
                "the entry {name} uses compression method {}, which is not supported",
                entry.method
            )));
        }
        let size = entry.uncompressed_size;
        self.check_size(name, size)?;
        let data = compressed_data(bytes, entry)?;
        let output = if entry.method == METHOD_STORED {
            data.to_vec()
        } else {
            let cap = usize::try_from(size).unwrap_or(usize::MAX);
            inflate(data, cap, name)?
        };
        if output.len() as u64 != size {
            return Err(bad_zip(format!(
                "the entry {name} decompresses to {} bytes, not the {size} it declares",
                output.len()
            )));
        }
        if crc32(&output) != entry.crc {
            return Err(bad_zip(format!("the entry {name} fails its CRC-32 check")));
        }
        Ok(output)
    }

    fn check_size(&self, name: &str, size: u64) -> Result<(), Error> {
        if size > self.max_part_bytes {
            return Err(limit(format!(
                "the entry {name} decompresses to {size} bytes, more than the part limit of {}",
                self.max_part_bytes
            )));
        }
        let remaining = self.max_total_bytes.saturating_sub(self.produced);
        if size > remaining {
            return Err(limit(format!(
                "reading the entry {name} would pass the total limit of {} bytes",
                self.max_total_bytes
            )));
        }
        Ok(())
    }
}

fn inflate(data: &[u8], cap: usize, name: &str) -> Result<Vec<u8>, Error> {
    decompress_to_vec_with_limit(data, cap).map_err(|failure| match failure.status {
        TINFLStatus::HasMoreOutput => bad_zip(format!(
            "the entry {name} decompresses to more than the size it declares"
        )),
        _ => bad_zip(format!("the entry {name} is not valid deflate data")),
    })
}

fn find_end_record(bytes: &[u8]) -> Result<usize, Error> {
    let not_zip = || Error::new(ErrorKind::NotZip, "the file is not a ZIP archive");
    let last = bytes
        .len()
        .checked_sub(END_RECORD_LENGTH)
        .ok_or_else(not_zip)?;
    let first = last.saturating_sub(MAX_COMMENT_LENGTH);
    (first..=last)
        .rev()
        .find(|&at| read_u32(bytes, at) == Some(END_OF_CENTRAL_DIRECTORY))
        .ok_or_else(not_zip)
}

fn read_directory_location(bytes: &[u8], end: usize) -> Result<Directory, Error> {
    let truncated = || bad_zip("the end of central directory record is cut short");
    let entries = read_u16(bytes, end.saturating_add(10)).ok_or_else(truncated)?;
    let size = read_u32(bytes, end.saturating_add(12)).ok_or_else(truncated)?;
    let offset = read_u32(bytes, end.saturating_add(16)).ok_or_else(truncated)?;
    let saturated = entries == SATURATED_16 || size == SATURATED_32 || offset == SATURATED_32;
    if saturated && let Some(directory) = read_zip64_location(bytes, end)? {
        return Ok(directory);
    }
    Ok(Directory {
        entries: u64::from(entries),
        offset: u64::from(offset),
    })
}

fn read_zip64_location(bytes: &[u8], end: usize) -> Result<Option<Directory>, Error> {
    let Some(locator) = end.checked_sub(LOCATOR_LENGTH) else {
        return Ok(None);
    };
    if read_u32(bytes, locator) != Some(ZIP64_LOCATOR) {
        return Ok(None);
    }
    let truncated = || bad_zip("the ZIP64 end of central directory record is cut short");
    let record = read_u64(bytes, locator.saturating_add(8)).ok_or_else(truncated)?;
    let record = usize::try_from(record).map_err(|_| truncated())?;
    if read_u32(bytes, record) != Some(ZIP64_END_OF_CENTRAL_DIRECTORY) {
        return Err(bad_zip("the ZIP64 locator points at no ZIP64 end record"));
    }
    let entries = read_u64(bytes, record.saturating_add(32)).ok_or_else(truncated)?;
    let offset = read_u64(bytes, record.saturating_add(48)).ok_or_else(truncated)?;
    Ok(Some(Directory { entries, offset }))
}

fn read_entries(bytes: &[u8], directory: &Directory) -> Result<Vec<Entry>, Error> {
    let truncated = || bad_zip("the central directory is cut short");
    let mut at = usize::try_from(directory.offset).map_err(|_| truncated())?;
    let mut entries = Vec::new();
    for _ in 0..directory.entries {
        if read_u32(bytes, at) != Some(CENTRAL_HEADER) {
            return Err(bad_zip("a central directory header is missing or damaged"));
        }
        let flags = read_u16(bytes, at.saturating_add(8)).ok_or_else(truncated)?;
        let method = read_u16(bytes, at.saturating_add(10)).ok_or_else(truncated)?;
        let crc = read_u32(bytes, at.saturating_add(16)).ok_or_else(truncated)?;
        let compressed = read_u32(bytes, at.saturating_add(20)).ok_or_else(truncated)?;
        let uncompressed = read_u32(bytes, at.saturating_add(24)).ok_or_else(truncated)?;
        let name_length =
            usize::from(read_u16(bytes, at.saturating_add(28)).ok_or_else(truncated)?);
        let extra_length =
            usize::from(read_u16(bytes, at.saturating_add(30)).ok_or_else(truncated)?);
        let comment_length =
            usize::from(read_u16(bytes, at.saturating_add(32)).ok_or_else(truncated)?);
        let local_offset = read_u32(bytes, at.saturating_add(42)).ok_or_else(truncated)?;
        let name_start = at
            .checked_add(CENTRAL_HEADER_LENGTH)
            .ok_or_else(truncated)?;
        let extra_start = name_start.checked_add(name_length).ok_or_else(truncated)?;
        let comment_start = extra_start
            .checked_add(extra_length)
            .ok_or_else(truncated)?;
        let next = comment_start
            .checked_add(comment_length)
            .ok_or_else(truncated)?;
        let name = bytes.get(name_start..extra_start).ok_or_else(truncated)?;
        let extra = bytes
            .get(extra_start..comment_start)
            .ok_or_else(truncated)?;
        if bytes.get(comment_start..next).is_none() {
            return Err(truncated());
        }
        let name = normalize_name(name);
        let mut sizes = Zip64Fields::new(extra);
        let uncompressed_size = sizes.resolve(uncompressed, &name)?;
        let compressed_size = sizes.resolve(compressed, &name)?;
        let local_offset = sizes.resolve(local_offset, &name)?;
        entries.push(Entry {
            name,
            method,
            flags,
            crc,
            compressed_size,
            uncompressed_size,
            local_offset,
        });
        at = next;
    }
    Ok(entries)
}

fn compressed_data<'b>(bytes: &'b [u8], entry: &Entry) -> Result<&'b [u8], Error> {
    let name = &entry.name;
    let truncated = || bad_zip(format!("the entry {name} runs past the end of the archive"));
    let offset = usize::try_from(entry.local_offset).map_err(|_| truncated())?;
    if read_u32(bytes, offset) != Some(LOCAL_HEADER) {
        return Err(bad_zip(format!("the entry {name} has no local header")));
    }
    let name_length = read_u16(bytes, offset.saturating_add(26)).ok_or_else(truncated)?;
    let extra_length = read_u16(bytes, offset.saturating_add(28)).ok_or_else(truncated)?;
    let start = offset
        .checked_add(LOCAL_HEADER_LENGTH)
        .and_then(|at| at.checked_add(usize::from(name_length)))
        .and_then(|at| at.checked_add(usize::from(extra_length)))
        .ok_or_else(truncated)?;
    let length = usize::try_from(entry.compressed_size).map_err(|_| truncated())?;
    let end = start.checked_add(length).ok_or_else(truncated)?;
    bytes.get(start..end).ok_or_else(truncated)
}

fn key(name: &str) -> String {
    name.trim_start_matches('/').to_ascii_lowercase()
}

fn index_entries(entries: &[Entry]) -> HashMap<String, usize> {
    let mut index = HashMap::with_capacity(entries.len());
    for (position, entry) in entries.iter().enumerate() {
        index
            .entry(entry.name.to_ascii_lowercase())
            .or_insert(position);
    }
    index
}

struct Zip64Fields<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Zip64Fields<'a> {
    fn new(extra: &'a [u8]) -> Self {
        let mut at = 0;
        while let (Some(id), Some(size)) =
            (read_u16(extra, at), read_u16(extra, at.saturating_add(2)))
        {
            let start = at.saturating_add(4);
            let end = start.saturating_add(usize::from(size));
            if id == ZIP64_EXTRA_ID {
                let data = extra.get(start..end).unwrap_or_default();
                return Self { data, at: 0 };
            }
            at = end;
        }
        Self { data: &[], at: 0 }
    }

    fn resolve(&mut self, value: u32, name: &str) -> Result<u64, Error> {
        if value != SATURATED_32 {
            return Ok(u64::from(value));
        }
        let wide = read_u64(self.data, self.at).ok_or_else(|| {
            bad_zip(format!(
                "the entry {name} lacks the ZIP64 field its header calls for"
            ))
        })?;
        self.at = self.at.saturating_add(8);
        Ok(wide)
    }
}

fn normalize_name(raw: &[u8]) -> String {
    let name = String::from_utf8_lossy(raw).replace('\\', "/");
    name.trim_start_matches('/').to_string()
}

fn read_u16(bytes: &[u8], at: usize) -> Option<u16> {
    let end = at.checked_add(2)?;
    let field: [u8; 2] = bytes.get(at..end)?.try_into().ok()?;
    Some(u16::from_le_bytes(field))
}

fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let end = at.checked_add(4)?;
    let field: [u8; 4] = bytes.get(at..end)?.try_into().ok()?;
    Some(u32::from_le_bytes(field))
}

fn read_u64(bytes: &[u8], at: usize) -> Option<u64> {
    let end = at.checked_add(8)?;
    let field: [u8; 8] = bytes.get(at..end)?.try_into().ok()?;
    Some(u64::from_le_bytes(field))
}

const CRC_TABLE: [u32; 256] = crc_table();

const fn crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut index = 0;
    while index < 256 {
        let mut value = index as u32;
        let mut bit = 0;
        while bit < 8 {
            value = if value & 1 == 1 {
                0xEDB8_8320 ^ (value >> 1)
            } else {
                value >> 1
            };
            bit += 1;
        }
        table[index] = value;
        index += 1;
    }
    table
}

pub(crate) fn crc32(data: &[u8]) -> u32 {
    let mut crc = SATURATED_32;
    for &byte in data {
        let index = usize::from((crc as u8) ^ byte);
        crc = CRC_TABLE.get(index).copied().unwrap_or_default() ^ (crc >> 8);
    }
    !crc
}

fn bad_zip(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::BadZip, message)
}

fn limit(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::LimitExceeded, message)
}

#[cfg(test)]
#[path = "zip.test.rs"]
mod tests;
