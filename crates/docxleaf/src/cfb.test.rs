use super::*;
use crate::fixture::compound;
use crate::fixture::compound_streams;

#[test]
fn a_small_stream_is_read_from_the_mini_stream() {
    let data: Vec<u8> = (0..200u8).collect();
    let file = compound("Equation Native", &data);
    assert!(is_compound(&file));
    assert_eq!(stream(&file, "Equation Native", 1 << 20), Some(data));
}

#[test]
fn a_large_stream_is_read_from_regular_sectors() {
    let data: Vec<u8> = (0..5000u32).map(|value| (value % 251) as u8).collect();
    let file = compound("Contents", &data);
    assert_eq!(stream(&file, "Contents", 1 << 20), Some(data));
}

#[test]
fn names_match_without_case() {
    let file = compound("Equation Native", b"abc");
    assert_eq!(stream(&file, "equation native", 16), Some(b"abc".to_vec()));
}

#[test]
fn a_missing_or_oversized_stream_reads_as_nothing() {
    let file = compound("Equation Native", b"abc");
    assert_eq!(stream(&file, "Other", 16), None);
    assert_eq!(stream(&file, "Equation Native", 2), None);
    assert!(!is_compound(b"PK\x03\x04"));
    assert_eq!(stream(b"PK\x03\x04", "Equation Native", 16), None);
}

#[test]
fn a_cut_file_reads_as_nothing() {
    let data: Vec<u8> = vec![7; 5000];
    let file = compound("Contents", &data);
    for cut in [10, 0x200, 0x600, file.len() - 1] {
        assert_eq!(
            stream(&file[..cut], "Contents", 1 << 20),
            None,
            "cut at {cut}"
        );
    }
}

#[test]
fn a_chain_that_loops_ends() {
    let data: Vec<u8> = vec![7; 5000];
    let mut file = compound("Contents", &data);
    file[0x200 + 3 * 4..0x200 + 4 * 4].copy_from_slice(&3u32.to_le_bytes());
    assert_eq!(stream(&file, "Contents", usize::MAX), None);
    let mut file = compound("Contents", &data);
    file[0x400 + 128 + 0x78..0x400 + 128 + 0x7C].copy_from_slice(&u32::MAX.to_le_bytes());
    file[0x200 + 3 * 4..0x200 + 4 * 4].copy_from_slice(&3u32.to_le_bytes());
    assert_eq!(stream(&file, "Contents", usize::MAX), None);
}

fn work(run: impl FnOnce()) -> usize {
    WORK.with(|work| work.set(0));
    run();
    WORK.with(std::cell::Cell::get)
}

fn difat_loop(size: usize, looping: bool) -> Vec<u8> {
    let mut file = compound("Contents", &vec![0; size]);
    if looping {
        file[0x44..0x48].copy_from_slice(&3u32.to_le_bytes());
        let last = (3 + 1) * 512 + 508;
        file[last..last + 4].copy_from_slice(&3u32.to_le_bytes());
    }
    for index in 0..109 {
        file[0x4C + index * 4..0x50 + index * 4].copy_from_slice(&0u32.to_le_bytes());
    }
    file
}

fn read_work(file: &[u8]) -> usize {
    work(|| {
        let _ = stream(file, "Contents", usize::MAX);
    })
}

#[test]
fn a_difat_that_loops_costs_work_in_proportion_to_the_file() {
    let sectors = 12 * 1024 / 512;
    let small = read_work(&difat_loop(12 * 1024, true));
    assert!(small > read_work(&difat_loop(12 * 1024, false)));
    assert!(small >= sectors, "{small}");
    let large = read_work(&difat_loop(48 * 1024, true));
    assert!(large <= 5 * small, "{small} {large}");
}

#[test]
fn only_streams_of_the_root_storage_are_found() {
    let mut file = compound_streams(&[("WordDocument", b"main"), ("1Table", b"table")]);
    assert_eq!(stream(&file, "1Table", 16), Some(b"table".to_vec()));
    let right_sibling = 1024 + 128 + 0x48;
    file[right_sibling..right_sibling + 4].fill(0xFF);
    assert_eq!(stream(&file, "WordDocument", 16), Some(b"main".to_vec()));
    assert_eq!(stream(&file, "1Table", 16), None);
    assert_eq!(stream_size(&file, "WordDocument"), Some(4));
    assert_eq!(stream_size(&file, "1Table"), None);
}
