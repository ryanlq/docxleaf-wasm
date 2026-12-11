use super::*;
use crate::fixture::WordLevel;
use crate::fixture::WordList;
use crate::fixture::WordParagraph;
use crate::fixture::WordStyle;
use crate::fixture::compound_streams;
use crate::fixture::word_97;
use crate::fixture::word_97_with_lists;
use crate::fixture::word_file;
use crate::fixture::word_streams;

const IN_TABLE: [u8; 3] = [0x16, 0x24, 1];
const ROW_END: [u8; 6] = [0x16, 0x24, 1, 0x17, 0x24, 1];

fn body(text: &str) -> WordParagraph<'_> {
    WordParagraph {
        text,
        style: 0,
        sprms: &[],
        runs: &[],
    }
}

fn styled<'s>(text: &'s str, style: u16, sprms: &'s [u8]) -> WordParagraph<'s> {
    WordParagraph {
        text,
        style,
        sprms,
        runs: &[],
    }
}

fn styles() -> Vec<WordStyle<'static>> {
    vec![
        WordStyle {
            built_in: 0,
            name: "Normal",
            base: 0x0FFF,
            sprms: &[],
            character: &[],
        },
        WordStyle {
            built_in: 1,
            name: "heading 1",
            base: 0,
            sprms: &[],
            character: &[],
        },
        WordStyle {
            built_in: 0x0FFE,
            name: "Chapter",
            base: 1,
            sprms: &[],
            character: &[],
        },
        WordStyle {
            built_in: 0x0FFE,
            name: "Breaking",
            base: 0,
            sprms: &[0x07, 0x24, 1],
            character: &[],
        },
    ]
}

fn markdown(paragraphs: &[WordParagraph<'_>]) -> String {
    crate::to_markdown(&word_97(paragraphs, &styles(), &[])).unwrap()
}

fn table_definition(edges: &[i16], flags: &[u16]) -> Vec<u8> {
    let mut operand = vec![u8::try_from(edges.len() - 1).unwrap()];
    for edge in edges {
        operand.extend_from_slice(&edge.to_le_bytes());
    }
    for flag in flags {
        let mut cell = [0u8; 20];
        cell[..2].copy_from_slice(&flag.to_le_bytes());
        operand.extend_from_slice(&cell);
    }
    let mut sprm = vec![0x08, 0xD6];
    sprm.extend_from_slice(&u16::try_from(operand.len() + 1).unwrap().to_le_bytes());
    sprm.extend(operand);
    sprm
}

#[test]
fn paragraphs_and_headings_read_from_styles() {
    let text = markdown(&[
        styled("Title\r", 1, &[]),
        body("First paragraph.\r"),
        styled("Inherited\r", 2, &[]),
        styled("Outlined\r", 0, &[0x40, 0x26, 1]),
        body("Line\u{b}break\r"),
    ]);
    assert_eq!(
        text,
        "# Title\n\nFirst paragraph.\n\n# Inherited\n\n## Outlined\n\nLine\\\nbreak\n"
    );
}

#[test]
fn a_field_shows_its_result() {
    let text = markdown(&[body(
        "See \u{13} REF x \u{14}there\u{15}, \u{13} AUTHOR \u{15}.\r",
    )]);
    assert_eq!(text, "See there, .\n");
}

#[test]
fn page_fields_count_pages() {
    let text = markdown(&[body(
        "Page \u{13} PAGE \u{14}7\u{15} of \u{13} NUMPAGES \\* ROMAN \u{15}\u{13} PAGE \u{14}x\u{14}y\u{15}.\r",
    )]);
    assert_eq!(text, "Page 1 of I1.\n");
}

#[test]
fn control_characters_are_dropped() {
    let text = markdown(&[body("a\u{1}b\u{81}c\u{9f}d\te\r")]);
    assert_eq!(text, "abcd\te\n");
}

#[test]
fn an_unclosed_field_hides_nothing() {
    let text = markdown(&[
        body("Before \u{13} REF x \u{14}shown\r"),
        body("\u{13} AUTHOR \u{14}Ann\u{15} after\r"),
    ]);
    assert_eq!(text, "Before  REF x shown\n\nAnn after\n");
}

#[test]
fn many_sections_sharing_their_properties_stay_linear() {
    let count = |sections: usize| -> usize {
        let mut word = vec![0u8; sections * 3 + 2];
        word[..2].copy_from_slice(&u16::try_from(sections * 3).unwrap().to_le_bytes());
        for sprm in word[2..].as_chunks_mut::<3>().0 {
            sprm.copy_from_slice(&[0x09, 0x30, 0x02]);
        }
        let mut plc = Vec::new();
        for index in 0..=sections {
            plc.extend_from_slice(&u32::try_from(index).unwrap().to_le_bytes());
        }
        plc.extend(std::iter::repeat_n(0u8, sections * 12));
        let before = work();
        let read = sections::Sections::read(&word, &plc, (0, u32::try_from(plc.len()).unwrap()));
        assert_eq!(read.model(&[]).len(), sections);
        work() - before
    };
    let small = count(1000);
    let large = count(4000);
    assert!(large <= 5 * small, "{small} {large}");
}

fn huge(offset: u32) -> Vec<u8> {
    let mut sprms = vec![0x46, 0x66];
    sprms.extend_from_slice(&offset.to_le_bytes());
    sprms
}

#[test]
fn large_paragraph_properties_read_from_the_data_stream() {
    let mut data = vec![0u8; 6];
    data.extend_from_slice(&u16::try_from(ROW_END.len()).unwrap().to_le_bytes());
    data.extend_from_slice(&ROW_END);
    let row_end = huge(6);
    let paragraphs = [
        styled("a\u{7}", 0, &IN_TABLE),
        styled("b\u{7}", 0, &IN_TABLE),
        styled("\u{7}", 0, &row_end),
        styled("c\u{7}", 0, &IN_TABLE),
        styled("d\u{7}", 0, &IN_TABLE),
        styled("\u{7}", 0, &ROW_END),
    ];
    let file = with_pictures(&paragraphs, &data, None);
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "| a | b |\n| --- | --- |\n| c | d |\n"
    );
}

#[test]
fn large_paragraph_properties_cost_no_more_than_the_data_stream() {
    let count = |paragraphs: usize| -> (usize, usize) {
        let data: Vec<u8> = IN_TABLE.repeat(paragraphs * 10);
        let pointers: Vec<Vec<u8>> = (0..paragraphs)
            .map(|offset| huge(u32::try_from(offset).unwrap()))
            .collect();
        let shown: Vec<WordParagraph<'_>> = pointers
            .iter()
            .map(|sprms| styled("x\r", 0, sprms))
            .collect();
        let file = with_pictures(&shown, &data, None);
        let before = work();
        let document = read(&file, &Limits::default(), false).unwrap();
        let _ = crate::markdown::render(&document, crate::options::RenderFlags::default());
        (work() - before, file.len())
    };
    for paragraphs in [200, 800] {
        let (work, size) = count(paragraphs);
        assert!(work <= 2 * size, "{paragraphs} {work} {size}");
    }
}

#[test]
fn cells_and_rows_make_a_table() {
    let text = markdown(&[
        body("Before\r"),
        styled("a\u{7}", 0, &IN_TABLE),
        styled("b\u{7}", 0, &IN_TABLE),
        styled("\u{7}", 0, &ROW_END),
        styled("c\u{7}", 0, &IN_TABLE),
        styled("d\u{7}", 0, &IN_TABLE),
        styled("\u{7}", 0, &ROW_END),
        body("After\r"),
    ]);
    assert_eq!(
        text,
        "Before\n\n| a | b |\n| --- | --- |\n| c | d |\n\nAfter\n"
    );
}

#[test]
fn merged_cells_follow_the_row_definition() {
    let mut first = ROW_END.to_vec();
    first.extend(table_definition(
        &[0, 100, 200, 300],
        &[0x0060, 0x0002, 0x0001],
    ));
    let mut second = ROW_END.to_vec();
    second.extend(table_definition(&[0, 100, 200, 300], &[0x0020, 0, 0]));
    let text = markdown(&[
        styled("tall\u{7}", 0, &IN_TABLE),
        styled("wide\u{7}", 0, &IN_TABLE),
        styled("\u{7}", 0, &IN_TABLE),
        styled("\u{7}", 0, &first),
        styled("\u{7}", 0, &IN_TABLE),
        styled("x\u{7}", 0, &IN_TABLE),
        styled("y\u{7}", 0, &IN_TABLE),
        styled("\u{7}", 0, &second),
    ]);
    assert_eq!(
        text,
        "| tall | wide |  |\n| --- | --- | --- |\n| tall | x | y |\n"
    );
}

#[test]
fn a_nested_table_stays_inside_its_cell() {
    let inner = [0x16, 0x24, 1, 0x49, 0x66, 2, 0, 0, 0, 0x4B, 0x24, 1];
    let inner_end = [
        0x16, 0x24, 1, 0x49, 0x66, 2, 0, 0, 0, 0x4B, 0x24, 1, 0x4C, 0x24, 1,
    ];
    let text = markdown(&[
        styled("outer\u{7}", 0, &IN_TABLE),
        styled("1\r", 0, &inner),
        styled("2\r", 0, &inner),
        styled("\r", 0, &inner_end),
        styled("\u{7}", 0, &IN_TABLE),
        styled("\u{7}", 0, &ROW_END),
    ]);
    assert_eq!(
        text,
        "| outer | <table><tr><th>1</th><th>2</th></tr></table> |\n| --- | --- |\n"
    );
}

#[test]
fn page_and_section_breaks_start_pages() {
    let file = word_97(
        &[
            body("One\r"),
            body("Two\u{c}Three\r"),
            styled("Four\r", 3, &[]),
            body("Five\u{c}"),
            body("Six\r"),
        ],
        &styles(),
        &[(24, &[]), (28, &[0x09, 0x30, 2])],
    );
    let text = crate::to_markdown(&file).unwrap();
    assert_eq!(
        text,
        "<!-- page 1 -->\n\nOne\n\nTwo\n\n<!-- page 2 -->\n\nThree\n\n<!-- page 3 -->\n\nFour\n\nFive\n\n<!-- page 4 -->\n\nSix\n"
    );
}

#[test]
fn old_encrypted_and_damaged_files_are_refused() {
    let (word, table) = word_streams(&[body("x\r")], &styles(), &[]);
    let mut old = word.clone();
    old[2..4].copy_from_slice(&0x0021u16.to_le_bytes());
    let error = crate::to_markdown(&word_file(&old, &table)).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::CompoundFile);
    assert!(error.to_string().contains("older than Word 6"), "{error}");
    let mut locked = word.clone();
    locked[0x0A..0x0C].copy_from_slice(&0x0300u16.to_le_bytes());
    let error = crate::to_markdown(&word_file(&locked, &table)).unwrap_err();
    assert!(error.to_string().contains("password"), "{error}");
    let error = crate::to_markdown(&word_file(&word[..100], &table)).unwrap_err();
    assert!(error.to_string().contains("damaged"), "{error}");
    let error = crate::to_markdown(&compound_streams(&[("WordDocument", &word)])).unwrap_err();
    assert!(error.to_string().contains("damaged"), "{error}");
}

fn count(paragraphs: &[WordParagraph<'_>]) -> usize {
    count_with(paragraphs)
}

fn count_with(paragraphs: &[WordParagraph<'_>]) -> usize {
    let file = word_97(paragraphs, &styles(), &[]);
    let before = work();
    let document = read(&file, &Limits::default(), false).unwrap();
    let _ = crate::markdown::render(&document, crate::options::RenderFlags::default());
    work() - before
}

fn assert_linear(build: impl Fn(usize) -> String, sprms: &[u8]) {
    let small_text = build(500);
    let large_text = build(2000);
    let small = count(&[styled(&small_text, 0, sprms)]);
    let large = count(&[styled(&large_text, 0, sprms)]);
    assert!(large <= 5 * small + 1000, "{small} {large}");
}

#[test]
fn unclosed_fields_stay_linear() {
    assert_linear(|count| format!("{}x\r", "\u{13}".repeat(count)), &[]);
    assert_linear(|count| format!("{}x\r", "\u{13}\u{14}".repeat(count)), &[]);
}

#[test]
fn deep_tables_stay_linear() {
    let deep = [0x16, 0x24, 1, 0x49, 0x66, 0xFF, 0xFF, 0xFF, 0x7F];
    assert_linear(|count| "x\r\u{7}".repeat(count), &deep);
    let paragraphs = |count: usize| -> usize {
        let marks: Vec<WordParagraph<'_>> = (0..count)
            .map(|index| {
                if index % 2 == 0 {
                    styled("x\r", 0, &deep)
                } else {
                    body("y\r")
                }
            })
            .collect();
        super::tests::count(&marks)
    };
    let small = paragraphs(200);
    let large = paragraphs(800);
    assert!(large <= 5 * small + 1000, "{small} {large}");
}

#[test]
fn text_pieces_cannot_repeat_past_the_stream() {
    let (mut word, mut table) = word_streams(&[body("abcdefgh\r")], &styles(), &[]);
    let pieces = 4000u32;
    let mut clx = vec![2u8];
    clx.extend_from_slice(&(4 + pieces * 12).to_le_bytes());
    for index in 0..=pieces {
        clx.extend_from_slice(&(index * 9).to_le_bytes());
    }
    for _ in 0..pieces {
        clx.extend_from_slice(&[0, 0]);
        clx.extend_from_slice(&1024u32.to_le_bytes());
        clx.extend_from_slice(&[0, 0]);
    }
    let at = u32::try_from(table.len()).unwrap();
    let length = u32::try_from(clx.len()).unwrap();
    table.extend(clx);
    word[154 + 66 * 4..154 + 67 * 4].copy_from_slice(&at.to_le_bytes());
    word[154 + 67 * 4..154 + 68 * 4].copy_from_slice(&length.to_le_bytes());
    word[64 + 12..64 + 16].copy_from_slice(&u32::MAX.to_le_bytes());
    let text = crate::to_markdown(&word_file(&word, &table)).unwrap();
    assert!(text.len() <= 2 * word.len(), "{}", text.len());
}

#[test]
fn a_style_loop_ends() {
    let looped = vec![
        WordStyle {
            built_in: 0x0FFE,
            name: "A",
            base: 1,
            sprms: &[],
            character: &[],
        },
        WordStyle {
            built_in: 0x0FFE,
            name: "B",
            base: 0,
            sprms: &[],
            character: &[],
        },
    ];
    let file = word_97(&[body("x\r")], &looped, &[]);
    assert_eq!(crate::to_markdown(&file).unwrap(), "x\n");
}

#[test]
fn a_stream_past_the_limits_is_refused() {
    let file = word_97(&[body("x\r")], &styles(), &[]);
    let part = Limits {
        max_part_bytes: 1000,
        ..Limits::default()
    };
    let error = read(&file, &part, false).err().unwrap();
    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
    let total = Limits {
        max_total_bytes: 2100,
        ..Limits::default()
    };
    let error = read(&file, &total, false).err().unwrap();
    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
    assert!(read(&file, &Limits::default(), false).is_ok());
}

fn listed<'s>(text: &'s str, sprms: &'s [u8]) -> WordParagraph<'s> {
    styled(text, 0, sprms)
}

#[test]
fn lists_show_their_labels_and_nest_by_level() {
    let numbers = [
        WordLevel {
            format: 0,
            start: 1,
            text: "\u{0}.",
            indent: 720,
        },
        WordLevel {
            format: 4,
            start: 1,
            text: "\u{0}.\u{1})",
            indent: 1440,
        },
    ];
    let bullets = [WordLevel {
        format: 0x17,
        start: 1,
        text: "\u{f0b7}",
        indent: 720,
    }];
    let lists = [
        WordList {
            id: 7,
            levels: &numbers,
            starts: &[],
        },
        WordList {
            id: 9,
            levels: &bullets,
            starts: &[],
        },
        WordList {
            id: 7,
            levels: &numbers,
            starts: &[(0, 5)],
        },
    ];
    let first = [0x0B, 0x46, 1, 0, 0x0A, 0x26, 0];
    let nested = [0x0B, 0x46, 1, 0, 0x0A, 0x26, 1];
    let bullet = [0x0B, 0x46, 2, 0];
    let restarted = [0x0B, 0x46, 3, 0, 0x0A, 0x26, 0];
    let negative = [0x0B, 0x46, 0xFE, 0xFF, 0x0A, 0x26, 0];
    let skipped = [0x0B, 0x46, 1, 0, 0x0A, 0x26, 0x0C];
    let paragraphs = [
        listed("One\r", &first),
        listed("Inner\r", &nested),
        listed("Two\r", &first),
        body("Between\r"),
        listed("Dot\r", &bullet),
        listed("Five\r", &restarted),
        listed("Again\r", &negative),
        listed("Plain\r", &skipped),
    ];
    let file = word_97_with_lists(&paragraphs, &styles(), &[], &lists);
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "1. One\n   - 1.a) Inner\n2. Two\n\nBetween\n\n- Dot\n5. Five\n- Again\n\nPlain\n"
    );
}

#[test]
fn control_characters_in_a_label_are_dropped() {
    let levels = [WordLevel {
        format: 0,
        start: 1,
        text: "\u{0}\u{e}\u{1f}.",
        indent: 720,
    }];
    let lists = [WordList {
        id: 7,
        levels: &levels,
        starts: &[],
    }];
    let paragraphs = [listed("One\r", &[0x0B, 0x46, 1, 0, 0x0A, 0x26, 0])];
    let file = word_97_with_lists(&paragraphs, &styles(), &[], &lists);
    assert_eq!(crate::to_markdown(&file).unwrap(), "1. One\n");
}

#[test]
fn a_style_applied_after_a_tracked_change_clears_the_old_list() {
    let levels = [WordLevel {
        format: 0,
        start: 1,
        text: "\u{0}.",
        indent: 720,
    }];
    let lists = [WordList {
        id: 7,
        levels: &levels,
        starts: &[],
    }];
    let tracked = [
        0x0A, 0x26, 0, 0x0B, 0x46, 1, 0, 0x64, 0x26, 1, 0x00, 0x46, 0, 0,
    ];
    let paragraphs = [
        listed("One\r", &[0x0B, 0x46, 1, 0, 0x0A, 0x26, 0]),
        listed("Plain now\r", &tracked),
    ];
    let file = word_97_with_lists(&paragraphs, &styles(), &[], &lists);
    assert_eq!(crate::to_markdown(&file).unwrap(), "1. One\n\nPlain now\n");
}

const BOLD: [u8; 3] = [0x35, 0x08, 1];

fn formatted<'s>(text: &'s str, style: u16, runs: &'s [(usize, &'s [u8])]) -> WordParagraph<'s> {
    WordParagraph {
        text,
        style,
        sprms: &[],
        runs,
    }
}

#[test]
fn runs_show_their_formatting() {
    let runs: [(usize, &[u8]); 12] = [
        (0, &BOLD),
        (4, &[]),
        (5, &[0x36, 0x08, 1]),
        (11, &[]),
        (12, &[0x3C, 0x08, 1]),
        (19, &[0x00, 0x08, 1]),
        (27, &[0x3B, 0x08, 1]),
        (31, &[]),
        (32, &[0x48, 0x2A, 1]),
        (35, &[]),
        (36, &[0x3E, 0x2A, 1, 0x37, 0x08, 1]),
        (41, &[]),
    ];
    let text = markdown(&[formatted(
        "Bold italic hidden deleted caps sup under\r",
        0,
        &runs,
    )]);
    assert_eq!(
        text,
        "**Bold** *italic* CAPS <sup>sup</sup> ~~<u>under</u>~~\n"
    );
}

fn formatting_styles() -> Vec<WordStyle<'static>> {
    let mut styles = styles();
    styles[1].character = &BOLD;
    styles.push(WordStyle {
        built_in: 0x0FFE,
        name: "Strong body",
        base: 0,
        sprms: &[],
        character: &BOLD,
    });
    for (name, character) in [("Strong", &FLIP_BOLD), ("Loud", &BOLD)] {
        styles.push(WordStyle {
            built_in: 0x0FFE,
            name,
            base: 0x0FFF,
            sprms: &[],
            character,
        });
    }
    styles
}

const FLIP_BOLD: [u8; 3] = [0x35, 0x08, 0x81];

#[test]
fn character_styles_toggle_against_the_paragraph_style() {
    let strong: &[u8] = &[0x30, 0x4A, 5, 0];
    let loud: &[u8] = &[0x30, 0x4A, 6, 0];
    let mixed: [(usize, &[u8]); 4] = [(0, &[]), (2, strong), (8, &[]), (9, loud)];
    let plain: [(usize, &[u8]); 2] = [(0, strong), (6, &[])];
    let paragraphs = [
        formatted("A strong loud\r", 4, &mixed),
        formatted("Strong here\r", 0, &plain),
    ];
    let file = word_97(&paragraphs, &formatting_styles(), &[]);
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "**A** strong **loud**\n\n**Strong** here\n"
    );
}

#[test]
fn toggles_follow_the_paragraph_style() {
    let runs: [(usize, &[u8]); 3] = [(0, &[]), (5, &[0x35, 0x08, 0x81]), (9, &[0x35, 0x08, 0x80])];
    let paragraphs = [
        formatted("Head line\r", 1, &[]),
        formatted("Bold flip same\r", 4, &runs),
        formatted("Plain\r", 0, &[]),
    ];
    let file = word_97(&paragraphs, &formatting_styles(), &[]);
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "# Head line\n\n**Bold** flip **same**\n\nPlain\n"
    );
}

#[test]
fn a_heading_drops_its_style_emphasis_before_direct_toggles() {
    let mut styles = formatting_styles();
    styles[1].character = &[0x35, 0x08, 1, 0x3E, 0x2A, 1];
    let runs: [(usize, &[u8]); 3] = [(0, &[]), (5, &FLIP_BOLD), (10, &BOLD)];
    let file = word_97(&[formatted("Head flip on\r", 1, &runs)], &styles, &[]);
    // A heading reads as emphasized through its hashes, so bold inside it is not written.
    assert_eq!(crate::to_markdown(&file).unwrap(), "# Head flip on\n");
}

#[test]
fn headings_past_level_six_read_as_level_six() {
    let text = markdown(&[
        styled("Deep\r", 0, &[0x40, 0x26, 8]),
        styled("Body\r", 0, &[0x40, 0x26, 9]),
    ]);
    assert_eq!(text, "###### Deep\n\nBody\n");
}

#[test]
fn many_runs_stay_linear() {
    let runs = |count: usize| -> usize {
        let text = "ab".repeat(count) + "\r";
        let runs: Vec<(usize, &[u8])> = (0..count)
            .map(|index| (index * 2, if index % 2 == 0 { &BOLD[..] } else { &[] }))
            .collect();
        count_with(&[formatted(&text, 0, &runs)])
    };
    let small = runs(500);
    let large = runs(2000);
    assert!(large <= 5 * small + 1000, "{small} {large}");
}

fn with_notes(main: &str, footnotes: &[&str], endnotes: &[&str]) -> Vec<u8> {
    with_stories(&Stories {
        main,
        footnotes,
        endnotes,
        ..Stories::default()
    })
}

#[derive(Default)]
struct Stories<'s> {
    main: &'s str,
    footnotes: &'s [&'s str],
    endnotes: &'s [&'s str],
    comments: &'s [(u16, &'s str)],
    headers: &'s [&'s str],
    boxes: &'s [&'s str],
    header_boxes: &'s [&'s str],
    sections: &'s [(u32, &'s [u8])],
}

fn with_stories(stories: &Stories<'_>) -> Vec<u8> {
    let (word, table) = story_streams(stories);
    word_file(&word, &table)
}

fn story_streams(stories: &Stories<'_>) -> (Vec<u8>, Vec<u8>) {
    let Stories {
        main,
        footnotes,
        endnotes,
        comments,
        headers,
        boxes,
        header_boxes,
        sections,
    } = *stories;
    let comment_texts: Vec<&str> = comments.iter().map(|(_, text)| *text).collect();
    let mut header_texts: Vec<&str> = headers.to_vec();
    if !headers.is_empty() {
        header_texts.push("\r");
    }
    let mut box_texts: Vec<&str> = boxes.to_vec();
    if !boxes.is_empty() {
        box_texts.push("\r");
    }
    let mut header_box_texts: Vec<&str> = header_boxes.to_vec();
    if !header_boxes.is_empty() {
        header_box_texts.push("\r");
    }
    let mut paragraphs = vec![body(main)];
    paragraphs.extend(
        footnotes
            .iter()
            .chain(&header_texts)
            .chain(&comment_texts)
            .chain(endnotes)
            .chain(&box_texts)
            .chain(&header_box_texts)
            .map(|text| body(text)),
    );
    paragraphs.push(body("\r"));
    let (mut word, mut table) = word_streams(&paragraphs, &styles(), sections);
    let length = |text: &str| u32::try_from(text.encode_utf16().count()).unwrap();
    let total = |texts: &[&str]| texts.iter().map(|text| length(text)).sum::<u32>();
    let lengths = [
        (3, length(main)),
        (4, total(footnotes)),
        (5, total(&header_texts)),
        (9, total(&box_texts)),
        (10, total(&header_box_texts)),
        (7, total(&comment_texts)),
        (8, total(endnotes)),
    ];
    for (index, value) in lengths {
        word[64 + index * 4..68 + index * 4].copy_from_slice(&value.to_le_bytes());
    }
    let mut point = |slot: usize, data: Vec<u8>| {
        let at = u32::try_from(table.len()).unwrap();
        let size = u32::try_from(data.len()).unwrap();
        word[154 + slot * 4..158 + slot * 4].copy_from_slice(&at.to_le_bytes());
        word[158 + slot * 4..162 + slot * 4].copy_from_slice(&size.to_le_bytes());
        table.extend(data);
    };
    let marks = |mark: u16| -> Vec<u32> {
        main.encode_utf16()
            .enumerate()
            .filter(|(_, unit)| *unit == mark)
            .map(|(cp, _)| u32::try_from(cp).unwrap())
            .collect()
    };
    let note_marks = marks(2);
    let (foot_marks, end_marks) = note_marks.split_at(footnotes.len());
    let comment_marks = marks(5);
    let mut entries = Vec::new();
    for (author, _) in comments {
        let mut entry = [0u8; 30];
        entry[20..22].copy_from_slice(&author.to_le_bytes());
        entries.push(entry.to_vec());
    }
    let stories = [
        (
            4,
            6,
            foot_marks,
            footnotes,
            vec![vec![1, 0]; footnotes.len()],
        ),
        (
            92,
            94,
            end_marks,
            endnotes,
            vec![vec![1, 0]; endnotes.len()],
        ),
        (8, 10, &comment_marks[..], &comment_texts[..], entries),
    ];
    for (references, texts, marks, notes, entries) in stories {
        if notes.is_empty() {
            continue;
        }
        let mut plc = Vec::new();
        for mark in marks {
            plc.extend_from_slice(&mark.to_le_bytes());
        }
        plc.extend_from_slice(&length(main).to_le_bytes());
        plc.extend(entries.into_iter().flatten());
        point(references, plc);
        let mut starts = vec![0u32];
        for note in notes {
            starts.push(starts.last().unwrap() + length(note));
        }
        starts.push(starts.last().unwrap() + 1);
        point(
            texts,
            starts.iter().flat_map(|cp| cp.to_le_bytes()).collect(),
        );
    }
    if !headers.is_empty() {
        let mut starts = vec![0u32];
        for header in headers {
            starts.push(starts.last().unwrap() + length(header));
        }
        starts.push(starts.last().unwrap() + 1);
        point(22, starts.iter().flat_map(|cp| cp.to_le_bytes()).collect());
    }
    let long = "a".repeat(4000);
    let mut owners = Vec::new();
    for name in ["Ann", "Bo", &long, "B\u{e}o\u{1f}"] {
        owners.extend_from_slice(&u16::try_from(name.len()).unwrap().to_le_bytes());
        owners.extend(name.encode_utf16().flat_map(u16::to_le_bytes));
    }
    point(72, owners);
    (word, table)
}

#[test]
fn notes_follow_their_references() {
    let file = with_notes(
        "Text\u{2} more\u{2}.\r",
        &["\u{2} Foot note\r"],
        &["\u{2} End note\r"],
    );
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "Text[^1] more[^2].\n\n[^1]: Foot note\n[^2]: End note\n"
    );
}

#[test]
fn a_hidden_reference_leaves_its_note_out() {
    let file = with_notes(
        "A\u{13}\u{2}\u{14}B\u{15}\u{2}\r",
        &["\u{2} First\r", "\u{2} Second\r"],
        &[],
    );
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "AB[^1]\n\n[^1]: Second\n"
    );
}

#[test]
fn many_notes_stay_linear() {
    let work_for = |count: usize| -> usize {
        let main = "x\u{2}".repeat(count) + "\r";
        let notes = vec!["\u{2} n\r"; count];
        let file = with_notes(&main, &notes, &[]);
        let before = work();
        let document = read(&file, &Limits::default(), false).unwrap();
        assert_eq!(document.notes.len(), count);
        let _ = crate::markdown::render(&document, crate::options::RenderFlags::default());
        work() - before
    };
    let small = work_for(200);
    let large = work_for(800);
    assert!(large <= 5 * small + 1000, "{small} {large}");
}

#[test]
fn note_ranges_that_go_back_build_no_text_twice() {
    let count = 400;
    let main = "x\u{2}".repeat(count) + "\r";
    let long = format!("\u{2} {}\r", "long words ".repeat(count));
    let mut notes = vec!["\u{2} n\r"; count];
    notes[0] = &long;
    let mut file = with_notes(&main, &notes, &[]);
    let length = |text: &str| u32::try_from(text.encode_utf16().count()).unwrap();
    let mut starts = vec![0u32];
    for note in &notes {
        starts.push(starts.last().unwrap() + length(note));
    }
    starts.push(starts.last().unwrap() + 1);
    let total = starts[count];
    let honest: Vec<u8> = starts.iter().flat_map(|cp| cp.to_le_bytes()).collect();
    let hostile: Vec<u8> = (0..starts.len())
        .map(|index| if index % 2 == 0 { 0 } else { total })
        .flat_map(u32::to_le_bytes)
        .collect();
    let at = file
        .windows(honest.len())
        .position(|window| window == honest.as_slice())
        .unwrap();
    file[at..at + honest.len()].copy_from_slice(&hostile);
    let output = crate::to_markdown(&file).unwrap().len();
    assert!(output <= 2 * file.len(), "{output} {}", file.len());
}

#[test]
fn comments_show_beside_their_text_with_their_authors() {
    let file = with_stories(&Stories {
        main: "One\u{5} two\u{2} three\u{5}\r",
        footnotes: &["\u{2} Note\r"],
        comments: &[(1, "\u{5} Second\r"), (7, "\u{5}Unknown\r")],
        ..Stories::default()
    });
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "One[^c1] two[^1] three[^c2]\n\n[^1]: Note\n[^c1]: **Bo**: Second\n[^c2]: Unknown\n"
    );
}

#[test]
fn one_long_author_is_not_repeated_past_the_file() {
    let main = "x\u{5}".repeat(2000) + "\r";
    let comments = vec![(2, "\u{5}c\r"); 2000];
    let file = with_stories(&Stories {
        main: &main,
        comments: &comments,
        ..Stories::default()
    });
    let text = crate::to_markdown(&file).unwrap();
    assert!(
        text.len() <= 2 * file.len(),
        "{} {}",
        text.len(),
        file.len()
    );
}

#[test]
fn control_characters_in_an_author_are_dropped() {
    let file = with_stories(&Stories {
        main: "One\u{5}\r",
        comments: &[(3, "\u{5} Text\r")],
        ..Stories::default()
    });
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "One[^c1]\n\n[^c1]: **Bo**: Text\n"
    );
}

#[test]
fn headers_and_footers_show_on_their_pages() {
    let mut headers = vec![""; 6];
    headers.extend([
        "",
        "Odd head\r",
        "",
        "Page \u{13} PAGE \u{14}9\u{15}\r",
        "First\r",
        "",
    ]);
    let title_page: &[u8] = &[0x0A, 0x30, 1];
    let file = with_stories(&Stories {
        main: "One\u{c}Two\r",
        headers: &headers,
        sections: &[(8, title_page)],
        ..Stories::default()
    });
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "<!-- page 1 -->\n\n<!-- header -->\n\nFirst\n\n<!-- /header -->\n\nOne\n\n\
         <!-- page 2 -->\n\n<!-- header -->\n\nOdd head\n\n<!-- /header -->\n\nTwo\n\n\
         <!-- footer -->\n\nPage 2\n\n<!-- /footer -->\n"
    );
}

#[test]
fn overlapping_header_stories_are_built_once() {
    let header = "h".repeat(500) + "\r";
    let mut headers = vec![""; 6];
    headers.extend(["", header.as_str()]);
    let sections: Vec<(u32, &[u8])> = (1..=1000).map(|end| (end, &[][..])).collect();
    let main = "x".repeat(999) + "\r";
    let (mut word, mut table) = story_streams(&Stories {
        main: &main,
        headers: &headers,
        sections: &sections,
        ..Stories::default()
    });
    let end = u32::try_from(header.len()).unwrap();
    let mut plc: Vec<u8> = Vec::new();
    for index in 0..6 + 6 * 1000 + 2 {
        let cp = if index >= 7 && index % 2 == 1 { end } else { 0 };
        plc.extend_from_slice(&u32::to_le_bytes(cp));
    }
    let at = u32::try_from(table.len()).unwrap();
    let size = u32::try_from(plc.len()).unwrap();
    table.extend(plc);
    word[154 + 22 * 4..158 + 22 * 4].copy_from_slice(&at.to_le_bytes());
    word[158 + 22 * 4..162 + 22 * 4].copy_from_slice(&size.to_le_bytes());
    let document = read(&word_file(&word, &table), &Limits::default(), false).unwrap();
    assert_eq!(document.running.len(), 1);
    assert_eq!(document.sections.len(), 1000);
}

fn point_at(word: &mut [u8], table: &mut Vec<u8>, slot: usize, data: &[u8]) {
    let at = u32::try_from(table.len()).unwrap();
    let size = u32::try_from(data.len()).unwrap();
    word[154 + slot * 4..158 + slot * 4].copy_from_slice(&at.to_le_bytes());
    word[158 + slot * 4..162 + slot * 4].copy_from_slice(&size.to_le_bytes());
    table.extend_from_slice(data);
}

fn with_bookmarks(paragraphs: &[WordParagraph<'_>], bookmarks: &[(u32, &str)]) -> Vec<u8> {
    let (mut word, mut table) = word_streams(paragraphs, &styles(), &[]);
    let mut names = vec![0xFF, 0xFF];
    names.extend_from_slice(&u16::try_from(bookmarks.len()).unwrap().to_le_bytes());
    names.extend_from_slice(&[0, 0]);
    let mut starts = Vec::new();
    for (cp, name) in bookmarks {
        names.extend_from_slice(
            &u16::try_from(name.encode_utf16().count())
                .unwrap()
                .to_le_bytes(),
        );
        names.extend(name.encode_utf16().flat_map(u16::to_le_bytes));
        starts.extend_from_slice(&cp.to_le_bytes());
    }
    starts.extend_from_slice(&u32::MAX.to_le_bytes());
    starts.extend(std::iter::repeat_n([0u8; 4], bookmarks.len()).flatten());
    point_at(&mut word, &mut table, 42, &names);
    point_at(&mut word, &mut table, 44, &starts);
    word_file(&word, &table)
}

#[test]
fn link_fields_become_links_to_urls_and_bookmarks() {
    let paragraphs = [
        body("See \u{13} HYPERLINK \"https://example.com/\" \u{14}the site\u{15} now.\r"),
        body(
            "\u{13} HYPERLINK \\l \"Target\" \u{14}Part one\t\u{13} PAGEREF Target \\h \u{14}3\u{15}\u{15}\r",
        ),
        body(
            "Go to \u{13} REF Target \\h \u{14}there\u{15} and \u{13} REF Gone \\h \u{14}away\u{15}.\r",
        ),
        body(
            "\u{13} HYPERLINK \"https://e.com/\" \u{14}split\rlink\u{15} \u{13} HYPERLINK \"\u{e}\" \u{14}odd\u{15}\r",
        ),
        body("Target text\r"),
    ];
    let target = u32::try_from(
        paragraphs[..4]
            .iter()
            .map(|paragraph| paragraph.text.encode_utf16().count())
            .sum::<usize>(),
    )
    .unwrap();
    let file = with_bookmarks(
        &paragraphs,
        &[(target, "Target"), (0, "Unused"), (2, "bad name")],
    );
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "See [the site](https://example.com/) now.\n\n\
         [Part one](#Target)\n\n\
         Go to [there](#Target) and away.\n\n\
         split\n\nlink odd\n\n\
         <a id=\"Target\"></a>Target text\n"
    );
}

#[test]
fn nested_link_fields_stay_linear() {
    let open = "\u{13} HYPERLINK \"https://e.com/\" \u{14}";
    assert_linear(
        |count| format!("{}x{}\r", open.repeat(count), "\u{15}".repeat(count)),
        &[],
    );
    let text = markdown(&[body(&format!(
        "{}x{}\r",
        open.repeat(3),
        "\u{15}".repeat(3)
    ))]);
    assert_eq!(text, "[x](https://e.com/)\n");
}

fn record(version: u16, kind: u16, body: &[u8]) -> Vec<u8> {
    let mut bytes = version.to_le_bytes().to_vec();
    bytes.extend_from_slice(&kind.to_le_bytes());
    bytes.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
    bytes.extend_from_slice(body);
    bytes
}

fn shape(id: u32) -> Vec<u8> {
    let mut fsp = id.to_le_bytes().to_vec();
    fsp.extend_from_slice(&[0; 4]);
    record(0x0F, 0xF004, &record(0x02, 0xF00A, &fsp))
}

struct Shapes<'s> {
    texts: usize,
    anchors_at: usize,
    boxes: &'s [(u32, &'s str)],
    anchors: &'s [(u32, u32)],
}

fn place_shapes(word: &mut [u8], table: &mut Vec<u8>, shapes: &Shapes<'_>) {
    let mut plc = Vec::new();
    let mut cp = 0u32;
    for (_, text) in shapes.boxes {
        plc.extend_from_slice(&cp.to_le_bytes());
        cp += u32::try_from(text.encode_utf16().count()).unwrap();
    }
    plc.extend_from_slice(&cp.to_le_bytes());
    plc.extend_from_slice(&(cp + 1).to_le_bytes());
    for (lid, _) in shapes.boxes {
        let mut entry = [0u8; 22];
        entry[14..18].copy_from_slice(&lid.to_le_bytes());
        plc.extend_from_slice(&entry);
    }
    let mut last = [0u8; 22];
    last[8] = 1;
    plc.extend_from_slice(&last);
    point_at(word, table, shapes.texts, &plc);
    let mut spa = Vec::new();
    for (cp, _) in shapes.anchors {
        spa.extend_from_slice(&cp.to_le_bytes());
    }
    spa.extend_from_slice(&u32::MAX.to_le_bytes());
    for (_, id) in shapes.anchors {
        let mut entry = [0u8; 26];
        entry[..4].copy_from_slice(&id.to_le_bytes());
        spa.extend_from_slice(&entry);
    }
    point_at(word, table, shapes.anchors_at, &spa);
}

fn place_drawing(word: &mut [u8], table: &mut Vec<u8>, mut children: Vec<u8>, groups: &[&[u32]]) {
    for group in groups {
        let members: Vec<u8> = group.iter().flat_map(|id| shape(*id)).collect();
        children.extend(record(0x0F, 0xF003, &members));
    }
    let mut drawings = record(0x0F, 0xF000, &[]);
    drawings.push(0);
    drawings.extend(record(0x0F, 0xF002, &record(0x0F, 0xF003, &children)));
    point_at(word, table, 100, &drawings);
}

fn with_text_boxes(
    main: &str,
    boxes: &[(u32, &str)],
    anchors: &[(u32, u32)],
    groups: &[&[u32]],
) -> Vec<u8> {
    let texts: Vec<&str> = boxes.iter().map(|(_, text)| *text).collect();
    let (mut word, mut table) = story_streams(&Stories {
        main,
        boxes: &texts,
        ..Stories::default()
    });
    let shapes = Shapes {
        texts: 112,
        anchors_at: 80,
        boxes,
        anchors,
    };
    place_shapes(&mut word, &mut table, &shapes);
    place_drawing(&mut word, &mut table, shape(1024), groups);
    word_file(&word, &table)
}

#[test]
fn text_boxes_follow_the_paragraph_of_their_shape() {
    let file = with_text_boxes(
        "Before\u{8}after\r\u{8}Grouped\rLast\r",
        &[
            (2001, "In a group\r"),
            (1025, "Boxed\r"),
            (9999, "Unanchored\r"),
        ],
        &[(6, 1025), (13, 2000), (14, 1025)],
        &[&[2000, 2001]],
    );
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "Beforeafter\n\nBoxed\n\nGrouped\n\nIn a group\n\nLast\n\nUnanchored\n"
    );
}

#[test]
fn many_shape_anchors_stay_linear() {
    let work_for = |count: usize| -> usize {
        let main = "\u{8}".repeat(count) + "\r";
        let anchors: Vec<(u32, u32)> = (0..count)
            .map(|index| (u32::try_from(index).unwrap(), 1025))
            .collect();
        let groups: Vec<u32> = (0..u32::try_from(count).unwrap())
            .map(|id| 3000 + id)
            .collect();
        let file = with_text_boxes(&main, &[(1025, "Box\r")], &anchors, &[&groups]);
        let before = work();
        let document = read(&file, &Limits::default(), false).unwrap();
        let _ = crate::markdown::render(&document, crate::options::RenderFlags::default());
        work() - before
    };
    let small = work_for(500);
    let large = work_for(2000);
    assert!(large <= 5 * small + 1000, "{small} {large}");
}

#[test]
fn text_box_ranges_that_go_back_share_no_text() {
    let count = 400u32;
    let long = "long words ".repeat(400) + "\r";
    let mut boxes: Vec<(u32, &str)> = (0..count).map(|index| (1025 + index, "b\r")).collect();
    boxes[0].1 = &long;
    let anchors: Vec<(u32, u32)> = (0..count).map(|index| (index, 1025 + index)).collect();
    let main = "\u{8}".repeat(400) + "\r";
    let mut file = with_text_boxes(&main, &boxes, &anchors, &[]);
    let length = |text: &str| u32::try_from(text.encode_utf16().count()).unwrap();
    let mut starts = vec![0u32];
    for (_, text) in &boxes {
        starts.push(starts.last().unwrap() + length(text));
    }
    starts.push(starts.last().unwrap() + 1);
    let total = starts[boxes.len()];
    let honest: Vec<u8> = starts.iter().flat_map(|cp| cp.to_le_bytes()).collect();
    let hostile: Vec<u8> = (0..starts.len())
        .map(|index| if index % 2 == 0 { 0 } else { total })
        .flat_map(u32::to_le_bytes)
        .collect();
    let at = file
        .windows(honest.len())
        .position(|window| window == honest.as_slice())
        .unwrap();
    file[at..at + honest.len()].copy_from_slice(&hostile);
    let output = crate::to_markdown(&file).unwrap().len();
    assert!(output <= 2 * file.len(), "{output} {}", file.len());
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nfake";

fn blip_entry(blip: &[u8]) -> Vec<u8> {
    let mut entry = vec![0u8; 36];
    entry[20..24].copy_from_slice(&u32::try_from(blip.len()).unwrap().to_le_bytes());
    entry.extend_from_slice(blip);
    record(0x0062, 0xF007, &entry)
}

fn described_shape(id: u32, picture: Option<u32>, alt: &str) -> Vec<u8> {
    let mut fsp = id.to_le_bytes().to_vec();
    fsp.extend_from_slice(&[0; 4]);
    let text: Vec<u8> = alt
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    let mut table = Vec::new();
    let mut count = 1u16;
    if let Some(picture) = picture {
        table.extend_from_slice(&0x4104u16.to_le_bytes());
        table.extend_from_slice(&picture.to_le_bytes());
        count += 1;
    }
    table.extend_from_slice(&0x8381u16.to_le_bytes());
    table.extend_from_slice(&u32::try_from(text.len()).unwrap().to_le_bytes());
    table.extend(text);
    let mut body = record(0x02, 0xF00A, &fsp);
    body.extend(record(0x03 | (count << 4), 0xF00B, &table));
    record(0x0F, 0xF004, &body)
}

fn png_blip() -> Vec<u8> {
    let mut body = vec![0u8; 17];
    body.extend_from_slice(PNG);
    record(0x6E00, 0xF01E, &body)
}

fn inline_picture(alt: &str) -> Vec<u8> {
    let mut rest = described_shape(1, None, alt);
    rest.extend(blip_entry(&png_blip()));
    let mut picture = vec![0u8; 0x44];
    picture[4..6].copy_from_slice(&0x44u16.to_le_bytes());
    picture.extend(rest);
    let length = u32::try_from(picture.len()).unwrap();
    picture[..4].copy_from_slice(&length.to_le_bytes());
    picture
}

fn with_pictures(
    paragraphs: &[WordParagraph<'_>],
    data: &[u8],
    floating: Option<(u32, &str)>,
) -> Vec<u8> {
    let (mut word, mut table) = word_streams(paragraphs, &styles(), &[]);
    if let Some((cp, alt)) = floating {
        let mut spa = cp.to_le_bytes().to_vec();
        spa.extend_from_slice(&u32::MAX.to_le_bytes());
        let mut entry = [0u8; 26];
        entry[..4].copy_from_slice(&1025u32.to_le_bytes());
        spa.extend_from_slice(&entry);
        point_at(&mut word, &mut table, 80, &spa);
        let store = record(0x0F | (1 << 4), 0xF001, &blip_entry(&png_blip()));
        let mut drawings = record(0x0F, 0xF000, &store);
        drawings.push(0);
        let children = described_shape(1025, Some(1), alt);
        drawings.extend(record(0x0F, 0xF002, &record(0x0F, 0xF003, &children)));
        point_at(&mut word, &mut table, 100, &drawings);
    }
    compound_streams(&[("WordDocument", &word), ("1Table", &table), ("Data", data)])
}

fn picture_run(offset: u32) -> Vec<u8> {
    let mut sprms = vec![0x03, 0x6A];
    sprms.extend_from_slice(&offset.to_le_bytes());
    sprms.extend_from_slice(&[0x55, 0x08, 1]);
    sprms
}

#[test]
fn pictures_show_with_their_alternative_text() {
    let mut data = vec![0u8; 16];
    data.extend(inline_picture("A cat"));
    let run = picture_run(16);
    let runs: [(usize, &[u8]); 2] = [(4, &run), (5, &[])];
    let paragraphs = [formatted("See \u{1} here\r", 0, &runs), body("Then\u{8}\r")];
    let file = with_pictures(&paragraphs, &data, Some((15, "A dog")));
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "See ![A cat]() here\n\nThen![A dog]()\n"
    );
    let embedded =
        crate::to_markdown_with(&file, &crate::Options::default().embed_images(true)).unwrap();
    assert_eq!(
        embedded,
        "See ![A cat][image-1] here\n\nThen![A dog][image-2]\n\n\
         [image-1]: data:image/png;base64,iVBORw0KGgpmYWtl\n\
         [image-2]: data:image/png;base64,iVBORw0KGgpmYWtl\n"
    );
}

#[test]
fn one_picture_named_many_times_stays_linear() {
    let alt = "a".repeat(2000);
    let picture = inline_picture(&alt);
    let run = picture_run(0);
    for count in [500usize, 2000] {
        let text = "\u{1}".repeat(count) + "\r";
        let runs: [(usize, &[u8]); 1] = [(0, &run)];
        let file = with_pictures(&[formatted(&text, 0, &runs)], &picture, None);
        let markdown = crate::to_markdown(&file).unwrap();
        assert!(
            markdown.len() <= 2 * file.len(),
            "{} {}",
            markdown.len(),
            file.len()
        );
    }
}

fn equation_native() -> Vec<u8> {
    let mut body = vec![5, 1, 0, 6, 9];
    body.extend_from_slice(b"DSMT6\0");
    body.push(0);
    body.extend_from_slice(&[
        1, 0, 2, 0, 0x83, b'x', 0, 3, 0, 28, 0, 0, 1, 1, 1, 0, 2, 0, 0x88, b'2', 0, 0, 0, 0,
    ]);
    body.push(0);
    let mut bytes = vec![0u8; 28];
    bytes[0] = 28;
    bytes[8..12].copy_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
    bytes.extend(body);
    bytes
}

fn object_run(id: u32) -> Vec<u8> {
    let mut sprms = vec![0x03, 0x6A];
    sprms.extend_from_slice(&id.to_le_bytes());
    sprms.extend_from_slice(&[0x0A, 0x08, 1, 0x55, 0x08, 1, 0x56, 0x08, 1]);
    sprms
}

#[test]
fn equation_objects_read_as_latex() {
    let text = "Area \u{13} EMBED Equation.3 \u{14}\u{1}\u{15} and \u{13} EMBED Equation.3 \u{14}again\u{15} and \u{13} EMBED Paint \u{14}paint\u{15}\r";
    let first = text.find('\u{14}').unwrap();
    let units = |end: usize| text[..end].encode_utf16().count();
    let separators: Vec<usize> = text
        .match_indices('\u{14}')
        .map(|(at, _)| units(at))
        .collect();
    assert_eq!(units(first), separators[0]);
    let equation = object_run(7);
    let other = object_run(9);
    let runs: [(usize, &[u8]); 6] = [
        (separators[0], &equation),
        (separators[0] + 1, &[]),
        (separators[1], &equation),
        (separators[1] + 1, &[]),
        (separators[2], &other),
        (separators[2] + 1, &[]),
    ];
    let (word, table) = word_streams(&[formatted(text, 0, &runs)], &styles(), &[]);
    let native = equation_native();
    let file = compound_streams(&[
        ("WordDocument", &word),
        ("1Table", &table),
        ("ObjectPool/_7/Equation Native", &native),
        ("ObjectPool/_9/\u{1}Ole", &[0; 20]),
    ]);
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "Area $x^{2}$ and again and paint\n"
    );
}

#[test]
fn equations_in_hidden_or_deleted_text_stay_hidden() {
    let with = |extra: &[u8]| -> String {
        let text = "A \u{13} EMBED Equation.3 \u{14}\u{1}\u{15} B \u{13} EMBED Equation.3 \u{14}\u{1}\u{15}\r";
        let first = text.find('\u{14}').unwrap();
        let second = text.rfind('\u{14}').unwrap();
        let mut hidden = object_run(7);
        hidden.extend_from_slice(extra);
        let shown = object_run(7);
        let runs: [(usize, &[u8]); 4] = [
            (2, &hidden),
            (first + 1, &hidden),
            (first + 4, &[]),
            (second, &shown),
        ];
        let (word, table) = word_streams(&[formatted(text, 0, &runs)], &styles(), &[]);
        let native = equation_native();
        let file = compound_streams(&[
            ("WordDocument", &word),
            ("1Table", &table),
            ("ObjectPool/_7/Equation Native", &native),
        ]);
        crate::to_markdown(&file).unwrap()
    };
    assert_eq!(with(&[0x3C, 0x08, 1]), "A B $x^{2}$\n");
    assert_eq!(with(&[0x00, 0x08, 1]), "A B $x^{2}$\n");
}

#[test]
fn many_objects_stay_linear() {
    let work_for = |count: usize| -> usize {
        let text = "\u{13} EMBED Equation.3 \u{14}x\u{15}".repeat(count) + "\r";
        let run = object_run(7);
        let runs: Vec<(usize, &[u8])> = (0..count)
            .flat_map(|index| [(index * 22 + 19, &run[..]), (index * 22 + 20, &[][..])])
            .collect();
        let (word, table) = word_streams(&[formatted(&text, 0, &runs)], &styles(), &[]);
        let native = equation_native();
        let file = compound_streams(&[
            ("WordDocument", &word),
            ("1Table", &table),
            ("ObjectPool/_7/Equation Native", &native),
        ]);
        let before = work();
        let document = read(&file, &Limits::default(), false).unwrap();
        let _ = crate::markdown::render(&document, crate::options::RenderFlags::default());
        work() - before
    };
    let small = work_for(200);
    let large = work_for(800);
    assert!(large <= 5 * small + 1000, "{small} {large}");
}

fn word_art_shape(id: u32, text: &str) -> Vec<u8> {
    let mut fsp = id.to_le_bytes().to_vec();
    fsp.extend_from_slice(&[0; 4]);
    let text: Vec<u8> = text
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    let mut table = 0x80C0u16.to_le_bytes().to_vec();
    table.extend_from_slice(&u32::try_from(text.len()).unwrap().to_le_bytes());
    table.extend(text);
    let mut body = record(0x02, 0xF00A, &fsp);
    body.extend(record(0x03 | (1 << 4), 0xF00B, &table));
    record(0x0F, 0xF004, &body)
}

const HEADER_BOXES: [(u32, &str); 3] = [
    (2001, "First box\r"),
    (2002, "Second box\r"),
    (2003, "Lost box\r"),
];

fn with_header_shapes(headers: &[&str], anchors: &[(u32, u32)], art: &str) -> Vec<u8> {
    let texts: Vec<&str> = HEADER_BOXES.iter().map(|(_, text)| *text).collect();
    let title_page: &[u8] = &[0x0A, 0x30, 1];
    let (mut word, mut table) = story_streams(&Stories {
        main: "Body\u{c}Next\r",
        headers,
        header_boxes: &texts,
        sections: &[(10, title_page)],
        ..Stories::default()
    });
    let shapes = Shapes {
        texts: 116,
        anchors_at: 82,
        boxes: &HEADER_BOXES,
        anchors,
    };
    place_shapes(&mut word, &mut table, &shapes);
    let art = word_art_shape(3000, art);
    place_drawing(&mut word, &mut table, art, &[&[2000, 2001, 2002]]);
    word_file(&word, &table)
}

#[test]
fn header_shapes_show_in_their_header() {
    let mut headers = vec![""; 6];
    headers.extend(["", "Head\u{8}\u{8}\r", "", "", "Title\u{8}\r", ""]);
    let file = with_header_shapes(&headers, &[(4, 2000), (5, 3000), (12, 2000)], " DRAFT ");
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "<!-- page 1 -->\n\n<!-- header -->\n\nTitle\n\n<!-- /header -->\n\nBody\n\n\
         <!-- page 2 -->\n\n<!-- header -->\n\nHead\n\nFirst box\n\nSecond box\n\nDRAFT\n\n\
         <!-- /header -->\n\nNext\n\nLost box\n"
    );
}

#[test]
fn one_word_art_named_many_times_stays_linear() {
    let count = 2000;
    let main = "\u{8}".repeat(count) + "\r";
    let (mut word, mut table) = story_streams(&Stories {
        main: &main,
        ..Stories::default()
    });
    let anchors: Vec<(u32, u32)> = (0..count)
        .map(|index| (u32::try_from(index).unwrap(), 3000))
        .collect();
    let shapes = Shapes {
        texts: 112,
        anchors_at: 80,
        boxes: &[],
        anchors: &anchors,
    };
    place_shapes(&mut word, &mut table, &shapes);
    let art = word_art_shape(3000, &"w".repeat(4000));
    place_drawing(&mut word, &mut table, art, &[]);
    let file = word_file(&word, &table);
    let output = crate::to_markdown(&file).unwrap().len();
    assert!(output <= 2 * file.len(), "{output} {}", file.len());
}

#[test]
fn objects_outside_fields_show_their_equation_or_saved_picture() {
    let text = "A \u{1} B \u{1} C \u{1}\r";
    let objects: Vec<usize> = text
        .encode_utf16()
        .enumerate()
        .filter(|(_, unit)| *unit == 1)
        .map(|(at, _)| at)
        .collect();
    let (equation, drawn, missing) = (object_run(7), object_run(8), object_run(9));
    let runs: [(usize, &[u8]); 6] = [
        (objects[0], &equation),
        (objects[0] + 1, &[]),
        (objects[1], &drawn),
        (objects[1] + 1, &[]),
        (objects[2], &missing),
        (objects[2] + 1, &[]),
    ];
    let (word, table) = word_streams(&[formatted(text, 0, &runs)], &styles(), &[]);
    let native = equation_native();
    let mut metafile = vec![8, 0, 0, 0, 0, 0, 0, 0];
    metafile.extend_from_slice(b"WMF!");
    let file = compound_streams(&[
        ("WordDocument", &word),
        ("1Table", &table),
        ("ObjectPool/_7/Equation Native", &native),
        ("ObjectPool/_8/\u{3}META", &metafile),
    ]);
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "A $x^{2}$ B ![]() C ![]()\n"
    );
    let embedded =
        crate::to_markdown_with(&file, &crate::Options::default().embed_images(true)).unwrap();
    assert_eq!(
        embedded,
        "A $x^{2}$ B ![][image-1] C ![]()\n\n[image-1]: data:image/wmf;base64,V01GIQ==\n"
    );
}

#[test]
fn pictures_inside_a_group_show_once_where_the_group_is_anchored() {
    let (mut word, mut table) = story_streams(&Stories {
        main: "Group\u{8}\rAgain\u{8}\r",
        ..Stories::default()
    });
    let shapes = Shapes {
        texts: 112,
        anchors_at: 80,
        boxes: &[],
        anchors: &[(5, 2000), (12, 2000)],
    };
    place_shapes(&mut word, &mut table, &shapes);
    let store = record(0x0F | (1 << 4), 0xF001, &blip_entry(&png_blip()));
    let mut drawings = record(0x0F, 0xF000, &store);
    drawings.push(0);
    let mut members = described_shape(2000, None, "");
    members.extend(described_shape(2001, Some(1), "First"));
    members.extend(described_shape(2002, Some(1), "Second"));
    let mut children = shape(1024);
    children.extend(record(0x0F, 0xF003, &members));
    drawings.extend(record(0x0F, 0xF002, &record(0x0F, 0xF003, &children)));
    point_at(&mut word, &mut table, 100, &drawings);
    let file = word_file(&word, &table);
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "Group![First]()![Second]()\n\nAgain\n"
    );
}

#[test]
fn localized_field_names_read_by_their_field_type() {
    let main = "\u{13} LIEN \"https://e.com/\" \u{14}site\u{15} and \u{13} LIEN \"https://f.com/\" \u{14}plain\u{15}\r";
    let (mut word, mut table) = story_streams(&Stories {
        main,
        ..Stories::default()
    });
    let units: Vec<u16> = main.encode_utf16().collect();
    let first = units.iter().position(|unit| *unit == 0x13).unwrap();
    let mut plc = u32::try_from(first).unwrap().to_le_bytes().to_vec();
    plc.extend_from_slice(&u32::try_from(units.len()).unwrap().to_le_bytes());
    plc.extend_from_slice(&[0x13, 0x58]);
    point_at(&mut word, &mut table, 32, &plc);
    assert_eq!(
        crate::to_markdown(&word_file(&word, &table)).unwrap(),
        "[site](https://e.com/) and plain\n"
    );
}

#[test]
fn symbol_characters_read_through_their_font() {
    let text = "5 ( and ( and (\r";
    let mu: &[u8] = &[0x09, 0x6A, 1, 0, 0x6D, 0xF0];
    let unknown: &[u8] = &[0x09, 0x6A, 9, 0, 0x41, 0x00];
    let private: &[u8] = &[0x09, 0x6A, 0, 0, 0x41, 0xF0];
    let runs: [(usize, &[u8]); 6] = [
        (2, mu),
        (3, &[]),
        (8, unknown),
        (9, &[]),
        (14, private),
        (15, &[]),
    ];
    let (mut word, mut table) = word_streams(&[formatted(text, 0, &runs)], &styles(), &[]);
    let mut fonts = vec![2, 0, 0, 0];
    for name in ["Times New Roman", "Symbol"] {
        let mut entry = vec![0u8; 39];
        entry.extend(name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
        fonts.push(u8::try_from(entry.len()).unwrap());
        fonts.extend(entry);
    }
    point_at(&mut word, &mut table, 30, &fonts);
    assert_eq!(
        crate::to_markdown(&word_file(&word, &table)).unwrap(),
        "5 μ and A and\n"
    );
}

#[test]
fn a_hidden_page_field_shows_no_number() {
    let text = "Page \u{13} PAGE \u{14}9\u{15}\r";
    let hidden: &[u8] = &[0x3C, 0x08, 1];
    let runs: [(usize, &[u8]); 2] = [(5, hidden), (13, &[])];
    let file = word_97(&[formatted(text, 0, &runs)], &styles(), &[]);
    assert_eq!(crate::to_markdown(&file).unwrap(), "Page\n");
}

#[test]
fn every_text_box_of_a_group_follows_its_anchor() {
    let file = with_text_boxes(
        "Before\u{8}after\rLast\r",
        &[(2001, "First box\r"), (2002, "Second box\r")],
        &[(6, 2000)],
        &[&[2000, 2001, 2002]],
    );
    assert_eq!(
        crate::to_markdown(&file).unwrap(),
        "Beforeafter\n\nFirst box\n\nSecond box\n\nLast\n"
    );
}

#[test]
fn a_text_box_anchored_in_hidden_text_stays_hidden() {
    let file = with_text_boxes(
        "A\u{13} SET x \u{8}\u{14}\u{15}b\rLast\r",
        &[(1025, "Secret box\r")],
        &[(8, 1025)],
        &[],
    );
    assert_eq!(crate::to_markdown(&file).unwrap(), "Ab\n\nLast\n");
}

#[test]
fn many_anchors_to_a_group_of_many_boxes_stay_linear() {
    let count = |boxes: u32| -> usize {
        let main = format!("{}\r", "\u{8}".repeat(boxes as usize));
        let boxes_of: Vec<(u32, &str)> = (0..boxes).map(|index| (3000 + index, "b\r")).collect();
        let anchors: Vec<(u32, u32)> = (0..boxes).map(|index| (index, 2000)).collect();
        let mut group = vec![2000u32];
        group.extend((0..boxes).map(|index| 3000 + index));
        let file = with_text_boxes(&main, &boxes_of, &anchors, &[&group]);
        let before = work();
        crate::to_markdown(&file).unwrap();
        work() - before
    };
    let small = count(500);
    let large = count(2000);
    assert!(large <= 5 * small, "{small} {large}");
}

fn metafile_bomb(zeros: usize, claimed: u32) -> Vec<u8> {
    let raw = miniz_oxide::deflate::compress_to_vec_zlib(&vec![0u8; zeros], 10);
    let mut body = vec![0u8; 16 + 34];
    body[16..20].copy_from_slice(&claimed.to_le_bytes());
    body.extend(raw);
    let blip = record(0x3D40, 0xF01A, &body);
    let mut picture = vec![0u8; 0x44];
    picture[4..6].copy_from_slice(&0x44u16.to_le_bytes());
    picture.extend(blip_entry(&blip));
    let length = u32::try_from(picture.len()).unwrap();
    picture[..4].copy_from_slice(&length.to_le_bytes());
    picture
}

#[test]
fn pictures_inflate_no_more_than_the_byte_limit_in_all() {
    let bomb = metafile_bomb(8 << 20, 1 << 20);
    let limit: u64 = 6 << 20;
    let mut data = Vec::new();
    let mut runs = Vec::new();
    let mut text = String::new();
    for index in 0..16 {
        runs.push((index, picture_run(u32::try_from(data.len()).unwrap())));
        data.extend_from_slice(&bomb);
        text.push('\u{1}');
    }
    text.push('\r');
    let runs: Vec<(usize, &[u8])> = runs.iter().map(|(at, run)| (*at, run.as_slice())).collect();
    let file = with_pictures(&[formatted(&text, 0, &runs)], &data, None);
    let limits = Limits {
        max_total_bytes: limit,
        ..Limits::default()
    };
    let options = crate::Options::default().embed_images(true).limits(limits);
    let before = work();
    let _ = crate::to_markdown_with(&file, &options);
    let inflated = u64::try_from(work() - before).unwrap();
    assert!(inflated <= limit, "{inflated}");
}

fn with_modifiers(word: &mut [u8], table: &mut Vec<u8>, groups: &[&[u8]], modifier: u16) {
    let blob = 154 + CLX * 4;
    let at = usize::try_from(u32_at(word, blob).unwrap()).unwrap();
    let length = usize::try_from(u32_at(word, blob + 4).unwrap()).unwrap();
    let mut clx = Vec::new();
    for group in groups {
        clx.push(1);
        clx.extend_from_slice(&u16::try_from(group.len()).unwrap().to_le_bytes());
        clx.extend_from_slice(group);
    }
    let mut pieces = table[at..at + length].to_vec();
    let last = pieces.len() - 2;
    pieces[last..].copy_from_slice(&modifier.to_le_bytes());
    clx.extend(pieces);
    word[blob..blob + 4].copy_from_slice(&u32::try_from(table.len()).unwrap().to_le_bytes());
    word[blob + 4..blob + 8].copy_from_slice(&u32::try_from(clx.len()).unwrap().to_le_bytes());
    table.extend(clx);
}

#[test]
fn a_large_piece_group_costs_its_size_once() {
    let count = |paragraphs: usize| -> (usize, usize) {
        let texts: Vec<String> = (0..paragraphs).map(|index| format!("p{index}\r")).collect();
        let shown: Vec<WordParagraph<'_>> = texts.iter().map(|text| body(text)).collect();
        let (mut word, mut table) = word_streams(&shown, &styles(), &[]);
        let group = BOLD.repeat(20_000);
        with_modifiers(&mut word, &mut table, &[&group], 1);
        let file = word_file(&word, &table);
        let before = work();
        let document = read(&file, &Limits::default(), false).unwrap();
        let _ = crate::markdown::render(&document, crate::options::RenderFlags::default());
        (work() - before, file.len())
    };
    let (small, _) = count(500);
    let (large, size) = count(2000);
    assert!(large <= 2 * size, "{large} {size}");
    assert!(large <= 5 * small, "{small} {large}");
}

#[test]
fn piece_modifiers_apply_over_runs_and_paragraphs() {
    let (mut word, mut table) = word_streams(&[body("Piece\r")], &styles(), &[]);
    let groups: [&[u8]; 2] = [&[0x36, 0x08, 1], &[0x35, 0x08, 1, 0x00, 0x46, 1, 0]];
    with_modifiers(&mut word, &mut table, &groups, (1 << 1) | 1);
    // A heading reads as emphasized through its hashes, so bold inside it is not written.
    assert_eq!(
        crate::to_markdown(&word_file(&word, &table)).unwrap(),
        "# Piece\n"
    );
    let (mut word, mut table) = word_streams(&[body("Piece\r")], &styles(), &[]);
    with_modifiers(&mut word, &mut table, &groups, 1);
    assert_eq!(
        crate::to_markdown(&word_file(&word, &table)).unwrap(),
        "*Piece*\n"
    );
    let (mut word, mut table) = word_streams(&[body("Piece\r")], &styles(), &[]);
    with_modifiers(&mut word, &mut table, &groups, (9 << 1) | 1);
    assert_eq!(
        crate::to_markdown(&word_file(&word, &table)).unwrap(),
        "Piece\n"
    );
    let (mut word, mut table) = word_streams(&[body("Piece\r")], &styles(), &[]);
    with_modifiers(
        &mut word,
        &mut table,
        &[],
        u16::from_le_bytes([0x56 << 1, 1]),
    );
    assert_eq!(
        crate::to_markdown(&word_file(&word, &table)).unwrap(),
        "*Piece*\n"
    );
    let (mut word, mut table) = word_streams(&[body("Piece\r")], &styles(), &[]);
    with_modifiers(
        &mut word,
        &mut table,
        &[],
        u16::from_le_bytes([0x58 << 1, 1]),
    );
    assert_eq!(
        crate::to_markdown(&word_file(&word, &table)).unwrap(),
        "Piece\n"
    );
}
