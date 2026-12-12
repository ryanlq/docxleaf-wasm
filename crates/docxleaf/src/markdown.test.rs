use super::*;
use crate::model::NoteKind;
use crate::model::Row;

fn style(bold: bool, italic: bool, strike: bool) -> TextStyle {
    TextStyle {
        bold,
        italic,
        strike,
        ..TextStyle::default()
    }
}

fn plain(text: &str) -> Inline {
    Inline::Text {
        text: text.to_string(),
        style: TextStyle::default(),
    }
}

fn styled(text: &str, style: TextStyle) -> Inline {
    Inline::Text {
        text: text.to_string(),
        style,
    }
}

fn link(target: &str, inlines: Vec<Inline>) -> Inline {
    Inline::Link {
        target: target.to_string(),
        inlines,
    }
}

fn paragraph(role: Role, inlines: Vec<Inline>) -> Block {
    Block::Paragraph(Paragraph {
        role,
        inlines,
        ..Default::default()
    })
}

fn body(text: &str) -> Block {
    paragraph(Role::Body, vec![plain(text)])
}

fn body_of(inlines: Vec<Inline>) -> Block {
    paragraph(Role::Body, inlines)
}

fn heading(level: u8, text: &str) -> Block {
    paragraph(Role::Heading { level, label: None }, vec![plain(text)])
}

fn item(depth: u8, marker: Marker, text: &str) -> Block {
    paragraph(Role::ListItem { depth, marker }, vec![plain(text)])
}

fn spanning(text: &str, columns: u32, rows: u32) -> Cell {
    Cell {
        blocks: vec![body(text)],
        columns,
        rows,
        ..Default::default()
    }
}

fn cell(blocks: Vec<Block>, columns: u32) -> Cell {
    Cell {
        blocks,
        columns,
        rows: 1,
        ..Default::default()
    }
}

fn text_cell(text: &str) -> Cell {
    cell(vec![body(text)], 1)
}

fn row(cells: Vec<Cell>) -> Row {
    Row {
        cells,
        ..Default::default()
    }
}

fn table(rows: Vec<Row>) -> Table {
    Table {
        rows,
        ..Default::default()
    }
}

fn note(blocks: Vec<Block>) -> Note {
    Note {
        kind: NoteKind::Footnote,
        blocks,
    }
}

fn doc(blocks: Vec<Block>) -> Document {
    Document {
        blocks,
        notes: Vec::new(),
        ..Document::default()
    }
}

fn render(document: &Document) -> String {
    super::render(document, crate::options::RenderFlags::default()).text
}

fn render_blocks(blocks: Vec<Block>) -> String {
    render(&doc(blocks))
}

fn render_inlines(inlines: Vec<Inline>) -> String {
    render_blocks(vec![body_of(inlines)])
}

#[test]
fn empty_document_renders_empty_string() {
    assert_eq!(render(&Document::default()), "");
}

#[test]
fn body_paragraphs_are_separated_by_blank_line_and_end_with_newline() {
    assert_eq!(render_blocks(vec![body("a"), body("b")]), "a\n\nb\n");
}

#[test]
fn body_paragraph_is_trimmed() {
    assert_eq!(render_blocks(vec![body("  \t hello \u{a0} ")]), "hello\n");
}

#[test]
fn headings_one_to_six() {
    let blocks = (1..=6).map(|n| heading(n, "T")).collect();
    assert_eq!(
        render_blocks(blocks),
        "# T\n\n## T\n\n### T\n\n#### T\n\n##### T\n\n###### T\n"
    );
}

#[test]
fn heading_level_is_clamped() {
    assert_eq!(
        render_blocks(vec![heading(0, "a"), heading(9, "b")]),
        "# a\n\n###### b\n"
    );
}

#[test]
fn empty_paragraph_and_heading_render_nothing() {
    let blocks = vec![
        body("a"),
        body("  \t "),
        paragraph(Role::Body, Vec::new()),
        heading(2, " "),
        paragraph(
            Role::ListItem {
                depth: 0,
                marker: Marker::Bullet,
            },
            Vec::new(),
        ),
        body("b"),
    ];
    assert_eq!(render_blocks(blocks), "a\n\nb\n");
}

#[test]
fn only_empty_blocks_render_empty_string() {
    assert_eq!(render_blocks(vec![body(" "), heading(1, "")]), "");
}

#[test]
fn tight_list_with_depths_numbers_and_labels() {
    let blocks = vec![
        body("intro"),
        item(0, Marker::Bullet, "one"),
        item(1, Marker::Number(1), "nested"),
        item(2, Marker::Label("(a)".to_string()), "deep"),
        item(0, Marker::Number(12), "twelve"),
        body("outro"),
    ];
    assert_eq!(
        render_blocks(blocks),
        "intro\n\n- one\n  1. nested\n     - (a) deep\n12. twelve\n\noutro\n"
    );
}

#[test]
fn label_marker_is_escaped_as_text() {
    let blocks = vec![
        item(0, Marker::Label("1.2.".to_string()), "x"),
        item(0, Marker::Label("1)".to_string()), "y"),
        item(0, Marker::Label("*".to_string()), "z"),
    ];
    assert_eq!(render_blocks(blocks), "- 1.2. x\n- 1\\) y\n- \\* z\n");
}

#[test]
fn line_break_in_body_is_backslash_newline() {
    let inlines = vec![plain("a"), Inline::LineBreak, plain("b")];
    assert_eq!(render_inlines(inlines), "a\\\nb\n");
}

#[test]
fn line_break_in_list_item_indents_to_content_column() {
    let inlines = vec![plain("a"), Inline::LineBreak, plain("b")];
    let blocks = vec![paragraph(
        Role::ListItem {
            depth: 1,
            marker: Marker::Number(3),
        },
        inlines,
    )];
    assert_eq!(render_blocks(blocks), "3. a\\\n   b\n");
}

#[test]
fn line_break_in_heading_becomes_space() {
    let inlines = vec![plain("a"), Inline::LineBreak, plain("b")];
    assert_eq!(
        render_blocks(vec![paragraph(
            Role::Heading {
                level: 2,
                label: None
            },
            inlines
        )]),
        "## a b\n"
    );
}

#[test]
fn literal_newlines_in_text_are_line_breaks() {
    assert_eq!(
        render_inlines(vec![plain("a\r\nb\rc\nd")]),
        "a\\\nb\\\nc\\\nd\n"
    );
}

#[test]
fn line_endings_at_the_edges_of_a_text_and_in_a_row_each_break_once() {
    assert_eq!(
        render_inlines(vec![plain("a\n\r\nb\r\rc"), plain("\r\nd")]),
        "a\\\n\\\nb\\\n\\\nc\\\nd\n"
    );
}

#[test]
fn texts_in_one_style_join_before_their_edges_are_trimmed() {
    assert_eq!(
        render_inlines(vec![plain("  a"), plain(" b "), plain("c  ")]),
        "a b c\n"
    );
}

#[test]
fn leading_and_trailing_line_breaks_are_dropped() {
    let inlines = vec![
        Inline::LineBreak,
        plain(" "),
        plain("a"),
        Inline::LineBreak,
        plain(" "),
    ];
    assert_eq!(render_inlines(inlines), "a\n");
}

#[test]
fn leading_whitespace_after_break_is_trimmed() {
    let inlines = vec![plain("a"), Inline::LineBreak, plain("    code")];
    assert_eq!(render_inlines(inlines), "a\\\ncode\n");
}

#[test]
fn page_breaks_number_pages_that_hold_content() {
    let blocks = vec![
        Block::PageBreak,
        body("a"),
        Block::PageBreak,
        Block::PageBreak,
        body("b"),
        Block::PageBreak,
        body(" "),
        Block::PageBreak,
        body("c"),
        Block::PageBreak,
    ];
    assert_eq!(
        render_blocks(blocks),
        "<!-- page 1 -->\n\na\n\n<!-- page 2 -->\n\nb\n\n<!-- page 3 -->\n\nc\n"
    );
}

#[test]
fn page_marker_separates_list_items() {
    let blocks = vec![
        item(0, Marker::Bullet, "a"),
        Block::PageBreak,
        item(0, Marker::Bullet, "b"),
    ];
    assert_eq!(
        render_blocks(blocks),
        "<!-- page 1 -->\n\n- a\n\n<!-- page 2 -->\n\n- b\n"
    );
}

#[test]
fn only_page_breaks_render_nothing() {
    assert_eq!(render_blocks(vec![Block::PageBreak, Block::PageBreak]), "");
}

#[test]
fn bold_italic_strike_delimiters() {
    assert_eq!(
        render_inlines(vec![styled("x", style(true, false, false))]),
        "**x**\n"
    );
    assert_eq!(
        render_inlines(vec![styled("x", style(false, true, false))]),
        "*x*\n"
    );
    assert_eq!(
        render_inlines(vec![styled("x", style(true, true, false))]),
        "***x***\n"
    );
    assert_eq!(
        render_inlines(vec![styled("x", style(false, false, true))]),
        "~~x~~\n"
    );
    assert_eq!(
        render_inlines(vec![styled("x", style(true, true, true))]),
        "~~***x***~~\n"
    );
}

#[test]
fn whitespace_moves_outside_delimiters() {
    let bold = style(true, false, false);
    assert_eq!(
        render_inlines(vec![plain("a"), styled(" b ", bold), plain("c")]),
        "a **b** c\n"
    );
}

#[test]
fn whitespace_only_run_gets_no_delimiters() {
    let bold = style(true, false, false);
    assert_eq!(
        render_inlines(vec![
            styled("a", bold.clone()),
            styled(" ", style(false, true, false)),
            styled("b", bold)
        ]),
        "**a** **b**\n"
    );
}

#[test]
fn adjacent_equal_styles_are_merged() {
    let bold = style(true, false, false);
    assert_eq!(
        render_inlines(vec![
            styled("a", bold.clone()),
            styled("b", bold),
            plain("c")
        ]),
        "**ab**c\n"
    );
}

#[test]
fn adjacent_different_styles_close_before_opening() {
    assert_eq!(
        render_inlines(vec![
            styled("a", style(true, false, false)),
            styled("b", style(false, true, false)),
        ]),
        "**a***b*\n"
    );
}

#[test]
fn text_special_characters_are_escaped() {
    assert_eq!(
        render_inlines(vec![plain("a\\b`c*d_e[f]g<h>i~j")]),
        "a\\\\b\\`c\\*d\\_e\\[f\\]g\\<h\\>i\\~j\n"
    );
}

#[test]
fn pipe_is_escaped_only_inside_tables() {
    assert_eq!(render_inlines(vec![plain("a|b")]), "a|b\n");
    let blocks = vec![Block::Table(table(vec![row(vec![text_cell("a|b")])]))];
    assert_eq!(render_blocks(blocks), "| a\\|b |\n| --- |\n");
}

#[test]
fn bang_before_bracket_is_escaped() {
    assert_eq!(render_inlines(vec![plain("hi! ![x]")]), "hi! \\!\\[x\\]\n");
    assert_eq!(render_inlines(vec![plain("wow!")]), "wow!\n");
}

#[test]
fn bang_before_link_is_escaped() {
    assert_eq!(
        render_inlines(vec![plain("a!"), link("u", vec![plain("t")])]),
        "a\\![t](u)\n"
    );
}

#[test]
fn ampersand_is_escaped_only_when_entity_like() {
    assert_eq!(
        render_inlines(vec![plain("&amp; &#35; &#x41; & &x R&D a&b; &1;")]),
        "\\&amp; \\&#35; \\&#x41; & &x R&D a\\&b; &1;\n"
    );
}

#[test]
fn line_start_patterns_are_escaped() {
    let cases = [
        ("# x", "\\# x\n"),
        ("+ x", "\\+ x\n"),
        ("- x", "\\- x\n"),
        ("= x", "\\= x\n"),
        ("> x", "\\> x\n"),
        ("1. x", "1\\. x\n"),
        ("23) x", "23\\) x\n"),
        ("1.5 x", "1.5 x\n"),
        ("a - b # c 1. d", "a - b # c 1. d\n"),
        ("1x. y", "1x. y\n"),
    ];
    for (input, expected) in cases {
        assert_eq!(render_inlines(vec![plain(input)]), expected, "{input}");
    }
}

#[test]
fn line_start_is_escaped_after_a_line_break_and_a_list_marker() {
    let inlines = vec![plain("a"), Inline::LineBreak, plain("- b")];
    assert_eq!(render_inlines(inlines), "a\\\n\\- b\n");
    let blocks = vec![
        item(0, Marker::Bullet, "- x"),
        item(0, Marker::Number(1), "1. y"),
    ];
    assert_eq!(render_blocks(blocks), "- \\- x\n1. 1\\. y\n");
}

#[test]
fn line_start_inside_emphasis_is_not_escaped() {
    assert_eq!(
        render_inlines(vec![styled("- x", style(true, false, false))]),
        "**- x**\n"
    );
}

#[test]
fn heading_text_starting_with_marker_is_not_escaped() {
    assert_eq!(render_blocks(vec![heading(1, "- x")]), "# - x\n");
}

#[test]
fn heading_closing_hashes_are_guarded() {
    assert_eq!(render_blocks(vec![heading(1, "a #")]), "# a \\#\n");
    assert_eq!(render_blocks(vec![heading(1, "C#")]), "# C#\n");
}

#[test]
fn tabs_and_nbsp_are_kept_inside_lines() {
    assert_eq!(render_inlines(vec![plain("a\tb\u{a0}c")]), "a\tb\u{a0}c\n");
}

#[test]
fn note_reference_renders_footnote_marker() {
    assert_eq!(
        render_inlines(vec![plain("x"), Inline::NoteRef(0), Inline::NoteRef(11)]),
        "x[^1][^12]\n"
    );
}

#[test]
fn link_renders_text_and_destination() {
    assert_eq!(
        render_inlines(vec![link("https://a.b/c", vec![plain("site")])]),
        "[site](https://a.b/c)\n"
    );
}

#[test]
fn link_destination_is_wrapped_for_spaces_parentheses_and_angles() {
    assert_eq!(
        render_inlines(vec![link("a b", vec![plain("t")])]),
        "[t](<a b>)\n"
    );
    assert_eq!(
        render_inlines(vec![link("a(b)", vec![plain("t")])]),
        "[t](<a(b)>)\n"
    );
    assert_eq!(
        render_inlines(vec![link("a<b>c", vec![plain("t")])]),
        "[t](<a%3Cb%3Ec>)\n"
    );
}

#[test]
fn link_with_empty_text_uses_target() {
    assert_eq!(
        render_inlines(vec![link("http://x_y", vec![plain(" ")])]),
        "[http://x\\_y](http://x_y)\n"
    );
    assert_eq!(render_inlines(vec![link("", Vec::new())]), "");
}

#[test]
fn links_do_not_nest() {
    let inner = link("inner", vec![styled("b", style(true, false, false))]);
    assert_eq!(
        render_inlines(vec![link("outer", vec![plain("a "), inner, plain(" c")])]),
        "[a **b** c](outer)\n"
    );
}

#[test]
fn link_text_keeps_line_break_and_emphasis() {
    let inlines = vec![link(
        "u",
        vec![
            styled("a", style(false, true, false)),
            Inline::LineBreak,
            plain("b"),
        ],
    )];
    assert_eq!(render_inlines(inlines), "[*a*\\\nb](u)\n");
}

#[test]
fn table_body_rows_end_at_their_last_cell() {
    let blocks = vec![Block::Table(table(vec![
        row(vec![text_cell("a"), text_cell("b"), text_cell("c")]),
        row(vec![text_cell("d")]),
        row(Vec::new()),
    ]))];
    assert_eq!(
        render_blocks(blocks),
        "| a | b | c |\n| --- | --- | --- |\n| d |\n|  |\n"
    );
}

#[test]
fn a_column_span_shows_once_and_zero_counts_as_one() {
    let blocks = vec![Block::Table(table(vec![
        row(vec![cell(vec![body("wide")], 2), text_cell("x")]),
        row(vec![
            cell(vec![body("z")], 0),
            text_cell("y"),
            text_cell("w"),
        ]),
    ]))];
    assert_eq!(
        render_blocks(blocks),
        "| wide |  | x |\n| --- | --- | --- |\n| z | y | w |\n"
    );
}

#[test]
fn table_without_rows_or_columns_renders_nothing() {
    let blocks = vec![
        body("a"),
        Block::Table(Table::default()),
        Block::Table(table(vec![row(Vec::new())])),
        body("b"),
    ];
    assert_eq!(render_blocks(blocks), "a\n\nb\n");
}

#[test]
fn huge_span_is_one_column() {
    let blocks = vec![Block::Table(table(vec![row(vec![cell(
        vec![body("a")],
        u32::MAX,
    )])]))];
    assert_eq!(render_blocks(blocks), "| a |\n| --- |\n");
}

#[test]
fn columns_past_the_cap_fold_into_the_last() {
    let cells = (0..MAX_COLUMNS + 2)
        .map(|index| text_cell(&index.to_string()))
        .collect();
    let output = render_blocks(vec![Block::Table(table(vec![row(cells)]))]);
    let header = output.lines().next().unwrap_or_default();
    assert_eq!(header.matches(" | ").count(), MAX_COLUMNS - 1);
    assert!(header.ends_with(" | 63<br>64<br>65 |"));
}

#[test]
fn table_cell_joins_paragraphs_and_breaks_and_renders_lists_as_html() {
    let cell_blocks = vec![
        body("one"),
        body(" "),
        paragraph(
            Role::ListItem {
                depth: 2,
                marker: Marker::Bullet,
            },
            vec![plain("item")],
        ),
        item(0, Marker::Number(2), "second"),
        body_of(vec![plain("x"), Inline::LineBreak, plain("y")]),
        Block::PageBreak,
        heading(2, "head"),
    ];
    let blocks = vec![Block::Table(table(vec![row(vec![cell(cell_blocks, 1)])]))];
    assert_eq!(
        render_blocks(blocks),
        "| one<ul><li>item</li></ul><ol start=\"2\"><li>second</li></ol>x<br>y<br>head |\n| --- |\n"
    );
}

#[test]
fn table_cell_does_not_escape_line_start_patterns() {
    let blocks = vec![Block::Table(table(vec![row(vec![text_cell("- a")])]))];
    assert_eq!(render_blocks(blocks), "| - a |\n| --- |\n");
}

#[test]
fn a_nested_table_renders_as_inline_html_in_its_cell() {
    let inner = table(vec![
        row(vec![text_cell("a"), text_cell("b")]),
        row(vec![text_cell("c"), text_cell("d")]),
    ]);
    let blocks = vec![Block::Table(table(vec![row(vec![
        cell(vec![body("top"), Block::Table(inner)], 1),
        text_cell("side"),
    ])]))];
    assert_eq!(
        render_blocks(blocks),
        "| top<br><table><tr><th>a</th><th>b</th></tr><tr><td>c</td><td>d</td></tr></table> | side |\n| --- | --- |\n"
    );
}

#[test]
fn notes_follow_the_body() {
    let document = Document {
        blocks: vec![body_of(vec![
            plain("x"),
            Inline::NoteRef(0),
            Inline::NoteRef(1),
        ])],
        notes: vec![note(vec![body("first")]), note(vec![body("second")])],
        ..Document::default()
    };
    assert_eq!(
        render(&document),
        "x[^1][^2]\n\n[^1]: first\n[^2]: second\n"
    );
}

#[test]
fn multi_block_note_indents_later_blocks() {
    let document = Document {
        blocks: vec![body("x")],
        notes: vec![
            note(vec![
                body("first"),
                body("second"),
                item(0, Marker::Bullet, "a"),
                item(0, Marker::Bullet, "b"),
            ]),
            note(vec![body("next")]),
        ],
        ..Document::default()
    };
    assert_eq!(
        render(&document),
        "x\n\n[^1]: first\n\n    second\n\n    - a\n    - b\n\n[^2]: next\n"
    );
}

#[test]
fn note_line_break_is_indented() {
    let document = Document {
        blocks: Vec::new(),
        notes: vec![note(vec![body_of(vec![
            plain("a"),
            Inline::LineBreak,
            plain("b"),
        ])])],
        ..Document::default()
    };
    assert_eq!(render(&document), "[^1]: a\\\n    b\n");
}

#[test]
fn empty_note_has_no_trailing_space() {
    let document = Document {
        blocks: vec![body("x")],
        notes: vec![note(Vec::new()), note(vec![body(" ")])],
        ..Document::default()
    };
    assert_eq!(render(&document), "x\n\n[^1]:\n[^2]:\n");
}

#[test]
fn note_starting_with_non_paragraph_goes_below_the_label() {
    let document = Document {
        blocks: Vec::new(),
        notes: vec![note(vec![item(0, Marker::Bullet, "a"), body("b")])],
        ..Document::default()
    };
    assert_eq!(render(&document), "[^1]:\n    - a\n\n    b\n");
}

#[test]
fn page_break_in_note_and_cell_renders_nothing() {
    let document = Document {
        blocks: vec![Block::Table(table(vec![row(vec![cell(
            vec![body("a"), Block::PageBreak, body("b")],
            1,
        )])]))],
        notes: vec![note(vec![body("n"), Block::PageBreak, body("m")])],
        ..Document::default()
    };
    assert_eq!(
        render(&document),
        "| a<br>b |\n| --- |\n\n[^1]: n\n\n    m\n"
    );
}

#[test]
fn full_document_mixing_everything() {
    let bold = style(true, false, false);
    let italic = style(false, true, false);
    let document = Document {
        blocks: vec![
            paragraph(Role::Title, vec![plain("Title")]),
            body_of(vec![
                plain("Some "),
                styled("bold", bold),
                plain(" and "),
                styled("italic ", italic),
                plain("text"),
                Inline::NoteRef(0),
                plain(" see "),
                link("https://x.y/a b", vec![plain("here")]),
                Inline::LineBreak,
                plain("1. next"),
            ]),
            item(0, Marker::Bullet, "alpha"),
            item(1, Marker::Number(1), "beta"),
            body(""),
            Block::PageBreak,
            heading(2, "Second"),
            Block::Table(table(vec![
                row(vec![text_cell("h1"), text_cell("h2")]),
                row(vec![cell(vec![body("a|b"), body("c")], 2)]),
            ])),
            Block::PageBreak,
        ],
        notes: vec![note(vec![body("Note text"), body("more")])],
        ..Document::default()
    };
    let expected = [
        "<!-- page 1 -->",
        "",
        "# Title",
        "",
        "Some **bold** and *italic* text[^1] see [here](<https://x.y/a b>)\\",
        "1\\. next",
        "",
        "- alpha",
        "  1. beta",
        "",
        "<!-- page 2 -->",
        "",
        "### Second",
        "",
        "| h1 | h2 |",
        "| --- | --- |",
        "| a\\|b<br>c |",
        "",
        "[^1]: Note text",
        "",
        "    more",
        "",
    ]
    .join("\n");
    assert_eq!(render(&document), expected);
}

#[test]
fn a_skipped_depth_nests_under_the_parent_content_column() {
    let blocks = vec![
        item(0, Marker::Number(10), "ten"),
        item(2, Marker::Bullet, "deep"),
        item(1, Marker::Bullet, "mid"),
    ];
    assert_eq!(render_blocks(blocks), "10. ten\n    - deep\n    - mid\n");
}

#[test]
fn a_title_is_the_top_heading_and_moves_headings_down_one_level() {
    let blocks = vec![
        paragraph(Role::Title, vec![plain("Report")]),
        heading(1, "Part"),
        heading(6, "Leaf"),
    ];
    assert_eq!(
        render_blocks(blocks),
        "# Report\n\n## Part\n\n###### Leaf\n"
    );
}

#[test]
fn headings_keep_their_level_without_a_title() {
    let blocks = vec![heading(1, "Part"), heading(2, "Section")];
    assert_eq!(render_blocks(blocks), "# Part\n\n## Section\n");
}

#[test]
fn a_document_without_page_boundaries_has_no_page_markers() {
    let blocks = vec![body("a"), Block::PageBreak];
    assert_eq!(render_blocks(blocks), "a\n");
}

#[test]
fn row_span_repeats_in_every_covered_row() {
    let blocks = vec![Block::Table(table(vec![
        row(vec![text_cell("h1"), text_cell("h2")]),
        row(vec![spanning("North", 1, 3), text_cell("a")]),
        row(vec![text_cell("b")]),
        row(vec![text_cell("c")]),
    ]))];
    assert_eq!(
        render_blocks(blocks),
        "| h1 | h2 |\n| --- | --- |\n| North | a |\n| North | b |\n| North | c |\n"
    );
}

#[test]
fn a_row_and_column_span_repeats_once_per_row() {
    let blocks = vec![Block::Table(table(vec![
        row(vec![spanning("big", 2, 2), text_cell("r")]),
        row(vec![text_cell("s")]),
        row(vec![text_cell("a"), text_cell("b"), text_cell("c")]),
    ]))];
    assert_eq!(
        render_blocks(blocks),
        "| big |  | r |\n| --- | --- | --- |\n| big |  | s |\n| a | b | c |\n"
    );
}

#[test]
fn row_covered_from_above_is_filled_without_cells() {
    let blocks = vec![Block::Table(table(vec![
        row(vec![spanning("x", 1, 2), spanning("y", 1, 2)]),
        row(Vec::new()),
        row(vec![text_cell("z")]),
    ]))];
    assert_eq!(
        render_blocks(blocks),
        "| x | y |\n| --- | --- |\n| x | y |\n| z |\n"
    );
}

#[test]
fn covered_slot_in_the_middle_pushes_cells_right() {
    let blocks = vec![Block::Table(table(vec![
        row(vec![text_cell("a"), spanning("m", 1, 2), text_cell("c")]),
        row(vec![text_cell("d"), text_cell("f")]),
    ]))];
    assert_eq!(
        render_blocks(blocks),
        "| a | m | c |\n| --- | --- | --- |\n| d | m | f |\n"
    );
}

#[test]
fn columns_no_cell_starts_in_are_dropped() {
    let blocks = vec![Block::Table(table(vec![
        row(vec![spanning("w", 3, 1)]),
        row(vec![text_cell("a")]),
    ]))];
    assert_eq!(render_blocks(blocks), "| w |\n| --- |\n| a |\n");
}

#[test]
fn rows_span_beyond_the_table_is_harmless() {
    let blocks = vec![Block::Table(table(vec![row(vec![spanning(
        "a",
        1,
        u32::MAX,
    )])]))];
    assert_eq!(render_blocks(blocks), "| a |\n| --- |\n");
}

#[test]
fn a_nested_table_keeps_its_merges_as_colspan_and_rowspan() {
    let inner = table(vec![
        row(vec![spanning("w", 2, 1)]),
        row(vec![spanning("t", 1, 2), text_cell("u")]),
        row(vec![text_cell("v")]),
    ]);
    let blocks = vec![Block::Table(table(vec![row(vec![cell(
        vec![Block::Table(inner)],
        1,
    )])]))];
    assert_eq!(
        render_blocks(blocks),
        "| <table><tr><th colspan=\"2\">w</th></tr><tr><td rowspan=\"2\">t</td><td>u</td></tr><tr><td>v</td></tr></table> |\n| --- |\n"
    );
}

#[test]
fn a_span_longer_than_a_label_shows_once() {
    let long = "x".repeat(MAX_LABEL_CHARS + 1);
    let label = "y".repeat(MAX_LABEL_CHARS);
    let blocks = vec![Block::Table(table(vec![
        row(vec![spanning(&long, 2, 2), spanning(&label, 1, 2)]),
        row(Vec::new()),
    ]))];
    assert_eq!(
        render_blocks(blocks),
        format!("| {long} | {label} |\n| --- | --- |\n|  | {label} |\n")
    );
}

#[test]
fn a_span_with_several_lines_or_a_table_shows_once() {
    let lines = Cell {
        blocks: vec![body("a"), body("b")],
        columns: 2,
        rows: 1,
        ..Default::default()
    };
    let nested = Cell {
        blocks: vec![Block::Table(table(vec![row(vec![text_cell("t")])]))],
        columns: 1,
        rows: 2,
        ..Default::default()
    };
    let blocks = vec![Block::Table(table(vec![
        row(vec![lines, nested]),
        row(vec![text_cell("c"), text_cell("d")]),
    ]))];
    assert_eq!(
        render_blocks(blocks),
        "| a<br>b |  | <table><tr><th>t</th></tr></table> |\n| --- | --- | --- |\n| c | d |\n"
    );
}

#[test]
fn a_long_span_over_the_whole_grid_stays_linear() {
    let text = "z".repeat(1000);
    let mut rows = vec![row(vec![spanning(&text, u32::MAX, u32::MAX)])];
    rows.extend((0..1000).map(|_| row(Vec::new())));
    let output = render_blocks(vec![Block::Table(table(rows))]);
    assert_eq!(output.matches(&text).count(), 1);
    assert!(output.len() < 4 * MAX_COLUMNS * 1002);
}

fn image(alt: &str, target: Option<&str>) -> Inline {
    Inline::Image {
        alt: alt.to_string(),
        target: target.map(|target| ImageTarget::Part(target.to_string())),
    }
}

#[test]
fn an_image_renders_as_markdown_image_syntax() {
    assert_eq!(
        render_inlines(vec![image("A cat", Some("word/media/image1.png"))]),
        "![A cat](word/media/image1.png)\n"
    );
}

#[test]
fn an_image_sits_between_text() {
    assert_eq!(
        render_inlines(vec![
            plain("see "),
            image("fig", Some("a.png")),
            plain(" here"),
        ]),
        "see ![fig](a.png) here\n"
    );
}

#[test]
fn an_image_target_is_escaped_like_a_link_destination() {
    assert_eq!(
        render_inlines(vec![image("x", Some("my media/a (1).png"))]),
        "![x](<my media/a (1).png>)\n"
    );
}

#[test]
fn an_image_without_a_target_has_an_empty_destination() {
    assert_eq!(render_inlines(vec![image("Chart", None)]), "![Chart]()\n");
}

#[test]
fn image_alt_text_is_escaped_like_link_text() {
    assert_eq!(
        render_inlines(vec![image("a [b] *c* \\ d\ne", Some("i.png"))]),
        "![a \\[b\\] \\*c\\* \\\\ d e](i.png)\n"
    );
}

#[test]
fn an_image_in_a_table_cell_escapes_pipes() {
    let table = table(vec![
        row(vec![text_cell("h")]),
        row(vec![cell(
            vec![body_of(vec![image("a|b", Some("m|n.png"))])],
            1,
        )]),
    ]);

    assert_eq!(
        render_blocks(vec![Block::Table(table)]),
        "| h |\n| --- |\n| ![a\\|b](m\\|n.png) |\n"
    );
}

#[test]
fn an_image_inside_a_link_renders_in_the_link_text() {
    assert_eq!(
        render_inlines(vec![link(
            "https://example.com/",
            vec![image("logo", Some("l.png"))]
        )]),
        "[![logo](l.png)](https://example.com/)\n"
    );
}

#[test]
fn a_merged_cell_renders_once_however_many_rows_it_covers() {
    let mut rows = vec![row(vec![spanning("North", 1, 2001), text_cell("a")])];
    rows.extend((0..2000).map(|_| row(vec![text_cell("b")])));
    let (placements, contents) = placements(&table(rows), crate::options::RenderFlags::default());
    assert_eq!(contents.len(), 2002);
    assert_eq!(placements.len(), 4002);
    assert_eq!(
        placements
            .iter()
            .filter(|placement| placement.content == 0)
            .count(),
        2001
    );
}

fn with_running(
    blocks: Vec<Block>,
    running: Vec<Vec<Block>>,
    sections: Vec<crate::model::Section>,
) -> Document {
    Document {
        blocks,
        running,
        sections,
        ..Document::default()
    }
}

fn slots(default: Option<usize>, first: Option<usize>, even: Option<usize>) -> crate::model::Slots {
    crate::model::Slots {
        default,
        first,
        even,
    }
}

fn section(
    title_page: bool,
    headers: crate::model::Slots,
    footers: crate::model::Slots,
) -> crate::model::Section {
    crate::model::Section {
        title_page,
        headers,
        footers,
        ..crate::model::Section::default()
    }
}

fn numbered_section(
    headers: crate::model::Slots,
    footers: crate::model::Slots,
    format: Option<&str>,
    start: Option<u32>,
) -> crate::model::Section {
    crate::model::Section {
        number_format: format.map(str::to_string),
        number_start: start,
        ..section(false, headers, footers)
    }
}

fn page(value: PageValue) -> Inline {
    let format = match value {
        PageValue::Page => PageFormat::Section,
        PageValue::Count | PageValue::SectionPages => PageFormat::Decimal,
    };
    page_in(value, format)
}

fn page_in(value: PageValue, format: PageFormat) -> Inline {
    Inline::Page(PageField { value, format })
}

fn footer_only(index: usize) -> (crate::model::Slots, crate::model::Slots) {
    (slots(None, None, None), slots(Some(index), None, None))
}

fn section_ending(blocks: &mut Vec<Block>, texts: &[&str]) {
    for (index, text) in texts.iter().enumerate() {
        if index > 0 {
            blocks.push(Block::PageBreak);
        }
        blocks.push(body(text));
    }
    blocks.push(Block::SectionEnd);
    blocks.push(Block::PageBreak);
}

fn pages(texts: &[&str]) -> Vec<Block> {
    let mut blocks = Vec::new();
    for (index, text) in texts.iter().enumerate() {
        if index > 0 {
            blocks.push(Block::PageBreak);
        }
        blocks.push(body(text));
    }
    blocks
}

#[test]
fn header_and_footer_surround_a_one_page_document() {
    let document = with_running(
        vec![body("text")],
        vec![vec![body("Head")], vec![body("Foot")]],
        vec![section(
            false,
            slots(Some(0), None, None),
            slots(Some(1), None, None),
        )],
    );

    assert_eq!(
        render(&document),
        "<!-- header -->\n\nHead\n\n<!-- /header -->\n\ntext\n\n<!-- footer -->\n\nFoot\n\n<!-- /footer -->\n"
    );
}

#[test]
fn header_follows_the_page_marker_and_footer_precedes_the_next_one() {
    let document = with_running(
        pages(&["first page body", "second page body"]),
        vec![vec![body("H")], vec![body("F")]],
        vec![section(
            false,
            slots(Some(0), None, None),
            slots(Some(1), None, None),
        )],
    );

    assert_eq!(
        render(&document),
        "<!-- page 1 -->\n\n<!-- header -->\n\nH\n\n<!-- /header -->\n\nfirst page body\n\n<!-- footer -->\n\nF\n\n<!-- /footer -->\n\n<!-- page 2 -->\n\n<!-- header -->\n\nH\n\n<!-- /header -->\n\nsecond page body\n\n<!-- footer -->\n\nF\n\n<!-- /footer -->\n"
    );
}

#[test]
fn the_footer_comes_before_the_notes() {
    let document = Document {
        blocks: vec![body_of(vec![plain("x"), Inline::NoteRef(0)])],
        notes: vec![note(vec![body("n")])],
        running: vec![vec![body("F")]],
        sections: vec![section(
            false,
            slots(None, None, None),
            slots(Some(0), None, None),
        )],
        ..Document::default()
    };

    assert_eq!(
        render(&document),
        "x[^1]\n\n<!-- footer -->\n\nF\n\n<!-- /footer -->\n\n[^1]: n\n"
    );
}

#[test]
fn the_first_page_of_a_title_page_section_uses_the_first_header() {
    let document = with_running(
        pages(&["page one body", "page two body"]),
        vec![vec![body("Default")], vec![body("First")]],
        vec![section(
            true,
            slots(Some(0), Some(1), None),
            slots(None, None, None),
        )],
    );

    let text = render(&document);

    assert_eq!(text.matches("First").count(), 1);
    assert_eq!(text.matches("Default").count(), 1);
    assert!(text.find("First") < text.find("Default"));
}

#[test]
fn a_title_page_section_without_a_first_header_shows_none_on_its_first_page() {
    let document = with_running(
        pages(&["page one body", "page two body"]),
        vec![vec![body("Default")]],
        vec![section(
            true,
            slots(Some(0), None, None),
            slots(None, None, None),
        )],
    );

    assert_eq!(
        render(&document),
        "<!-- page 1 -->\n\npage one body\n\n<!-- page 2 -->\n\n<!-- header -->\n\nDefault\n\n<!-- /header -->\n\npage two body\n"
    );
}

#[test]
fn the_first_header_is_unused_without_a_title_page() {
    let document = with_running(
        pages(&["page one body"]),
        vec![vec![body("Default")], vec![body("First")]],
        vec![section(
            false,
            slots(Some(0), Some(1), None),
            slots(None, None, None),
        )],
    );

    let text = render(&document);

    assert!(text.contains("Default"));
    assert!(!text.contains("First"));
}

#[test]
fn every_section_starts_its_own_first_page() {
    let mut blocks = pages(&["one is long enough", "two is long enough"]);
    blocks.push(Block::SectionEnd);
    blocks.push(Block::PageBreak);
    blocks.push(body("three is long enough"));
    let document = with_running(
        blocks,
        vec![vec![body("First")], vec![body("Default")]],
        vec![
            section(true, slots(Some(1), Some(0), None), slots(None, None, None)),
            section(true, slots(Some(1), Some(0), None), slots(None, None, None)),
        ],
    );

    let text = render(&document);

    assert_eq!(text.matches("First").count(), 2);
    assert_eq!(text.matches("Default").count(), 1);
}

#[test]
fn even_pages_use_the_even_header_when_even_and_odd_headers_are_on() {
    let document = Document {
        blocks: pages(&["page one body", "page two body", "page three body"]),
        running: vec![vec![body("Odd")], vec![body("Even")]],
        sections: vec![section(
            false,
            slots(Some(0), None, Some(1)),
            slots(None, None, None),
        )],
        even_and_odd_headers: true,
        ..Document::default()
    };

    let text = render(&document);

    let headers: Vec<&str> = text
        .lines()
        .filter(|line| matches!(*line, "Odd" | "Even"))
        .collect();
    assert_eq!(headers, ["Odd", "Even", "Odd"]);
}

#[test]
fn even_pages_without_an_even_header_show_none() {
    let document = Document {
        blocks: pages(&["page one body", "page two body"]),
        running: vec![vec![body("Odd")]],
        sections: vec![section(
            false,
            slots(Some(0), None, None),
            slots(None, None, None),
        )],
        even_and_odd_headers: true,
        ..Document::default()
    };

    assert_eq!(render(&document).matches("Odd").count(), 1);
}

#[test]
fn page_numbers_and_the_page_count_are_filled_in() {
    let footer = body_of(vec![
        plain("Page "),
        page(PageValue::Page),
        plain(" of "),
        page(PageValue::Count),
    ]);
    let document = with_running(
        pages(&[
            "page one body text",
            "page two body text",
            "page three body text",
        ]),
        vec![vec![footer]],
        vec![section(
            false,
            slots(None, None, None),
            slots(Some(0), None, None),
        )],
    );

    let text = render(&document);

    for expected in ["Page 1 of 3", "Page 2 of 3", "Page 3 of 3"] {
        assert!(text.contains(expected), "{expected} in {text}");
    }
}

#[test]
fn page_fields_in_the_body_are_filled_in_too() {
    let document = Document {
        blocks: vec![
            body_of(vec![
                page(PageValue::Page),
                plain("/"),
                page(PageValue::Count),
            ]),
            Block::PageBreak,
            body_of(vec![
                page(PageValue::Page),
                plain("/"),
                page(PageValue::Count),
            ]),
        ],
        ..Document::default()
    };

    assert_eq!(
        render(&document),
        "<!-- page 1 -->\n\n1/2\n\n<!-- page 2 -->\n\n2/2\n"
    );
}

#[test]
fn manual_page_breaks_count_blank_pages_that_are_not_shown() {
    let numbered = || {
        body_of(vec![
            page(PageValue::Page),
            plain("/"),
            page(PageValue::Count),
        ])
    };
    let document = Document {
        blocks: vec![
            Block::ManualPageBreak,
            numbered(),
            Block::ManualPageBreak,
            Block::PageBreak,
            Block::ManualPageBreak,
            Block::PageBreak,
            numbered(),
            Block::ManualPageBreak,
        ],
        ..Document::default()
    };

    assert_eq!(
        render(&document),
        "<!-- page 2 -->\n\n2/5\n\n<!-- page 4 -->\n\n4/5\n"
    );
}

#[test]
fn a_section_that_ends_on_a_blank_page_after_a_manual_break_keeps_that_page() {
    let numbered = || {
        body_of(vec![
            page(PageValue::Page),
            plain("/"),
            page(PageValue::Count),
        ])
    };
    let document = Document {
        blocks: vec![
            numbered(),
            Block::ManualPageBreak,
            Block::SectionEnd,
            Block::PageBreak,
            numbered(),
        ],
        ..Document::default()
    };

    assert_eq!(
        render(&document),
        "<!-- page 1 -->\n\n1/3\n\n<!-- page 3 -->\n\n3/3\n"
    );
}

#[test]
fn a_header_that_renders_to_no_text_is_left_out_with_its_markers() {
    let document = with_running(
        vec![body("text")],
        vec![vec![body("  ")], vec![]],
        vec![section(
            false,
            slots(Some(0), None, None),
            slots(Some(1), None, None),
        )],
    );

    assert_eq!(render(&document), "text\n");
}

#[test]
fn a_header_with_a_list_and_a_table_renders_like_the_body() {
    let document = with_running(
        vec![body("text")],
        vec![vec![
            item(0, Marker::Bullet, "a"),
            item(0, Marker::Bullet, "b"),
            body("tail"),
        ]],
        vec![section(
            false,
            slots(Some(0), None, None),
            slots(None, None, None),
        )],
    );

    assert_eq!(
        render(&document),
        "<!-- header -->\n\n- a\n- b\n\ntail\n\n<!-- /header -->\n\ntext\n"
    );
}

#[test]
fn a_document_with_only_a_header_still_shows_it() {
    let document = with_running(
        Vec::new(),
        vec![vec![body("Head")]],
        vec![section(
            false,
            slots(Some(0), None, None),
            slots(None, None, None),
        )],
    );

    assert_eq!(
        render(&document),
        "<!-- header -->\n\nHead\n\n<!-- /header -->\n"
    );
}

#[test]
fn repeated_showings_stay_within_the_body_rendered_so_far_and_an_allowance() {
    let header = "H".repeat(REPEAT_ALLOWANCE / 2 + 4);
    let document = with_running(
        pages(&["a", "b", "c", "d"]),
        vec![vec![body(&header)]],
        vec![section(
            false,
            slots(Some(0), None, None),
            slots(None, None, None),
        )],
    );

    let text = render(&document);

    assert_eq!(text.matches(header.as_str()).count(), 2);
}

#[test]
fn a_header_part_is_rendered_once_however_many_pages_show_it() {
    let blocks = vec![vec![body("Head")]];
    let mut renderings = 0usize;
    let mut running = Running::new(&blocks, |blocks| {
        renderings += 1;
        render_running(blocks, 0, crate::options::RenderFlags::default())
    });

    for number in 1..=1000u32 {
        let mut filler = Filler::new(Numbers {
            page: number,
            count: 1000,
            section_pages: 1000,
            format: "decimal",
            chapter: None,
        });
        assert_eq!(
            running.showing(0, usize::MAX, &mut filler).as_deref(),
            Some("Head")
        );
    }

    assert_eq!(renderings, 1);
}

fn comment_with(author: &str, text: &str) -> Comment {
    Comment {
        author: author.to_string(),
        blocks: vec![body(text)],
        ..Comment::default()
    }
}

#[test]
fn comment_definitions_follow_the_notes() {
    let document = Document {
        blocks: vec![body_of(vec![
            plain("x"),
            Inline::NoteRef(0),
            Inline::CommentRef(0),
            Inline::CommentRef(1),
        ])],
        notes: vec![note(vec![body("n")])],
        comments: vec![comment_with("Ann", "first"), comment_with("", "second")],
        ..Document::default()
    };

    assert_eq!(
        render(&document),
        "x[^1][^c1][^c2]\n\n[^1]: n\n[^c1]: **Ann**: first\n[^c2]: second\n"
    );
}

#[test]
fn replies_and_further_paragraphs_are_indented_under_the_comment() {
    let document = Document {
        blocks: vec![body_of(vec![plain("x"), Inline::CommentRef(0)])],
        comments: vec![Comment {
            author: "Ann".to_string(),
            blocks: vec![body("one"), body("two")],
            resolved: true,
            replies: vec![
                crate::model::Reply {
                    author: "Bob".to_string(),
                    blocks: vec![body("reply"), body("more")],
                },
                crate::model::Reply {
                    author: String::new(),
                    blocks: vec![body("anonymous")],
                },
            ],
        }],
        ..Document::default()
    };

    assert_eq!(
        render(&document),
        "x[^c1]\n\n[^c1]: **Ann (resolved)**: one\n\n    two\n\n    **Bob**: reply\n\n    more\n\n    anonymous\n"
    );
}

#[test]
fn comment_authors_are_escaped_as_text() {
    let document = Document {
        blocks: vec![body_of(vec![Inline::CommentRef(0)])],
        comments: vec![comment_with("a*b", "t")],
        ..Document::default()
    };

    assert_eq!(render(&document), "[^c1]\n\n[^c1]: **a\\*b**: t\n");
}

fn footer_of(inlines: Vec<Inline>) -> Vec<Vec<Block>> {
    vec![vec![body_of(inlines)]]
}

fn footers_of(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| !line.is_empty() && !line.starts_with("<!--") && !line.starts_with("body"))
        .map(str::to_string)
        .collect()
}

#[test]
fn roman_front_matter_then_a_decimal_section_restarting_at_one() {
    let mut blocks = Vec::new();
    section_ending(&mut blocks, &["body a", "body b"]);
    blocks.push(body("body c"));
    blocks.push(Block::PageBreak);
    blocks.push(body("body d"));
    let (headers, footers) = footer_only(0);
    let document = with_running(
        blocks,
        footer_of(vec![page(PageValue::Page)]),
        vec![
            numbered_section(headers, footers, Some("lowerRoman"), None),
            numbered_section(headers, footers, None, Some(1)),
        ],
    );

    assert_eq!(footers_of(&render(&document)), ["i", "ii", "1", "2"]);
}

#[test]
fn a_restart_in_the_middle_of_a_document_continues_from_the_new_number() {
    let mut blocks = Vec::new();
    section_ending(&mut blocks, &["body a", "body b", "body c"]);
    blocks.push(body("body d"));
    blocks.push(Block::PageBreak);
    blocks.push(body("body e"));
    let (headers, footers) = footer_only(0);
    let document = with_running(
        blocks,
        footer_of(vec![page(PageValue::Page)]),
        vec![
            numbered_section(headers, footers, None, None),
            numbered_section(headers, footers, None, Some(10)),
        ],
    );

    assert_eq!(footers_of(&render(&document)), ["1", "2", "3", "10", "11"]);
}

#[test]
fn a_format_switch_overrides_the_section_format() {
    let (headers, footers) = footer_only(0);
    let document = with_running(
        pages(&["body a", "body b", "body c", "body d"]),
        footer_of(vec![
            page_in(PageValue::Page, PageFormat::LowerRoman),
            plain(" "),
            page_in(PageValue::Page, PageFormat::UpperRoman),
            plain(" "),
            page_in(PageValue::Page, PageFormat::Decimal),
        ]),
        vec![numbered_section(
            headers,
            footers,
            Some("upperLetter"),
            None,
        )],
    );

    assert_eq!(
        footers_of(&render(&document)),
        ["i I 1", "ii II 2", "iii III 3", "iv IV 4"]
    );
}

#[test]
fn alphabetic_formats_write_letters_and_repeat_past_z() {
    let (headers, footers) = footer_only(0);
    let document = with_running(
        pages(&["body a", "body b"]),
        footer_of(vec![
            page_in(PageValue::Page, PageFormat::UpperLetter),
            plain(" "),
            page_in(PageValue::Page, PageFormat::LowerLetter),
        ]),
        vec![numbered_section(headers, footers, None, Some(26))],
    );

    assert_eq!(footers_of(&render(&document)), ["Z z", "AA aa"]);
}

#[test]
fn number_in_dash_wraps_the_number_in_dashes() {
    let (headers, footers) = footer_only(0);
    let document = with_running(
        pages(&["body a", "body b"]),
        footer_of(vec![page(PageValue::Page)]),
        vec![numbered_section(
            headers,
            footers,
            Some("numberInDash"),
            None,
        )],
    );

    assert_eq!(footers_of(&render(&document)), ["- 1 -", "- 2 -"]);
}

#[test]
fn a_number_a_format_cannot_express_falls_back_to_decimal() {
    let (headers, footers) = footer_only(0);
    let document = with_running(
        pages(&["body a"]),
        footer_of(vec![page(PageValue::Page)]),
        vec![numbered_section(
            headers,
            footers,
            Some("upperRoman"),
            Some(4000),
        )],
    );

    assert_eq!(footers_of(&render(&document)), ["4000"]);
}

#[test]
fn page_count_and_section_pages_count_pages_and_section_pages() {
    let mut blocks = Vec::new();
    section_ending(
        &mut blocks,
        &["body a with plenty of text", "body b with plenty of text"],
    );
    blocks.push(body("body c with plenty of text"));
    blocks.push(Block::PageBreak);
    blocks.push(body("body d with plenty of text"));
    blocks.push(Block::PageBreak);
    blocks.push(body("body e with plenty of text"));
    let (headers, footers) = footer_only(0);
    let document = with_running(
        blocks,
        footer_of(vec![
            page(PageValue::Page),
            plain("/"),
            page(PageValue::SectionPages),
            plain("/"),
            page(PageValue::Count),
            plain("/"),
            page_in(PageValue::SectionPages, PageFormat::UpperRoman),
        ]),
        vec![
            numbered_section(headers, footers, None, None),
            numbered_section(headers, footers, None, Some(1)),
        ],
    );

    assert_eq!(
        footers_of(&render(&document)),
        [
            "1/2/5/II",
            "2/2/5/II",
            "1/3/5/III",
            "2/3/5/III",
            "3/3/5/III"
        ]
    );
}

#[test]
fn even_and_odd_headers_are_chosen_by_the_restarted_number() {
    let mut blocks = Vec::new();
    section_ending(&mut blocks, &["body a", "body b"]);
    blocks.push(body("body c"));
    blocks.push(Block::PageBreak);
    blocks.push(body("body d"));
    let both = slots(Some(0), None, Some(1));
    let document = Document {
        even_and_odd_headers: true,
        ..with_running(
            blocks,
            vec![vec![body("Odd")], vec![body("Even")]],
            vec![
                numbered_section(both, slots(None, None, None), None, None),
                numbered_section(both, slots(None, None, None), None, Some(4)),
            ],
        )
    };

    let text = render(&document);

    assert_eq!(footers_of(&text), ["Odd", "Even", "Even", "Odd"]);
}

#[test]
fn a_note_shows_the_last_pages_values() {
    let mut blocks = Vec::new();
    section_ending(&mut blocks, &["body a", "body b"]);
    blocks.push(body_of(vec![Inline::NoteRef(0)]));
    let (headers, footers) = footer_only(0);
    let document = Document {
        notes: vec![Note {
            kind: NoteKind::Footnote,
            blocks: vec![body_of(vec![
                page(PageValue::Page),
                plain(" "),
                page(PageValue::Count),
                plain(" "),
                page(PageValue::SectionPages),
            ])],
        }],
        ..with_running(
            blocks,
            footer_of(vec![plain("f")]),
            vec![
                numbered_section(headers, footers, None, None),
                numbered_section(headers, footers, Some("lowerRoman"), Some(7)),
            ],
        )
    };

    assert!(render(&document).ends_with("[^1]: vii 3 1\n"));
}

#[test]
fn a_watermark_in_the_header_shows_on_every_page() {
    let document = with_running(
        pages(&["body a", "body b", "body c"]),
        vec![vec![body("DRAFT")]],
        vec![section(
            false,
            slots(Some(0), None, None),
            slots(None, None, None),
        )],
    );

    assert_eq!(render(&document).matches("DRAFT").count(), 3);
}

fn quote_of(text: &str) -> Block {
    paragraph(Role::Quote, vec![plain(text)])
}

fn code_of(text: &str) -> Block {
    paragraph(Role::Code, vec![plain(text)])
}

fn code_style() -> TextStyle {
    TextStyle {
        code: true,
        ..TextStyle::default()
    }
}

fn render_blocks_of(blocks: Vec<Block>) -> String {
    render(&Document {
        blocks,
        ..Document::default()
    })
}

#[test]
fn superscript_and_subscript_nest_inside_emphasis() {
    let raised = TextStyle {
        bold: true,
        vertical: Vertical::Superscript,
        ..TextStyle::default()
    };
    let lowered = TextStyle {
        strike: true,
        vertical: Vertical::Subscript,
        ..TextStyle::default()
    };

    let text = render_blocks_of(vec![body_of(vec![
        plain("a "),
        styled("b", raised),
        plain(" "),
        styled("c", lowered),
    ])]);

    assert_eq!(text, "a **<sup>b</sup>** ~~<sub>c</sub>~~\n");
}

#[test]
fn underline_sits_inside_emphasis_and_outside_raised_text() {
    let both = TextStyle {
        bold: true,
        underline: true,
        vertical: Vertical::Superscript,
        ..TextStyle::default()
    };
    let only = TextStyle {
        underline: true,
        ..TextStyle::default()
    };

    let text = render_blocks_of(vec![body_of(vec![
        styled("a", only),
        plain(" "),
        styled("b", both),
    ])]);

    assert_eq!(text, "<u>a</u> **<u><sup>b</sup></u>**\n");
}

#[test]
fn highlight_sits_inside_underline_and_outside_raised_text() {
    let both = TextStyle {
        bold: true,
        underline: true,
        highlight: true,
        vertical: Vertical::Superscript,
        ..TextStyle::default()
    };
    let only = TextStyle {
        highlight: true,
        ..TextStyle::default()
    };

    let text = render_blocks_of(vec![body_of(vec![
        styled("a", only),
        plain(" "),
        styled("b", both),
    ])]);

    assert_eq!(
        text,
        "<mark>a</mark> **<u><mark><sup>b</sup></mark></u>**\n"
    );
}

#[test]
fn a_quote_prefixes_every_line_and_joins_with_a_bare_marker_line() {
    let text = render_blocks_of(vec![
        paragraph(Role::Quote, vec![plain("a"), Inline::LineBreak, plain("b")]),
        quote_of("c"),
        body("d"),
        quote_of("e"),
    ]);

    assert_eq!(text, "> a\\\n> b\n>\n> c\n\nd\n\n> e\n");
}

#[test]
fn a_quote_escapes_markers_at_the_start_of_each_line() {
    let text = render_blocks_of(vec![paragraph(
        Role::Quote,
        vec![plain("# a"), Inline::LineBreak, plain("- b")],
    )]);

    assert_eq!(text, "> \\# a\\\n> \\- b\n");
}

#[test]
fn adjacent_code_runs_join_into_one_span_and_drop_emphasis() {
    let bold_code = TextStyle {
        bold: true,
        code: true,
        ..TextStyle::default()
    };

    let text = render_blocks_of(vec![body_of(vec![
        plain("x "),
        styled("a_", code_style()),
        styled("b", bold_code),
        plain(" y"),
    ])]);

    assert_eq!(text, "x `a_b` y\n");
}

#[test]
fn a_code_span_with_backticks_is_longer_and_padded_and_keeps_outer_spaces_outside() {
    let text = render_blocks_of(vec![
        body_of(vec![styled("a`b``c", code_style())]),
        body_of(vec![styled("`x", code_style())]),
        body_of(vec![styled("x ", code_style()), plain("z")]),
        body_of(vec![plain("hi"), styled(" code()", code_style())]),
    ]);

    assert_eq!(text, "```a`b``c```\n\n`` `x ``\n\n`x` z\n\nhi `code()`\n");
}

#[test]
fn code_in_a_table_cell_escapes_pipes() {
    let table = Table {
        rows: vec![Row {
            cells: vec![cell(
                vec![body_of(vec![styled("a|b", code_style())]), code_of("c|d")],
                1,
            )],
            ..Default::default()
        }],
        ..Default::default()
    };

    let text = render_blocks_of(vec![Block::Table(table)]);

    assert!(text.contains("`a\\|b`<br>`c\\|d`"), "{text}");
}

#[test]
fn code_lines_form_a_fence_longer_than_their_backticks() {
    let text = render_blocks_of(vec![
        code_of("```"),
        code_of(""),
        code_of("a < b *"),
        body("x"),
        code_of("y"),
    ]);

    assert_eq!(text, "````\n```\n\na < b *\n````\n\nx\n\n```\ny\n```\n");
}

#[test]
fn blank_code_lines_alone_show_nothing() {
    assert_eq!(
        render_blocks_of(vec![body("a"), code_of(""), body("b")]),
        "a\n\nb\n"
    );
}

#[test]
fn dollar_signs_are_escaped_but_not_in_code() {
    let text = render_blocks_of(vec![
        body("$5 and $6"),
        body_of(vec![styled("$x$", code_style())]),
        code_of("$y$"),
    ]);

    assert_eq!(text, "\\$5 and \\$6\n\n`$x$`\n\n```\n$y$\n```\n");
}

#[test]
fn a_code_block_in_a_note_is_indented() {
    let document = Document {
        blocks: vec![body_of(vec![plain("a"), Inline::NoteRef(0)])],
        notes: vec![Note {
            kind: NoteKind::Footnote,
            blocks: vec![body("n"), code_of("c")],
        }],
        ..Document::default()
    };

    let text = render(&document);

    assert!(
        text.contains("[^1]: n\n\n    ```\n    c\n    ```\n"),
        "{text}"
    );
}

#[test]
fn an_equation_in_a_code_line_is_its_latex() {
    let text = render_blocks_of(vec![paragraph(
        Role::Code,
        vec![
            plain("x = "),
            Inline::Math {
                latex: "\\frac{a}{b}".to_string(),
                display: false,
            },
        ],
    )]);

    assert_eq!(text, "```\nx = \\frac{a}{b}\n```\n");
}

fn nested(rows: Vec<Row>) -> Block {
    Block::Table(table(rows))
}

fn in_a_cell(blocks: Vec<Block>) -> String {
    render_blocks(vec![Block::Table(table(vec![row(vec![cell(blocks, 1)])]))])
}

#[test]
fn nested_cells_join_paragraphs_with_br_and_escape_html_and_pipes() {
    let cell_of_two = cell(vec![body("a|b"), body("<i> & c")], 1);
    let text = in_a_cell(vec![nested(vec![row(vec![cell_of_two])])]);

    assert_eq!(
        text,
        "| <table><tr><th>a\\|b<br>\\<i\\> & c</th></tr></table> |\n| --- |\n"
    );
}

#[test]
fn nested_cells_keep_their_inline_markup() {
    let bold = TextStyle {
        bold: true,
        ..TextStyle::default()
    };
    let inner = cell(
        vec![body_of(vec![
            styled("x", bold),
            Inline::LineBreak,
            plain("y"),
        ])],
        1,
    );

    assert_eq!(
        in_a_cell(vec![nested(vec![row(vec![inner])])]),
        "| <table><tr><th>**x**<br>y</th></tr></table> |\n| --- |\n"
    );
}

#[test]
fn a_table_nested_two_levels_deep_recurses_the_same_way() {
    let innermost = nested(vec![row(vec![text_cell("deep")])]);
    let middle = nested(vec![row(vec![text_cell("m"), cell(vec![innermost], 1)])]);

    assert_eq!(
        in_a_cell(vec![middle]),
        "| <table><tr><th>m</th><th><table><tr><th>deep</th></tr></table></th></tr></table> |\n| --- |\n"
    );
}

#[test]
fn a_nested_rowspan_past_the_last_row_is_cut_to_the_table() {
    let inner = nested(vec![row(vec![spanning("t", 1, u32::MAX)])]);

    assert_eq!(
        in_a_cell(vec![inner]),
        "| <table><tr><th>t</th></tr></table> |\n| --- |\n"
    );
}

#[test]
fn a_nested_table_with_no_text_renders_nothing() {
    let inner = nested(vec![row(vec![text_cell(""), text_cell("")])]);

    assert_eq!(in_a_cell(vec![body("x"), inner]), "| x |\n| --- |\n");
}

#[test]
fn a_top_level_table_stays_a_github_table() {
    let text = render_blocks(vec![nested(vec![
        row(vec![text_cell("h")]),
        row(vec![text_cell("v")]),
    ])]);

    assert_eq!(text, "| h |\n| --- |\n| v |\n");
}

#[test]
fn a_nested_table_in_a_note_is_inline_html() {
    let document = Document {
        blocks: vec![body_of(vec![plain("x"), Inline::NoteRef(0)])],
        notes: vec![note(vec![Block::Table(table(vec![row(vec![cell(
            vec![nested(vec![row(vec![text_cell("n")])])],
            1,
        )])]))])],
        ..Document::default()
    };

    assert!(render(&document).contains("<table><tr><th>n</th></tr></table>"));
}

#[test]
fn nested_tables_render_each_cell_once() {
    let width = 2000;
    let cells: Vec<Cell> = (0..width).map(|_| text_cell("c")).collect();
    let inner = nested(vec![row(cells)]);
    let text = in_a_cell(vec![inner]);

    assert_eq!(text.matches("<th>c</th>").count(), width);
    assert!(text.len() < width * "<th>c</th>".len() + 100);
}

fn bullet(depth: u8, text: &str) -> Block {
    item(depth, Marker::Bullet, text)
}

#[test]
fn a_cell_list_is_inline_html_between_paragraphs_without_br() {
    let text = in_a_cell(vec![
        body("Intro"),
        bullet(0, "one"),
        bullet(0, "two"),
        body("Outro"),
        body("End"),
    ]);

    assert_eq!(
        text,
        "| Intro<ul><li>one</li><li>two</li></ul>Outro<br>End |\n| --- |\n"
    );
}

#[test]
fn a_cell_list_nests_numbered_levels_and_keeps_their_start() {
    let text = in_a_cell(vec![
        item(0, Marker::Number(3), "three"),
        item(1, Marker::Bullet, "sub"),
        item(0, Marker::Number(4), "four"),
    ]);

    assert_eq!(
        text,
        "| <ol start=\"3\"><li>three<ul><li>sub</li></ul></li><li>four</li></ol> |\n| --- |\n"
    );
}

#[test]
fn a_cell_list_item_keeps_a_computed_label_as_text() {
    let text = in_a_cell(vec![
        item(0, Marker::Label("(a)".to_string()), "first"),
        item(0, Marker::Label("iv.".to_string()), "second"),
        item(0, Marker::Label("1.2.".to_string()), "a|b"),
    ]);

    assert_eq!(
        text,
        "| <ul><li>(a) first</li><li>iv. second</li><li>1.2. a\\|b</li></ul> |\n| --- |\n"
    );
}

#[test]
fn a_cell_list_item_keeps_inline_markup_and_escapes_html() {
    let bold = TextStyle {
        bold: true,
        ..TextStyle::default()
    };
    let text = in_a_cell(vec![paragraph(
        Role::ListItem {
            depth: 0,
            marker: Marker::Bullet,
        },
        vec![
            styled("b", bold),
            plain(" <i> "),
            link("http://x.test/", vec![plain("l")]),
        ],
    )]);

    assert_eq!(
        text,
        "| <ul><li>**b** \\<i\\> [l](http://x.test/)</li></ul> |\n| --- |\n"
    );
}

#[test]
fn a_nested_table_cell_renders_its_lists_as_html() {
    let inner = cell(vec![bullet(0, "x"), bullet(0, "y")], 1);
    let text = in_a_cell(vec![nested(vec![row(vec![inner])])]);

    assert_eq!(
        text,
        "| <table><tr><th><ul><li>x</li><li>y</li></ul></th></tr></table> |\n| --- |\n"
    );
}

#[test]
fn a_cell_with_a_list_is_not_repeated_as_a_label() {
    let tall = Cell {
        blocks: vec![bullet(0, "x")],
        columns: 1,
        rows: 2,
        ..Default::default()
    };
    let text = render_blocks(vec![nested(vec![
        row(vec![tall, text_cell("a")]),
        row(vec![text_cell("b")]),
        row(vec![text_cell("c"), text_cell("d")]),
    ])]);

    assert_eq!(
        text,
        "| <ul><li>x</li></ul> | a |\n| --- | --- |\n|  | b |\n| c | d |\n"
    );
}

#[test]
fn a_cell_with_very_many_list_items_and_levels_renders_linearly() {
    let count = 20_000usize;
    let flat: Vec<Block> = (0..count).map(|_| bullet(0, "x")).collect();
    let flat_text = in_a_cell(flat);
    assert_eq!(flat_text.matches("<li>x</li>").count(), count);
    assert!(flat_text.len() < count * "<li>x</li>".len() + 100);

    let deep: Vec<Block> = (0..count)
        .map(|index| bullet(u8::try_from(index % 256).unwrap_or(0), "x"))
        .collect();
    let deep_text = in_a_cell(deep);
    assert_eq!(deep_text.matches("<li>").count(), count);
    assert!(deep_text.len() < count * "<ul><li>x</li></ul></li>".len() + 100);
}

#[test]
fn only_a_period_right_after_leading_digits_is_escaped() {
    assert_eq!(render_inlines(vec![plain("12. a")]), "12\\. a\n");
    assert_eq!(render_inlines(vec![plain("12.5 a. b")]), "12.5 a. b\n");
    assert_eq!(render_inlines(vec![plain("3) x")]), "3\\) x\n");
}

#[test]
fn many_periods_after_a_long_number_render_in_one_pass() {
    let text = format!("{}{}", "1".repeat(200_000), ".".repeat(200_000));

    let output = render_inlines(vec![plain(&text)]);

    assert_eq!(output, format!("{text}\n"));
}

#[test]
#[test]
#[test]
fn tmp_debug4() {
    let latex = r"\frac{(1)\left(550\times{10}^{-6} \text{mm}\right)}{2.5 \text{mm}}";
    println!("OUT=[{}]", super::latex_to_plain(latex));
}
