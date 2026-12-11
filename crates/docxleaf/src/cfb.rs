use std::collections::HashMap;
use std::collections::HashSet;

const SIGNATURE: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const HEADER_DIFAT: usize = 109;
const END_OF_CHAIN: u32 = 0xFFFF_FFFE;
const MINI_SECTOR: usize = 64;
const ENTRY: usize = 128;
const STORAGE: u8 = 1;
const STREAM: u8 = 2;
const ROOT: u8 = 5;

#[cfg(test)]
thread_local! {
    static WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(crate) fn is_compound(bytes: &[u8]) -> bool {
    bytes.starts_with(&SIGNATURE)
}

pub(crate) fn stream_size(bytes: &[u8], name: &str) -> Option<u64> {
    let compound = Compound::open(bytes)?;
    compound.size(compound.find(&[name])?)
}

pub(crate) fn stream(bytes: &[u8], name: &str, max_bytes: usize) -> Option<Vec<u8>> {
    let compound = Compound::open(bytes)?;
    compound.read(compound.find(&[name])?, max_bytes)
}

pub(crate) struct Compound<'b> {
    file: File<'b>,
    directory: Vec<u8>,
    children: HashMap<(usize, String), usize>,
    mini_stream: Vec<u8>,
    mini_fat: Vec<u32>,
}

impl<'b> Compound<'b> {
    pub(crate) fn open(bytes: &'b [u8]) -> Option<Self> {
        let file = File::open(bytes)?;
        let directory = file.chain_bytes(file.first_directory, usize::MAX)?;
        let entries = directory.as_chunks::<ENTRY>().0;
        let root = entries
            .first()
            .filter(|entry| entry.get(0x42) == Some(&ROOT))?;
        let mut children = HashMap::new();
        let mut seen = vec![false; entries.len()];
        let mut storages = vec![0usize];
        seen[0] = true;
        while let Some(parent) = storages.pop() {
            let mut pending: Vec<u32> = u32_at(&entries[parent], 0x4C).into_iter().collect();
            while let Some(index) = pending.pop() {
                let Some(index) = usize::try_from(index)
                    .ok()
                    .filter(|index| *index < entries.len())
                else {
                    continue;
                };
                if std::mem::replace(&mut seen[index], true) {
                    continue;
                }
                let entry = &entries[index];
                children
                    .entry((parent, entry_name(entry).to_lowercase()))
                    .or_insert(index);
                if entry.get(0x42) == Some(&STORAGE) {
                    storages.push(index);
                }
                pending.extend(
                    [u32_at(entry, 0x44), u32_at(entry, 0x48)]
                        .into_iter()
                        .flatten(),
                );
            }
        }
        let root = Entry::of(root)?;
        let mini_stream = file
            .chain_bytes(root.start, usize::try_from(root.size).ok()?)
            .unwrap_or_default();
        let mini_fat = file
            .chain_bytes(file.first_mini_fat, usize::MAX)
            .unwrap_or_default()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|word| u32::from_le_bytes(*word))
            .collect();
        Some(Self {
            file,
            directory,
            children,
            mini_stream,
            mini_fat,
        })
    }

    pub(crate) fn find(&self, path: &[&str]) -> Option<usize> {
        let mut index = 0;
        for name in path {
            index = *self.children.get(&(index, name.to_lowercase()))?;
        }
        Some(index)
    }

    pub(crate) fn size(&self, index: usize) -> Option<u64> {
        let entry = self.directory.as_chunks::<ENTRY>().0.get(index)?;
        (entry.get(0x42) == Some(&STREAM)).then_some(Entry::of(entry)?.size)
    }

    pub(crate) fn read(&self, index: usize, max_bytes: usize) -> Option<Vec<u8>> {
        let size = usize::try_from(self.size(index)?).ok()?;
        if size > max_bytes {
            return None;
        }
        let found = Entry::of(self.directory.as_chunks::<ENTRY>().0.get(index)?)?;
        let (table, sector, source, skip): (&[u32], usize, &[u8], usize) =
            if size < self.file.mini_cutoff {
                (&self.mini_fat, MINI_SECTOR, &self.mini_stream, 0)
            } else {
                (&self.file.fat, self.file.sector, self.file.bytes, 1)
            };
        let mut data = Vec::with_capacity(size);
        let mut current = found.start;
        let mut seen = HashSet::new();
        while data.len() < size && current < END_OF_CHAIN {
            if !seen.insert(current) {
                return None;
            }
            #[cfg(test)]
            WORK.with(|work| work.set(work.get() + 1));
            let at = usize::try_from(current)
                .ok()?
                .checked_add(skip)?
                .checked_mul(sector)?;
            data.extend_from_slice(source.get(at..at.checked_add(sector)?)?);
            current = *table.get(usize::try_from(current).ok()?)?;
        }
        if data.len() < size {
            return None;
        }
        data.truncate(size);
        Some(data)
    }
}

struct Entry {
    start: u32,
    size: u64,
}

impl Entry {
    fn of(entry: &[u8]) -> Option<Self> {
        Some(Self {
            start: u32_at(entry, 0x74)?,
            size: u64::from(u32_at(entry, 0x78)?),
        })
    }
}

fn entry_name(entry: &[u8]) -> String {
    let length = entry
        .get(0x40..0x42)
        .map_or(0, |bytes| {
            usize::from(u16::from_le_bytes([bytes[0], bytes[1]]))
        })
        .min(64);
    let units: Vec<u16> = entry
        .get(..length)
        .unwrap_or_default()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

struct File<'b> {
    bytes: &'b [u8],
    sector: usize,
    fat: Vec<u32>,
    first_directory: u32,
    first_mini_fat: u32,
    mini_cutoff: usize,
}

impl<'b> File<'b> {
    fn open(bytes: &'b [u8]) -> Option<Self> {
        if !is_compound(bytes) {
            return None;
        }
        let shift = u16::from_le_bytes([*bytes.get(0x1E)?, *bytes.get(0x1F)?]);
        if !matches!(shift, 9 | 12) {
            return None;
        }
        let sector = 1usize << shift;
        let sectors = bytes.len() / sector;
        let mut fat_sectors: Vec<u32> = Vec::new();
        for index in 0..HEADER_DIFAT {
            let value = u32_at(bytes, 0x4C + index * 4)?;
            if value >= END_OF_CHAIN {
                break;
            }
            fat_sectors.push(value);
        }
        let mut next = u32_at(bytes, 0x44)?;
        let mut steps = 0usize;
        while next < END_OF_CHAIN && steps <= sectors {
            steps += 1;
            let block = sector_bytes(bytes, sector, next)?;
            let words = sector / 4;
            for index in 0..words - 1 {
                let value = u32_at(block, index * 4)?;
                if value < END_OF_CHAIN {
                    fat_sectors.push(value);
                }
            }
            next = u32_at(block, (words - 1) * 4)?;
        }
        fat_sectors.truncate(sectors);
        let mut fat = Vec::with_capacity(fat_sectors.len() * sector / 4);
        for index in fat_sectors {
            let block = sector_bytes(bytes, sector, index)?;
            fat.extend(
                block
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|word| u32::from_le_bytes(*word)),
            );
        }
        Some(Self {
            bytes,
            sector,
            fat,
            first_directory: u32_at(bytes, 0x30)?,
            first_mini_fat: u32_at(bytes, 0x3C)?,
            mini_cutoff: usize::try_from(u32_at(bytes, 0x38)?).ok()?,
        })
    }

    fn chain_bytes(&self, start: u32, limit: usize) -> Option<Vec<u8>> {
        let mut data = Vec::new();
        for index in walk(&self.fat, start, self.bytes.len() / self.sector)? {
            data.extend_from_slice(sector_bytes(self.bytes, self.sector, index)?);
            if data.len() >= limit {
                break;
            }
        }
        Some(data)
    }
}

fn walk(table: &[u32], start: u32, max_steps: usize) -> Option<Vec<u32>> {
    let mut seen = vec![false; table.len().min(max_steps)];
    let mut chain = Vec::new();
    let mut current = start;
    while current < END_OF_CHAIN {
        let index = usize::try_from(current).ok()?;
        let visited = seen.get_mut(index)?;
        if *visited {
            return None;
        }
        *visited = true;
        chain.push(current);
        current = table[index];
    }
    Some(chain)
}

fn sector_bytes(bytes: &[u8], sector: usize, index: u32) -> Option<&[u8]> {
    #[cfg(test)]
    WORK.with(|work| work.set(work.get() + 1));
    let start = usize::try_from(index)
        .ok()?
        .checked_add(1)?
        .checked_mul(sector)?;
    bytes.get(start..start.checked_add(sector)?)
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let word = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([word[0], word[1], word[2], word[3]]))
}

#[cfg(test)]
#[path = "cfb.test.rs"]
mod tests;
