use miniz_oxide::deflate::compress_to_vec;

use crate::error::Error;
use crate::limits::Limits;
use crate::model::Document;
use crate::package::Package;
use crate::xml::Tree;
use crate::xml::TreeBudget;
use crate::xml::parse_within;
use crate::zip::crc32;

pub(crate) const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
pub(crate) const W14: &str = "http://schemas.microsoft.com/office/word/2010/wordml";
pub(crate) const W15: &str = "http://schemas.microsoft.com/office/word/2012/wordml";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

pub(crate) fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    build(entries, false)
}

pub(crate) fn zip_deflated(entries: &[(&str, &[u8])]) -> Vec<u8> {
    build(entries, true)
}

pub(crate) fn docx(document_body: &str) -> Vec<u8> {
    docx_with(document_body, &[])
}

pub(crate) fn docx_with(document_body: &str, parts: &[(&str, &str)]) -> Vec<u8> {
    docx_with_media(document_body, parts, &[], "")
}

pub(crate) fn docx_with_media(
    document_body: &str,
    parts: &[(&str, &str)],
    media: &[(&str, &[u8])],
    content_types: &str,
) -> Vec<u8> {
    let part = |short: &str| {
        parts
            .iter()
            .find(|(name, _)| *name == short)
            .map(|(_, xml)| *xml)
    };
    let mut files: Vec<(String, String)> = Vec::new();
    let mut relationships = String::new();
    for (short, root, kind) in [
        ("styles", "w:styles", "styles"),
        ("numbering", "w:numbering", "numbering"),
        ("footnotes", "w:footnotes", "footnotes"),
        ("endnotes", "w:endnotes", "endnotes"),
        ("settings", "w:settings", "settings"),
        ("comments", "w:comments", "comments"),
        ("commentsExtended", "w15:commentsEx", "commentsExtended"),
        ("header1", "w:hdr", "header"),
        ("header2", "w:hdr", "header"),
        ("header3", "w:hdr", "header"),
        ("footer1", "w:ftr", "footer"),
        ("footer2", "w:ftr", "footer"),
        ("footer3", "w:ftr", "footer"),
    ] {
        if let Some(inner) = part(short) {
            files.push((
                format!("word/{short}.xml"),
                format!(
                    r#"<{root} xmlns:w="{W}" xmlns:r="{R}" xmlns:w14="{W14}" xmlns:w15="{W15}">{inner}</{root}>"#
                ),
            ));
            relationships.push_str(&format!(
                r#"<Relationship Id="rId-{short}" Type="{RELATIONSHIP_TYPE}/{kind}" Target="{short}.xml"/>"#
            ));
            if let Some(inner) = part(&format!("{short}-rels")) {
                files.push((
                    format!("word/_rels/{short}.xml.rels"),
                    format!(
                        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{inner}</Relationships>"#
                    ),
                ));
            }
        }
    }
    for (name, xml) in parts.iter().filter(|(name, _)| name.starts_with("word/")) {
        files.push(((*name).to_string(), (*xml).to_string()));
    }
    relationships.push_str(part("rels").unwrap_or_default());
    let content_types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>{content_types}</Types>"#
    );
    let package_rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{RELATIONSHIP_TYPE}/officeDocument" Target="word/document.xml"/></Relationships>"#
    );
    let document = format!(
        r#"<w:document xmlns:w="{W}" xmlns:r="{R}"><w:body>{document_body}</w:body></w:document>"#
    );
    let document_rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{relationships}</Relationships>"#
    );
    let mut entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", content_types.as_bytes()),
        ("_rels/.rels", package_rels.as_bytes()),
        ("word/document.xml", document.as_bytes()),
        ("word/_rels/document.xml.rels", document_rels.as_bytes()),
    ];
    for (name, xml) in &files {
        entries.push((name, xml.as_bytes()));
    }
    entries.extend_from_slice(media);
    zip_deflated(&entries)
}

fn build(entries: &[(&str, &[u8])], deflate: bool) -> Vec<u8> {
    let mut archive = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let (method, stored) = if deflate {
            (8u16, compress_to_vec(data, 6))
        } else {
            (0u16, data.to_vec())
        };
        let crc = crc32(data);
        let offset = u32::try_from(archive.len()).unwrap();
        let name_length = u16::try_from(name.len()).unwrap();
        let compressed = u32::try_from(stored.len()).unwrap();
        let uncompressed = u32::try_from(data.len()).unwrap();

        archive.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        archive.extend_from_slice(&20u16.to_le_bytes());
        archive.extend_from_slice(&0u16.to_le_bytes());
        archive.extend_from_slice(&method.to_le_bytes());
        archive.extend_from_slice(&0u16.to_le_bytes());
        archive.extend_from_slice(&0x21u16.to_le_bytes());
        archive.extend_from_slice(&crc.to_le_bytes());
        archive.extend_from_slice(&compressed.to_le_bytes());
        archive.extend_from_slice(&uncompressed.to_le_bytes());
        archive.extend_from_slice(&name_length.to_le_bytes());
        archive.extend_from_slice(&0u16.to_le_bytes());
        archive.extend_from_slice(name.as_bytes());
        archive.extend_from_slice(&stored);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x21u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&compressed.to_le_bytes());
        central.extend_from_slice(&uncompressed.to_le_bytes());
        central.extend_from_slice(&name_length.to_le_bytes());
        central.extend_from_slice(&[0; 12]);
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = u32::try_from(archive.len()).unwrap();
    let central_size = u32::try_from(central.len()).unwrap();
    let count = u16::try_from(entries.len()).unwrap();
    archive.extend_from_slice(&central);
    archive.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    archive.extend_from_slice(&[0; 4]);
    archive.extend_from_slice(&count.to_le_bytes());
    archive.extend_from_slice(&count.to_le_bytes());
    archive.extend_from_slice(&central_size.to_le_bytes());
    archive.extend_from_slice(&central_offset.to_le_bytes());
    archive.extend_from_slice(&0u16.to_le_bytes());
    archive
}

pub(crate) fn parse_xml(bytes: &[u8], limits: &Limits) -> Result<Tree, Error> {
    parse_within(bytes, limits, &mut TreeBudget::new(limits))
}

pub(crate) fn read(bytes: &[u8]) -> Result<Document, Error> {
    let mut package = Package::open(bytes, &Limits::default())?;
    crate::body::read(&mut package)
}

pub(crate) fn compound(name: &str, data: &[u8]) -> Vec<u8> {
    compound_streams(&[(name, data)])
}

pub(crate) fn compound_streams(streams: &[(&str, &[u8])]) -> Vec<u8> {
    const SECTOR: usize = 512;
    const MINI: usize = 64;
    const CUTOFF: usize = 4096;
    const END: u32 = 0xFFFF_FFFE;
    const FREE: u32 = 0xFFFF_FFFF;
    const FAT_SECTOR: u32 = 0xFFFF_FFFD;
    let index = |value: usize| u32::try_from(value).unwrap();
    let mut mini_stream = Vec::new();
    let mut mini_fat: Vec<u32> = Vec::new();
    let mut regular = Vec::new();
    let mut placed = Vec::new();
    for (_, data) in streams {
        let small = data.len() < CUTOFF;
        let unit = if small { MINI } else { SECTOR };
        let count = data.len().div_ceil(unit).max(1);
        let mut padded = data.to_vec();
        padded.resize(count * unit, 0);
        if small {
            let start = mini_fat.len();
            mini_fat.extend((0..count).map(|step| {
                if step + 1 == count {
                    END
                } else {
                    index(start + step + 1)
                }
            }));
            mini_stream.extend(padded);
            placed.push((true, start, count));
        } else {
            placed.push((false, regular.len() / SECTOR, count));
            regular.extend(padded);
        }
    }
    let mut storages: Vec<String> = Vec::new();
    for (name, _) in streams {
        let parts: Vec<&str> = name.split('/').collect();
        for depth in 1..parts.len() {
            let path = parts[..depth].join("/");
            if !storages.contains(&path) {
                storages.push(path);
            }
        }
    }
    let directory = (streams.len() + storages.len() + 1).div_ceil(SECTOR / 128);
    let mini_fat_sectors = (mini_fat.len() * 4).div_ceil(SECTOR);
    let mini_sectors = mini_stream.len().div_ceil(SECTOR);
    let regular_sectors = regular.len() / SECTOR;
    let rest = directory + mini_fat_sectors + mini_sectors + regular_sectors;
    let mut fat_sectors = 1;
    while fat_sectors * (SECTOR / 4) < fat_sectors + rest {
        fat_sectors += 1;
    }
    let first_directory = fat_sectors;
    let first_mini_fat = first_directory + directory;
    let first_mini = first_mini_fat + mini_fat_sectors;
    let first_regular = first_mini + mini_sectors;
    let mut fat = vec![FREE; fat_sectors * SECTOR / 4];
    fat[..fat_sectors].fill(FAT_SECTOR);
    let chain = |fat: &mut Vec<u32>, start: usize, count: usize| {
        for step in 0..count {
            fat[start + step] = if step + 1 == count {
                END
            } else {
                index(start + step + 1)
            };
        }
    };
    chain(&mut fat, first_directory, directory);
    chain(&mut fat, first_mini_fat, mini_fat_sectors);
    chain(&mut fat, first_mini, mini_sectors);
    for (small, start, count) in &placed {
        if !small {
            chain(&mut fat, first_regular + start, *count);
        }
    }
    let mut file = vec![0u8; SECTOR];
    file[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
    let put = |file: &mut Vec<u8>, at: usize, value: u32| {
        file[at..at + 4].copy_from_slice(&value.to_le_bytes());
    };
    file[0x18..0x1A].copy_from_slice(&0x3Eu16.to_le_bytes());
    file[0x1A..0x1C].copy_from_slice(&3u16.to_le_bytes());
    file[0x1C..0x1E].copy_from_slice(&0xFFFEu16.to_le_bytes());
    file[0x1E..0x20].copy_from_slice(&9u16.to_le_bytes());
    file[0x20..0x22].copy_from_slice(&6u16.to_le_bytes());
    put(&mut file, 0x2C, index(fat_sectors));
    put(&mut file, 0x30, index(first_directory));
    put(&mut file, 0x38, index(CUTOFF));
    put(
        &mut file,
        0x3C,
        if mini_fat_sectors > 0 {
            index(first_mini_fat)
        } else {
            END
        },
    );
    put(&mut file, 0x40, index(mini_fat_sectors));
    put(&mut file, 0x44, END);
    for slot in 0..109 {
        let value = if slot < fat_sectors {
            index(slot)
        } else {
            FREE
        };
        put(&mut file, 0x4C + slot * 4, value);
    }
    for value in fat {
        file.extend_from_slice(&value.to_le_bytes());
    }
    let entry = |name: &str, kind: u8, start: u32, size: usize| {
        let mut entry = vec![0u8; 128];
        let units: Vec<u16> = name.encode_utf16().chain([0]).collect();
        for (index, unit) in units.iter().enumerate() {
            entry[index * 2..index * 2 + 2].copy_from_slice(&unit.to_le_bytes());
        }
        entry[0x40..0x42].copy_from_slice(&u16::try_from(units.len() * 2).unwrap().to_le_bytes());
        entry[0x42] = kind;
        entry[0x44..0x50].fill(0xFF);
        entry[0x74..0x78].copy_from_slice(&start.to_le_bytes());
        entry[0x78..0x7C].copy_from_slice(&u32::try_from(size).unwrap().to_le_bytes());
        entry
    };
    let entries = entry(
        "Root Entry",
        5,
        if mini_sectors > 0 {
            index(first_mini)
        } else {
            END
        },
        mini_stream.len(),
    );
    let mut tree: Vec<Vec<u8>> = vec![entries];
    let mut paths: Vec<String> = vec![String::new()];
    let mut last_child: Vec<Option<usize>> = vec![None];
    let mut attach = |tree: &mut Vec<Vec<u8>>,
                      paths: &mut Vec<String>,
                      path: &str,
                      item: Vec<u8>| {
        let parent_path = path.rsplit_once('/').map_or("", |(parent, _)| parent);
        let parent = paths.iter().position(|known| known == parent_path).unwrap();
        let at = tree.len();
        match last_child[parent] {
            Some(previous) => tree[previous][0x48..0x4C].copy_from_slice(&index(at).to_le_bytes()),
            None => tree[parent][0x4C..0x50].copy_from_slice(&index(at).to_le_bytes()),
        }
        last_child[parent] = Some(at);
        last_child.push(None);
        tree.push(item);
        paths.push(path.to_string());
    };
    for storage in &storages {
        let name = storage.rsplit('/').next().unwrap();
        attach(&mut tree, &mut paths, storage, entry(name, 1, 0, 0));
    }
    for ((name, data), (small, start, _)) in streams.iter().zip(&placed) {
        let start = if *small {
            index(*start)
        } else {
            index(first_regular + start)
        };
        let leaf = name.rsplit('/').next().unwrap();
        attach(
            &mut tree,
            &mut paths,
            name,
            entry(leaf, 2, start, data.len()),
        );
    }
    let mut entries: Vec<u8> = tree.concat();
    entries.resize(directory * SECTOR, 0);
    file.extend(entries);
    let mut mini_fat_bytes: Vec<u8> = mini_fat
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    mini_fat_bytes.resize(mini_fat_sectors * SECTOR, 0xFF);
    file.extend(mini_fat_bytes);
    mini_stream.resize(mini_sectors * SECTOR, 0);
    file.extend(mini_stream);
    file.extend(regular);
    file
}

pub(crate) struct WordStyle<'s> {
    pub(crate) built_in: u16,
    pub(crate) name: &'s str,
    pub(crate) base: u16,
    pub(crate) sprms: &'s [u8],
    pub(crate) character: &'s [u8],
}

pub(crate) struct WordParagraph<'s> {
    pub(crate) text: &'s str,
    pub(crate) style: u16,
    pub(crate) sprms: &'s [u8],
    pub(crate) runs: &'s [(usize, &'s [u8])],
}

pub(crate) struct WordLevel<'s> {
    pub(crate) format: u8,
    pub(crate) start: u32,
    pub(crate) text: &'s str,
    pub(crate) indent: i16,
}

pub(crate) struct WordList<'s> {
    pub(crate) id: u32,
    pub(crate) levels: &'s [WordLevel<'s>],
    pub(crate) starts: &'s [(u8, u32)],
}

pub(crate) fn word_97(
    paragraphs: &[WordParagraph<'_>],
    styles: &[WordStyle<'_>],
    sections: &[(u32, &[u8])],
) -> Vec<u8> {
    word_97_with_lists(paragraphs, styles, sections, &[])
}

pub(crate) fn word_97_with_lists(
    paragraphs: &[WordParagraph<'_>],
    styles: &[WordStyle<'_>],
    sections: &[(u32, &[u8])],
    lists: &[WordList<'_>],
) -> Vec<u8> {
    let (mut word, mut table) = word_streams(paragraphs, styles, sections);
    let mut definitions = i16::try_from(lists.len()).unwrap().to_le_bytes().to_vec();
    for list in lists {
        definitions.extend_from_slice(&list.id.to_le_bytes());
        definitions.extend_from_slice(&[0; 4]);
        for _ in 0..9 {
            definitions.extend_from_slice(&0x0FFFu16.to_le_bytes());
        }
        definitions.push(u8::from(list.levels.len() == 1));
        definitions.push(0);
    }
    let headers = definitions.len();
    for list in lists {
        let count = if list.levels.len() == 1 { 1 } else { 9 };
        for index in 0..count {
            let fallback = WordLevel {
                format: 0,
                start: 1,
                text: "",
                indent: 0,
            };
            let level = list.levels.get(index).unwrap_or(&fallback);
            let mut fixed = [0u8; 28];
            fixed[..4].copy_from_slice(&level.start.to_le_bytes());
            fixed[4] = level.format;
            fixed[25] = 4;
            definitions.extend_from_slice(&fixed);
            definitions.extend_from_slice(&[0x0F, 0x84]);
            definitions.extend_from_slice(&level.indent.to_le_bytes());
            let units: Vec<u16> = level.text.encode_utf16().collect();
            definitions.extend_from_slice(&u16::try_from(units.len()).unwrap().to_le_bytes());
            for unit in units {
                definitions.extend_from_slice(&unit.to_le_bytes());
            }
        }
    }
    let mut instances = u32::try_from(lists.len()).unwrap().to_le_bytes().to_vec();
    for list in lists {
        instances.extend_from_slice(&list.id.to_le_bytes());
        instances.extend_from_slice(&[0; 8]);
        instances.push(u8::try_from(list.starts.len()).unwrap());
        instances.extend_from_slice(&[0; 3]);
    }
    for list in lists {
        instances.extend_from_slice(&u32::MAX.to_le_bytes());
        for (level, start) in list.starts {
            instances.extend_from_slice(&start.to_le_bytes());
            instances.extend_from_slice(&(u32::from(*level) | 0x10).to_le_bytes());
        }
    }
    let blob = 154;
    let mut point = |slot: usize, data: Vec<u8>, length: usize| {
        let at = u32::try_from(table.len()).unwrap();
        word[blob + slot * 4..blob + slot * 4 + 4].copy_from_slice(&at.to_le_bytes());
        word[blob + slot * 4 + 4..blob + slot * 4 + 8]
            .copy_from_slice(&u32::try_from(length).unwrap().to_le_bytes());
        table.extend(data);
    };
    if !lists.is_empty() {
        point(146, definitions, headers);
        let length = instances.len();
        point(148, instances, length);
    }
    word_file(&word, &table)
}

pub(crate) fn word_file(word: &[u8], table: &[u8]) -> Vec<u8> {
    compound_streams(&[("WordDocument", word), ("1Table", table)])
}

pub(crate) fn word_streams(
    paragraphs: &[WordParagraph<'_>],
    styles: &[WordStyle<'_>],
    sections: &[(u32, &[u8])],
) -> (Vec<u8>, Vec<u8>) {
    const TEXT_AT: usize = 1024;
    const PAGE: usize = 512;
    let index = |value: usize| u32::try_from(value).unwrap();
    let mut word = vec![0u8; TEXT_AT];
    let mut table = Vec::new();
    let put16 = |bytes: &mut Vec<u8>, at: usize, value: u16| {
        bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
    };
    let put32 = |bytes: &mut Vec<u8>, at: usize, value: u32| {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    };
    put16(&mut word, 0, 0xA5EC);
    put16(&mut word, 2, 0x00C1);
    put16(&mut word, 0x0A, 0x0200);
    put16(&mut word, 32, 14);
    put16(&mut word, 62, 22);
    put16(&mut word, 152, 93);
    let blob = 154;
    let mut runs = Vec::new();
    let mut looks = Vec::new();
    let mut characters = 0usize;
    for paragraph in paragraphs {
        let start = word.len();
        for unit in paragraph.text.encode_utf16() {
            word.extend_from_slice(&unit.to_le_bytes());
            characters += 1;
        }
        let mut papx = paragraph.style.to_le_bytes().to_vec();
        papx.extend_from_slice(paragraph.sprms);
        runs.push((index(start), index(word.len()), papx));
        let mut edges = vec![(0, &[][..])];
        edges.extend_from_slice(paragraph.runs);
        for (at, (from, sprms)) in edges.iter().enumerate() {
            let to = edges
                .get(at + 1)
                .map_or((word.len() - start) / 2, |next| next.0);
            if from < &to {
                looks.push((
                    index(start + from * 2),
                    index(start + to * 2),
                    sprms.to_vec(),
                ));
            }
        }
    }
    put32(&mut word, 64 + 3 * 4, index(characters));
    let mut pages = Vec::new();
    let mut remaining = runs.as_slice();
    while !remaining.is_empty() {
        word.resize(word.len().next_multiple_of(PAGE), 0);
        let page = word.len() / PAGE;
        let mut fkp = vec![0u8; PAGE];
        let mut count = 0;
        let mut used = 0;
        while count < remaining.len() {
            let papx = &remaining[count].2;
            let size = papx_size(papx);
            if 4 * (count + 2) + 13 * (count + 1) + used + size + 1 > PAGE {
                break;
            }
            used += size;
            count += 1;
        }
        assert!(count > 0, "a paragraph's properties do not fit one page");
        let mut offset = PAGE - 1;
        for (slot, (start, end, papx)) in remaining[..count].iter().enumerate() {
            put32(&mut fkp, slot * 4, *start);
            put32(&mut fkp, (slot + 1) * 4, *end);
            let cb = papx.len() / 2 + 1;
            offset = (offset - papx_size(papx)) & !1;
            fkp[offset] = u8::try_from(cb).unwrap();
            fkp[offset + 1..offset + 1 + papx.len()].copy_from_slice(papx);
            fkp[(count + 1) * 4 + slot * 13] = u8::try_from(offset / 2).unwrap();
        }
        fkp[PAGE - 1] = u8::try_from(count).unwrap();
        pages.push((remaining[0].0, remaining[count - 1].1, page));
        word.extend(fkp);
        remaining = &remaining[count..];
    }
    let mut character_pages = Vec::new();
    let mut remaining = looks.as_slice();
    while !remaining.is_empty() {
        word.resize(word.len().next_multiple_of(PAGE), 0);
        let page = word.len() / PAGE;
        let mut fkp = vec![0u8; PAGE];
        let mut count = 0;
        let mut used = 0;
        while count < remaining.len() {
            let size = (remaining[count].2.len() + 2) & !1;
            if 5 * (count + 1) + 4 + used + size + 1 > PAGE {
                break;
            }
            used += size;
            count += 1;
        }
        assert!(count > 0, "a run's properties do not fit one page");
        let mut offset = PAGE - 1;
        for (slot, (start, end, chpx)) in remaining[..count].iter().enumerate() {
            put32(&mut fkp, slot * 4, *start);
            put32(&mut fkp, (slot + 1) * 4, *end);
            if chpx.is_empty() {
                continue;
            }
            offset = (offset - chpx.len() - 1) & !1;
            fkp[offset] = u8::try_from(chpx.len()).unwrap();
            fkp[offset + 1..offset + 1 + chpx.len()].copy_from_slice(chpx);
            fkp[(count + 1) * 4 + slot] = u8::try_from(offset / 2).unwrap();
        }
        fkp[PAGE - 1] = u8::try_from(count).unwrap();
        character_pages.push((remaining[0].0, remaining[count - 1].1, page));
        word.extend(fkp);
        remaining = &remaining[count..];
    }
    let mut sepx_at = Vec::new();
    for (_, sprms) in sections {
        sepx_at.push(index(word.len()));
        word.extend_from_slice(&u16::try_from(sprms.len()).unwrap().to_le_bytes());
        word.extend_from_slice(sprms);
    }
    let pointer = |word: &mut Vec<u8>, slot: usize, table: &mut Vec<u8>, data: Vec<u8>| {
        put32(word, blob + slot * 4, index(table.len()));
        put32(word, blob + slot * 4 + 4, index(data.len()));
        table.extend(data);
    };
    let mut clx = vec![2u8];
    clx.extend_from_slice(&16u32.to_le_bytes());
    clx.extend_from_slice(&0u32.to_le_bytes());
    clx.extend_from_slice(&index(characters).to_le_bytes());
    clx.extend_from_slice(&[0, 0]);
    clx.extend_from_slice(&index(TEXT_AT).to_le_bytes());
    clx.extend_from_slice(&[0, 0]);
    pointer(&mut word, 66, &mut table, clx);
    pointer(&mut word, 26, &mut table, bin_table(&pages));
    if !looks.is_empty() {
        pointer(&mut word, 24, &mut table, bin_table(&character_pages));
    }
    let mut sheet = vec![0u8; 20];
    put16(&mut sheet, 0, 18);
    put16(&mut sheet, 2, u16::try_from(styles.len()).unwrap());
    put16(&mut sheet, 4, 10);
    for style in styles {
        let mut std = vec![0u8; 10];
        put16(&mut std, 0, style.built_in);
        put16(&mut std, 2, 1 | (style.base << 4));
        put16(&mut std, 4, 2);
        let units: Vec<u16> = style.name.encode_utf16().collect();
        std.extend_from_slice(&u16::try_from(units.len()).unwrap().to_le_bytes());
        for unit in units {
            std.extend_from_slice(&unit.to_le_bytes());
        }
        std.extend_from_slice(&[0, 0]);
        let mut upx = 0u16.to_le_bytes().to_vec();
        upx.extend_from_slice(style.sprms);
        std.extend_from_slice(&u16::try_from(upx.len()).unwrap().to_le_bytes());
        std.extend(upx);
        std.resize(std.len().next_multiple_of(2), 0);
        std.extend_from_slice(&u16::try_from(style.character.len()).unwrap().to_le_bytes());
        std.extend_from_slice(style.character);
        std.resize(std.len().next_multiple_of(2), 0);
        sheet.extend_from_slice(&u16::try_from(std.len()).unwrap().to_le_bytes());
        sheet.extend(std);
    }
    pointer(&mut word, 2, &mut table, sheet);
    if !sections.is_empty() {
        let mut plc = 0u32.to_le_bytes().to_vec();
        for (end, _) in sections {
            plc.extend_from_slice(&end.to_le_bytes());
        }
        for sepx in &sepx_at {
            plc.extend_from_slice(&[0, 0]);
            plc.extend_from_slice(&sepx.to_le_bytes());
            plc.extend_from_slice(&[0; 6]);
        }
        pointer(&mut word, 12, &mut table, plc);
    }
    (word, table)
}

fn bin_table(pages: &[(u32, u32, usize)]) -> Vec<u8> {
    let mut bins = Vec::new();
    for (start, _, _) in pages {
        bins.extend_from_slice(&start.to_le_bytes());
    }
    if let Some((_, end, _)) = pages.last() {
        bins.extend_from_slice(&end.to_le_bytes());
    }
    for (_, _, page) in pages {
        bins.extend_from_slice(&u32::try_from(*page).unwrap().to_le_bytes());
    }
    bins
}

fn papx_size(papx: &[u8]) -> usize {
    2 * (papx.len() / 2 + 1) + 2
}

pub(crate) struct Word6<'s> {
    pub(crate) paragraphs: &'s [Word6Paragraph<'s>],
    pub(crate) styles: &'s [WordStyle<'s>],
    pub(crate) fonts: &'s [(&'s str, u8)],
    pub(crate) sections: &'s [(u32, &'s [u8])],
    pub(crate) header: &'s [u8],
    pub(crate) language: u16,
    pub(crate) macintosh: bool,
    pub(crate) wide: bool,
}

pub(crate) struct Word6Paragraph<'s> {
    pub(crate) text: &'s [u8],
    pub(crate) style: u16,
    pub(crate) sprms: &'s [u8],
    pub(crate) runs: &'s [(usize, &'s [u8])],
}

pub(crate) fn word_6(file: &Word6<'_>) -> Vec<u8> {
    compound_streams(&[("WordDocument", &word_6_stream(file))])
}

pub(crate) fn word_6_stream(file: &Word6<'_>) -> Vec<u8> {
    const TEXT_AT: usize = 0x300;
    const PAGE: usize = 512;
    let index = |value: usize| u32::try_from(value).unwrap();
    let put16 = |bytes: &mut Vec<u8>, at: usize, value: u16| {
        bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
    };
    let put32 = |bytes: &mut Vec<u8>, at: usize, value: u32| {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    };
    let width = if file.wide { 2 } else { 1 };
    let mut word = vec![0u8; TEXT_AT];
    put16(&mut word, 0, 0xA5DC);
    put16(&mut word, 2, 101);
    put16(&mut word, 6, file.language);
    put16(&mut word, 0x0A, if file.wide { 0x1000 } else { 0 });
    word[0x12] = u8::from(file.macintosh);
    let mut paragraphs = Vec::new();
    let mut looks = Vec::new();
    for paragraph in file.paragraphs {
        let start = word.len();
        word.extend_from_slice(paragraph.text);
        let mut papx = paragraph.style.to_le_bytes().to_vec();
        papx.extend_from_slice(paragraph.sprms);
        papx.resize(papx.len().next_multiple_of(2), 0);
        paragraphs.push((index(start), index(word.len()), papx));
        let mut edges = vec![(0, &[][..])];
        edges.extend_from_slice(paragraph.runs);
        for (at, (from, sprms)) in edges.iter().enumerate() {
            let to = edges
                .get(at + 1)
                .map_or((word.len() - start) / width, |next| next.0);
            if from < &to {
                looks.push((
                    index(start + from * width),
                    index(start + to * width),
                    sprms.to_vec(),
                ));
            }
        }
    }
    let main = word.len();
    let mut headers = Vec::new();
    if !file.header.is_empty() {
        word.extend_from_slice(file.header);
        word.push(b'\r');
        paragraphs.push((index(main), index(word.len()), vec![0, 0]));
        let length = index(file.header.len() / width);
        for cp in [0, length, length + 1] {
            headers.extend_from_slice(&cp.to_le_bytes());
        }
    }
    let end = word.len();
    put32(&mut word, 0x18, index(TEXT_AT));
    put32(&mut word, 0x1C, index(end));
    put32(&mut word, 0x34, index((main - TEXT_AT) / width));
    put32(&mut word, 0x3C, index(file.header.len() / width));
    let pack = |word: &mut Vec<u8>, runs: &[(u32, u32, Vec<u8>)], paragraphs: bool| {
        let entry = if paragraphs { 7 } else { 1 };
        let mut bins: Vec<(u32, u32, usize)> = Vec::new();
        let mut remaining = runs;
        while !remaining.is_empty() {
            word.resize(word.len().next_multiple_of(PAGE), 0);
            let page = word.len() / PAGE;
            let mut fkp = vec![0u8; PAGE];
            let mut count = 0;
            let mut used = 0;
            while count < remaining.len() {
                let size = (remaining[count].2.len() + 2) & !1;
                if 4 * (count + 2) + entry * (count + 1) + used + size + 1 > PAGE {
                    break;
                }
                used += size;
                count += 1;
            }
            assert!(count > 0, "a run's properties do not fit one page");
            let mut offset = PAGE - 1;
            for (slot, (start, end, bytes)) in remaining[..count].iter().enumerate() {
                put32(&mut fkp, slot * 4, *start);
                put32(&mut fkp, (slot + 1) * 4, *end);
                if bytes.is_empty() {
                    continue;
                }
                offset = (offset - bytes.len() - 1) & !1;
                fkp[offset] = u8::try_from(if paragraphs {
                    bytes.len() / 2
                } else {
                    bytes.len()
                })
                .unwrap();
                fkp[offset + 1..offset + 1 + bytes.len()].copy_from_slice(bytes);
                fkp[(count + 1) * 4 + slot * entry] = u8::try_from(offset / 2).unwrap();
            }
            fkp[PAGE - 1] = u8::try_from(count).unwrap();
            bins.push((remaining[0].0, remaining[count - 1].1, page));
            word.extend(fkp);
            remaining = &remaining[count..];
        }
        let mut plc = Vec::new();
        for (start, _, _) in &bins {
            plc.extend_from_slice(&start.to_le_bytes());
        }
        if let Some((_, end, _)) = bins.last() {
            plc.extend_from_slice(&end.to_le_bytes());
        }
        for (_, _, page) in &bins {
            plc.extend_from_slice(&u16::try_from(*page).unwrap().to_le_bytes());
        }
        plc
    };
    let paragraph_bins = pack(&mut word, &paragraphs, true);
    let character_bins = pack(&mut word, &looks, false);
    let mut sheet = vec![0u8; 16];
    put16(&mut sheet, 0, 14);
    put16(&mut sheet, 2, u16::try_from(file.styles.len()).unwrap());
    put16(&mut sheet, 4, 8);
    for style in file.styles {
        let mut std = vec![0u8; 8];
        put16(&mut std, 0, style.built_in);
        put16(&mut std, 2, 1 | (style.base << 4));
        put16(&mut std, 4, 2);
        std.push(u8::try_from(style.name.len()).unwrap());
        std.extend_from_slice(style.name.as_bytes());
        std.push(0);
        std.resize(std.len().next_multiple_of(2), 0);
        let mut upx = 0u16.to_le_bytes().to_vec();
        upx.extend_from_slice(style.sprms);
        std.extend_from_slice(&u16::try_from(upx.len()).unwrap().to_le_bytes());
        std.extend(upx);
        std.resize(std.len().next_multiple_of(2), 0);
        std.extend_from_slice(&u16::try_from(style.character.len()).unwrap().to_le_bytes());
        std.extend_from_slice(style.character);
        sheet.extend_from_slice(&u16::try_from(std.len()).unwrap().to_le_bytes());
        sheet.extend(std);
    }
    let mut fonts = vec![0u8, 0];
    for (name, charset) in file.fonts {
        let mut entry = vec![0, 0, 0, *charset, 0];
        entry.extend_from_slice(name.as_bytes());
        entry.push(0);
        fonts.push(u8::try_from(entry.len()).unwrap());
        fonts.extend(entry);
    }
    let total = u16::try_from(fonts.len()).unwrap();
    put16(&mut fonts, 0, total);
    let mut sepx_at = Vec::new();
    for (_, sprms) in file.sections {
        word.resize(word.len().next_multiple_of(2), 0);
        sepx_at.push(index(word.len()));
        word.extend_from_slice(&u16::try_from(sprms.len()).unwrap().to_le_bytes());
        word.extend_from_slice(sprms);
    }
    let mut sections = Vec::new();
    if !file.sections.is_empty() {
        sections.extend_from_slice(&0u32.to_le_bytes());
        for (end, _) in file.sections {
            sections.extend_from_slice(&end.to_le_bytes());
        }
        for sepx in &sepx_at {
            sections.extend_from_slice(&[0, 0]);
            sections.extend_from_slice(&sepx.to_le_bytes());
            sections.extend_from_slice(&[0; 6]);
        }
    }
    for (pair, data) in [
        (1, sheet),
        (6, sections),
        (12, character_bins),
        (13, paragraph_bins),
        (15, fonts),
        (11, headers),
    ] {
        let at = index(word.len());
        put32(&mut word, 0x58 + pair * 8, at);
        put32(&mut word, 0x58 + pair * 8 + 4, index(data.len()));
        word.extend(data);
    }
    word
}
