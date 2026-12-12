use super::*;
use crate::model::Cell;
use crate::model::Row;
use crate::model::Table;

fn read_text(rtf: &str) -> Chunk {
    read(rtf.replace("#u", "\\u").as_bytes(), &Limits::default())
}

fn plain(text: &str) -> Inline {
    styled(text, TextStyle::default())
}

fn styled(text: &str, style: TextStyle) -> Inline {
    Inline::Text {
        text: text.to_string(),
        style,
    }
}

fn paragraph(role: Role, inlines: Vec<Inline>) -> Block {
    Block::Paragraph(Paragraph {
        role,
        inlines,
        ..Default::default()
    })
}

fn body(inlines: Vec<Inline>) -> Block {
    paragraph(Role::Body, inlines)
}

const FONTS: &str = r"{\fonttbl{\f0\froman\fcharset0 Times New Roman;}{\f1\fswiss\fcharset204 Arial;}{\f2\fbidi \froman\fcharset2 Symbol;}}";

#[test]
fn the_signature_marks_rtf() {
    assert!(is_rtf(b"{\\rtf1\\ansi x}"));
    assert!(is_rtf(b"\xEF\xBB\xBF \r\n{\\rtf1 x}"));
    assert!(!is_rtf(b"<html>{\\rtf1}"));
    assert!(!is_rtf(b"PK\x03\x04"));
}

#[test]
fn paragraphs_and_breaks_read_in_order() {
    let chunk = read_text(r"{\rtf1\ansi First\par Second\line line\tab tab\par\par}");
    assert_eq!(
        chunk.blocks,
        vec![
            body(vec![plain("First")]),
            body(vec![plain("Second"), Inline::LineBreak, plain("line\ttab")]),
        ]
    );
}

#[test]
fn character_formatting_follows_groups_and_toggles() {
    let chunk = read_text(
        r"{\rtf1 a {\b bold {\i both}} \ul under\ulnone  \strike gone\strike0  {\super 2}{\caps caps}{\v hidden}\b0 end}",
    );
    let bold = TextStyle {
        bold: true,
        ..TextStyle::default()
    };
    let Block::Paragraph(paragraph) = &chunk.blocks[0] else {
        panic!("{:?}", chunk.blocks);
    };
    assert_eq!(paragraph.inlines[0], plain("a "));
    assert_eq!(paragraph.inlines[1], styled("bold ", bold.clone()));
    assert_eq!(
        paragraph.inlines[2],
        styled(
            "both",
            TextStyle {
                italic: true,
                ..bold
            }
        )
    );
    let text: Vec<(String, TextStyle)> = paragraph
        .inlines
        .iter()
        .filter_map(|inline| match inline {
            Inline::Text { text, style } => Some((text.clone(), style.clone())),
            _ => None,
        })
        .collect();
    assert!(
        text.iter()
            .any(|(text, style)| text == "under" && style.underline)
    );
    assert!(
        text.iter()
            .any(|(text, style)| text == "gone" && style.strike)
    );
    assert!(
        text.iter()
            .any(|(text, style)| text == "2" && style.vertical == Vertical::Superscript)
    );
    assert!(text.iter().any(|(text, _)| text.contains("CAPS")));
    assert!(!text.iter().any(|(text, _)| text.contains("hidden")));
}

#[test]
fn unicode_escapes_skip_their_fallback_and_join_surrogates() {
    let chunk = read_text(r"{\rtf1\ansi\uc1 caf\u233?{\uc2 #u8212\'97\'97}\u-10179?\u-8704?\'e9}");
    assert_eq!(
        chunk.blocks,
        vec![body(vec![plain("caf\u{e9}\u{2014}\u{1f600}\u{e9}")])]
    );
}

#[test]
fn bytes_decode_through_the_font_code_page() {
    let rtf = format!(
        r"{{\rtf1\ansi\ansicpg1252\deff0{FONTS}\'93q\'94 {{\f1 \'cf\'f0\'e8\'e2\'e5\'f2}} {{\f2 \'b7a}}}}"
    );
    assert_eq!(
        read_text(&rtf).blocks,
        vec![body(vec![plain(
            "\u{201c}q\u{201d} \u{41f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{2022}\u{3b1}"
        )])]
    );
}

#[test]
fn heading_styles_and_outline_levels_make_headings() {
    let rtf = r"{\rtf1{\stylesheet{\ql Normal;}{\s1\ql\outlinelevel0 heading 1;}{\s2 Heading 2;}{\s15 Title;}{\*\cs10 Default Paragraph Font;}}
\pard\s1 One\par\pard\s2 Two\par\pard\outlinelevel2 Three\par\pard\s15 Name\par\pard Body\par}";
    assert_eq!(
        read_text(rtf).blocks,
        vec![
            paragraph(
                Role::Heading {
                    level: 1,
                    label: None
                },
                vec![plain("One")]
            ),
            paragraph(
                Role::Heading {
                    level: 2,
                    label: None
                },
                vec![plain("Two")]
            ),
            paragraph(
                Role::Heading {
                    level: 3,
                    label: None
                },
                vec![plain("Three")]
            ),
            paragraph(Role::Title, vec![plain("Name")]),
            body(vec![plain("Body")]),
        ]
    );
}

#[test]
fn list_text_gives_the_marker() {
    let rtf = format!(
        r"{{\rtf1{FONTS}{{\listtext\pard\plain\f2 \'b7\tab}}\pard\ls1 Apple\par{{\listtext\pard\plain 1.\tab}}\pard\ls2\ilvl1 Pear\par{{\listtext (a)\tab}}\pard\ls3 Plum\par}}"
    );
    assert_eq!(
        read_text(&rtf).blocks,
        vec![
            paragraph(
                Role::ListItem {
                    depth: 0,
                    marker: Marker::Bullet
                },
                vec![plain("Apple")]
            ),
            paragraph(
                Role::ListItem {
                    depth: 1,
                    marker: Marker::Number(1)
                },
                vec![plain("Pear")]
            ),
            paragraph(
                Role::ListItem {
                    depth: 0,
                    marker: Marker::Label("(a)".to_string())
                },
                vec![plain("Plum")]
            ),
        ]
    );
}

fn cell(text: &str, columns: u32, rows: u32) -> Cell {
    Cell {
        blocks: vec![body(vec![plain(text)])],
        columns,
        rows,
        ..Default::default()
    }
}

#[test]
fn table_rows_and_merges_read_as_a_table() {
    let rtf = r"{\rtf1 Before\par
\trowd\clmgf\cellx1000\clmrg\cellx2000\clvmgf\cellx3000\pard\intbl wide\cell\cell tall\cell\row
\trowd\cellx1000\cellx2000\clvmrg\cellx3000\pard\intbl a\cell b\cell\cell\row
\pard After\par}";
    assert_eq!(
        read_text(rtf).blocks,
        vec![
            body(vec![plain("Before")]),
            Block::Table(Table {
                rows: vec![
                    Row {
                        cells: vec![cell("wide", 2, 1), cell("tall", 1, 2)],
                        ..Default::default()
                    },
                    Row {
                        cells: vec![cell("a", 1, 1), cell("b", 1, 1)],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            body(vec![plain("After")]),
        ]
    );
}

#[test]
fn a_nested_table_sits_in_its_cell() {
    let rtf = r"{\rtf1\trowd\cellx4000\pard\intbl outer\par\pard\intbl\itap2 inner\nestcell{\*\nesttableprops\trowd\cellx2000\nestrow}\pard\intbl\cell\row\pard end\par}";
    let inner = Block::Table(Table {
        rows: vec![Row {
            cells: vec![cell("inner", 1, 1)],
            ..Default::default()
        }],
        ..Default::default()
    });
    assert_eq!(
        read_text(rtf).blocks,
        vec![
            Block::Table(Table {
                rows: vec![Row {
                    cells: vec![Cell {
                        blocks: vec![body(vec![plain("outer")]), inner],
                        columns: 1,
                        rows: 1,
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            body(vec![plain("end")]),
        ]
    );
}

#[test]
fn a_hyperlink_field_becomes_a_link_and_other_fields_keep_their_result() {
    let rtf = r#"{\rtf1 See {\field{\*\fldinst{HYPERLINK "https://example.com/a" }}{\fldrslt{\ul site}}} and {\field{\*\fldinst HYPERLINK \\l "part"}{\fldrslt here}} on {\field{\*\fldinst PAGE}{\fldrslt 3}}.\par}"#;
    let Block::Paragraph(paragraph) = &read_text(rtf).blocks[0] else {
        panic!();
    };
    assert_eq!(
        paragraph.inlines,
        vec![
            plain("See "),
            Inline::Link {
                target: "https://example.com/a".to_string(),
                inlines: vec![styled(
                    "site",
                    TextStyle {
                        underline: true,
                        ..TextStyle::default()
                    }
                )]
            },
            plain(" and "),
            Inline::Link {
                target: "#part".to_string(),
                inlines: vec![plain("here")]
            },
            plain(" on 3."),
        ]
    );
}

#[test]
fn footnotes_become_notes() {
    let rtf = r"{\rtf1 Text{\super\chftn}{\footnote\pard{\super\chftn} Note text.\par}. More{\footnote\ftnalt\pard End note.}\par}";
    let chunk = read_text(rtf);
    assert_eq!(
        chunk.blocks,
        vec![body(vec![
            plain("Text"),
            Inline::NoteRef(0),
            plain(". More"),
            Inline::NoteRef(1)
        ])]
    );
    assert_eq!(
        chunk.notes,
        vec![
            Note {
                kind: NoteKind::Footnote,
                blocks: vec![body(vec![plain(" Note text.")])]
            },
            Note {
                kind: NoteKind::Endnote,
                blocks: vec![body(vec![plain("End note.")])]
            },
        ]
    );
}

#[test]
fn destinations_that_hold_no_text_are_skipped() {
    let rtf = r"{\rtf1{\fonttbl{\f0 Arial;}}{\colortbl;\red0\green0\blue0;}{\info{\title Secret}}{\*\generator Writer;}{\header Head\par}{\*\unknown x}{\pict\pngblip 89504e47}{\*\bkmkstart b}Shown\bin3 {}}\par}";
    assert_eq!(
        read_text(rtf).blocks,
        vec![body(vec![
            Inline::Image {
                alt: String::new(),
                target: None
            },
            plain("Shown")
        ])]
    );
}

#[test]
fn a_text_box_shows_its_text_once() {
    let rtf = r"{\rtf1{\shp{\*\shpinst{\sp{\sn shapeType}{\sv 202}}{\shptxt Boxed\par}}{\shprslt{\*\do\dobxcolumn Old}}}After\par}";
    assert_eq!(
        read_text(rtf).blocks,
        vec![body(vec![plain("Boxed")]), body(vec![plain("After")])]
    );
}

#[test]
fn deep_and_broken_input_stays_bounded() {
    let deep = format!(
        "{{\\rtf1 {}x{}\\par}}",
        "{".repeat(100_000),
        "}".repeat(100_000)
    );
    let chunk = read_text(&deep);
    assert_eq!(chunk.blocks, vec![body(vec![plain("x")])]);
    let broken = read_text(r"{\rtf1 open {\b never closed #u \'zz \'4");
    assert_eq!(
        broken.blocks,
        vec![body(vec![
            plain("open "),
            styled(
                "never closed z 4",
                TextStyle {
                    bold: true,
                    ..TextStyle::default()
                }
            )
        ])]
    );
}

#[test]
fn output_stays_linear_in_the_input() {
    let row = r"\trowd\clvmrg\cellx100\clmrg\cellx200\pard\intbl\cell x\cell\row";
    for (unit, count) in [
        (r"{\field{\*\fldinst HYPERLINK x}{\fldrslt {a}}}", 20_000),
        (r"{\footnote\pard n}", 20_000),
        (row, 20_000),
        (r"#u8212\'97{\listtext \'b7\tab}\pard\ls1 i\par", 20_000),
    ] {
        let small = format!("{{\\rtf1 {}}}", unit.repeat(count));
        let large = format!("{{\\rtf1 {}}}", unit.repeat(count * 4));
        let size = |rtf: &str| {
            let chunk = read_text(rtf);
            format!("{:?}{:?}", chunk.blocks, chunk.notes).len()
        };
        let (small, large) = (size(&small), size(&large));
        assert!(large <= 5 * small, "{unit}: {small} -> {large}");
    }
}

#[test]
fn table_nesting_stays_within_the_depth_limit() {
    let chunk = read_text(r"{\rtf1 \itap100000 \intbl x\nestcell\nestrow\pard after\par}");
    let mut depth = 0;
    let mut blocks = &chunk.blocks;
    while let Some(Block::Table(table)) = blocks.first() {
        depth += 1;
        blocks = &table.rows[0].cells[0].blocks;
    }
    assert!(
        depth <= Limits::default().max_depth / LEVELS_PER_TABLE,
        "{depth}"
    );
    assert!(depth > 1);
}

#[test]
fn rows_sharing_one_wide_shape_stay_linear() {
    let work = |rows: usize| {
        let rtf = format!(
            "{{\\rtf1 \\trowd{}{}\\pard end\\par}}",
            (1..=rows)
                .map(|edge| format!("\\cellx{edge}"))
                .collect::<String>(),
            r"\pard\intbl b\cell\row".repeat(rows)
        );
        let before = super::work();
        read_text(&rtf);
        super::work() - before
    };
    let small = work(1000);
    let large = work(4000);
    assert!(large <= 5 * small + 64, "{small} -> {large}");
}
