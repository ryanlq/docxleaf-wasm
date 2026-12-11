use super::*;
use crate::fixture;

fn kind<T: std::fmt::Debug>(result: Result<T, Error>) -> ErrorKind {
    result.unwrap_err().kind()
}

fn position(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
        .unwrap()
}

fn zip64_archive(offset_saturated: bool) -> Vec<u8> {
    let data = b"hello zip64";
    let crc = crc32(data);
    let name = b"a.txt";
    let mut archive = Vec::new();
    archive.extend_from_slice(&LOCAL_HEADER.to_le_bytes());
    archive.extend_from_slice(&[45, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    archive.extend_from_slice(&crc.to_le_bytes());
    archive.extend_from_slice(&(data.len() as u32).to_le_bytes());
    archive.extend_from_slice(&(data.len() as u32).to_le_bytes());
    archive.extend_from_slice(&(name.len() as u16).to_le_bytes());
    archive.extend_from_slice(&0u16.to_le_bytes());
    archive.extend_from_slice(name);
    archive.extend_from_slice(data);

    let mut extra = Vec::new();
    extra.extend_from_slice(&ZIP64_EXTRA_ID.to_le_bytes());
    let fields: u16 = if offset_saturated { 24 } else { 16 };
    extra.extend_from_slice(&fields.to_le_bytes());
    extra.extend_from_slice(&(data.len() as u64).to_le_bytes());
    extra.extend_from_slice(&(data.len() as u64).to_le_bytes());
    if offset_saturated {
        extra.extend_from_slice(&0u64.to_le_bytes());
    }

    let central_start = archive.len();
    archive.extend_from_slice(&CENTRAL_HEADER.to_le_bytes());
    archive.extend_from_slice(&[45, 0, 45, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    archive.extend_from_slice(&crc.to_le_bytes());
    archive.extend_from_slice(&SATURATED_32.to_le_bytes());
    archive.extend_from_slice(&SATURATED_32.to_le_bytes());
    archive.extend_from_slice(&(name.len() as u16).to_le_bytes());
    archive.extend_from_slice(&(extra.len() as u16).to_le_bytes());
    archive.extend_from_slice(&[0; 10]);
    let local_offset = if offset_saturated { SATURATED_32 } else { 0 };
    archive.extend_from_slice(&local_offset.to_le_bytes());
    archive.extend_from_slice(name);
    archive.extend_from_slice(&extra);
    let central_size = archive.len() - central_start;

    let record_start = archive.len();
    archive.extend_from_slice(&ZIP64_END_OF_CENTRAL_DIRECTORY.to_le_bytes());
    archive.extend_from_slice(&44u64.to_le_bytes());
    archive.extend_from_slice(&[45, 0, 45, 0]);
    archive.extend_from_slice(&[0; 8]);
    archive.extend_from_slice(&1u64.to_le_bytes());
    archive.extend_from_slice(&1u64.to_le_bytes());
    archive.extend_from_slice(&(central_size as u64).to_le_bytes());
    archive.extend_from_slice(&(central_start as u64).to_le_bytes());

    archive.extend_from_slice(&ZIP64_LOCATOR.to_le_bytes());
    archive.extend_from_slice(&0u32.to_le_bytes());
    archive.extend_from_slice(&(record_start as u64).to_le_bytes());
    archive.extend_from_slice(&1u32.to_le_bytes());

    archive.extend_from_slice(&END_OF_CENTRAL_DIRECTORY.to_le_bytes());
    archive.extend_from_slice(&[0; 4]);
    archive.extend_from_slice(&SATURATED_16.to_le_bytes());
    archive.extend_from_slice(&SATURATED_16.to_le_bytes());
    archive.extend_from_slice(&SATURATED_32.to_le_bytes());
    archive.extend_from_slice(&SATURATED_32.to_le_bytes());
    archive.extend_from_slice(&0u16.to_le_bytes());
    archive
}

#[test]
fn crc32_matches_the_known_check_value() {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    assert_eq!(crc32(b""), 0);
}

#[test]
fn reads_stored_entries() {
    let bytes = fixture::zip(&[("a.txt", b"alpha"), ("dir/b.txt", b"beta")]);
    let mut archive = Archive::open(&bytes, &Limits::default()).unwrap();

    assert_eq!(archive.read("a.txt").unwrap().unwrap(), b"alpha");
    assert_eq!(archive.read("dir/b.txt").unwrap().unwrap(), b"beta");
}

#[test]
fn reads_deflated_entries() {
    let text = "deflate me ".repeat(500);
    let bytes = fixture::zip_deflated(&[("big.txt", text.as_bytes()), ("empty.txt", b"")]);
    let mut archive = Archive::open(&bytes, &Limits::default()).unwrap();

    assert_eq!(archive.read("big.txt").unwrap().unwrap(), text.as_bytes());
    assert_eq!(archive.read("empty.txt").unwrap().unwrap(), b"");
}

#[test]
fn matches_names_case_insensitively_and_ignores_a_leading_slash() {
    let bytes = fixture::zip(&[("Word/Document.xml", b"x")]);
    let mut archive = Archive::open(&bytes, &Limits::default()).unwrap();

    assert!(archive.read("word/document.xml").unwrap().is_some());
    assert!(archive.read("/WORD/DOCUMENT.XML").unwrap().is_some());
}

#[test]
fn normalizes_backslashes_and_leading_slashes_in_entry_names() {
    let bytes = fixture::zip(&[("/word\\document.xml", b"x")]);
    let mut archive = Archive::open(&bytes, &Limits::default()).unwrap();

    assert!(archive.read("word/document.xml").unwrap().is_some());
}

#[test]
fn a_missing_entry_is_none() {
    let bytes = fixture::zip(&[("a.txt", b"x")]);
    let mut archive = Archive::open(&bytes, &Limits::default()).unwrap();

    assert_eq!(archive.read("b.txt").unwrap(), None);
}

#[test]
fn the_first_duplicate_entry_wins() {
    let bytes = fixture::zip(&[("a.txt", b"first"), ("A.TXT", b"second")]);
    let mut archive = Archive::open(&bytes, &Limits::default()).unwrap();

    assert_eq!(archive.read("a.txt").unwrap().unwrap(), b"first");
}

#[test]
fn the_first_duplicate_wins_among_many_and_across_cases() {
    let bytes = fixture::zip(&[
        ("x.txt", b"other"),
        ("Dir/A.txt", b"first"),
        ("dir/a.TXT", b"second"),
        ("DIR/A.TXT", b"third"),
    ]);
    let mut archive = Archive::open(&bytes, &Limits::default()).unwrap();

    assert_eq!(archive.read("/dir/a.txt").unwrap().unwrap(), b"first");
    assert_eq!(archive.read("DIR/A.TXT").unwrap().unwrap(), b"first");
    assert_eq!(zip_parts(&mut archive).1.len(), 2);
}

#[test]
fn finding_a_part_does_not_scan_the_entries() {
    let count = 2000;
    let names: Vec<String> = (0..count).map(|n| format!("media/image{n}.png")).collect();
    let parts: Vec<(&str, &[u8])> = names
        .iter()
        .map(|name| (name.as_str(), &b"x"[..]))
        .collect();
    let bytes = fixture::zip(&parts);
    let mut archive = Archive::open(&bytes, &Limits::default()).unwrap();
    let (entries, index) = zip_parts(&mut archive);
    assert_eq!(index.len(), count);

    for entry in entries {
        entry.name.clear();
    }

    for n in [0, count / 2, count - 1] {
        assert!(archive.contains(&format!("MEDIA/image{n}.png")));
    }
    assert!(!archive.contains("media/image2000.png"));
}

#[test]
fn a_flipped_data_byte_fails_the_crc_check() {
    let mut bytes = fixture::zip(&[("a.txt", b"hello world")]);
    let at = position(&bytes, b"hello world");
    bytes[at] ^= 0xFF;
    let mut archive = Archive::open(&bytes, &Limits::default()).unwrap();

    assert_eq!(kind(archive.read("a.txt")), ErrorKind::BadZip);
}

#[test]
fn rejects_the_compound_file_magic() {
    let mut bytes = COMPOUND_FILE_MAGIC.to_vec();
    bytes.extend_from_slice(&[0; 600]);

    assert_eq!(
        kind(Archive::open(&bytes, &Limits::default())),
        ErrorKind::CompoundFile
    );
}

#[test]
fn rejects_bytes_that_are_not_a_zip() {
    assert_eq!(
        kind(Archive::open(b"just some text", &Limits::default())),
        ErrorKind::NotZip
    );
    assert_eq!(
        kind(Archive::open(b"", &Limits::default())),
        ErrorKind::NotZip
    );
}

#[test]
fn rejects_more_entries_than_the_limit() {
    let bytes = fixture::zip(&[("a", b"1"), ("b", b"2"), ("c", b"3")]);
    let limits = Limits {
        max_entries: 2,
        ..Limits::default()
    };

    assert_eq!(
        kind(Archive::open(&bytes, &limits)),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn rejects_a_part_over_the_part_limit() {
    let bytes = fixture::zip(&[("a.txt", b"0123456789")]);
    let limits = Limits {
        max_part_bytes: 9,
        ..Limits::default()
    };
    let mut archive = Archive::open(&bytes, &limits).unwrap();

    assert_eq!(kind(archive.read("a.txt")), ErrorKind::LimitExceeded);
}

#[test]
fn a_lying_uncompressed_size_never_inflates_past_the_declared_size() {
    let big = vec![0u8; 4 * 1024 * 1024];
    let mut bytes = fixture::zip_deflated(&[("a.txt", &big)]);
    let header = position(&bytes, &CENTRAL_HEADER.to_le_bytes());
    bytes[header + 24..header + 28].copy_from_slice(&10u32.to_le_bytes());
    let mut archive = Archive::open(&bytes, &Limits::default()).unwrap();

    let failure = archive.read("a.txt").unwrap_err().kind();

    assert!(matches!(
        failure,
        ErrorKind::BadZip | ErrorKind::LimitExceeded
    ));
}

#[test]
fn the_total_budget_spans_reads() {
    let bytes = fixture::zip(&[("a", b"0123456789"), ("b", b"0123456789")]);
    let limits = Limits {
        max_total_bytes: 15,
        ..Limits::default()
    };
    let mut archive = Archive::open(&bytes, &limits).unwrap();

    assert!(archive.read("a").unwrap().is_some());
    assert_eq!(kind(archive.read("b")), ErrorKind::LimitExceeded);
}

#[test]
fn rejects_encrypted_and_unknown_methods_only_when_read() {
    let mut encrypted = fixture::zip(&[("a.txt", b"x"), ("b.txt", b"y")]);
    let first = position(&encrypted, &CENTRAL_HEADER.to_le_bytes());
    encrypted[first + 8] = 1;
    let mut archive = Archive::open(&encrypted, &Limits::default()).unwrap();
    assert_eq!(kind(archive.read("a.txt")), ErrorKind::BadZip);
    assert!(archive.read("b.txt").unwrap().is_some());

    let mut exotic = fixture::zip(&[("a.txt", b"x")]);
    let header = position(&exotic, &CENTRAL_HEADER.to_le_bytes());
    exotic[header + 10] = 12;
    let mut archive = Archive::open(&exotic, &Limits::default()).unwrap();
    assert_eq!(kind(archive.read("a.txt")), ErrorKind::BadZip);
}

#[test]
fn reads_a_zip64_archive() {
    for offset_saturated in [false, true] {
        let bytes = zip64_archive(offset_saturated);
        let mut archive = Archive::open(&bytes, &Limits::default()).unwrap();

        assert_eq!(archive.read("a.txt").unwrap().unwrap(), b"hello zip64");
    }
}

#[test]
fn a_saturated_field_without_its_zip64_value_is_bad() {
    let mut bytes = zip64_archive(false);
    let header = position(&bytes, &CENTRAL_HEADER.to_le_bytes());
    bytes[header + 30..header + 32].copy_from_slice(&0u16.to_le_bytes());
    let result = Archive::open(&bytes, &Limits::default());

    assert!(result.is_err());
}

#[test]
fn every_truncation_of_a_valid_archive_is_handled() {
    let bytes = fixture::zip_deflated(&[("a.txt", b"alpha alpha alpha"), ("b/c.txt", b"gamma")]);
    for length in 0..bytes.len() {
        let prefix = bytes.get(..length).unwrap();
        if let Ok(mut archive) = Archive::open(prefix, &Limits::default()) {
            let _ = archive.read("a.txt");
            let _ = archive.read("b/c.txt");
        }
    }
}

#[test]
fn a_truncated_archive_fails_to_open() {
    let bytes = fixture::zip(&[("a.txt", b"alpha")]);
    let cut = bytes.get(..bytes.len() - 5).unwrap();

    assert!(matches!(
        kind(Archive::open(cut, &Limits::default())),
        ErrorKind::NotZip | ErrorKind::BadZip
    ));
}

fn zip_parts<'r>(archive: &'r mut Archive<'_>) -> (&'r mut Vec<Entry>, &'r HashMap<String, usize>) {
    match &mut archive.source {
        Source::Zip { entries, index, .. } => (entries, index),
        Source::Loose(_) => panic!("not a ZIP archive"),
    }
}
