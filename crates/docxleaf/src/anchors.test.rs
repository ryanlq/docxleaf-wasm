use super::*;
use crate::model::Paragraph;
use crate::model::Role;
use crate::model::TextStyle;

fn text(value: &str) -> Inline {
    Inline::Text {
        text: value.to_string(),
        style: TextStyle::default(),
    }
}

fn link(target: &str, label: &str) -> Inline {
    Inline::Link {
        target: target.to_string(),
        inlines: vec![text(label)],
    }
}

fn paragraph(inlines: Vec<Inline>) -> Block {
    Block::Paragraph(Paragraph {
        role: Role::Body,
        inlines,
        ..Default::default()
    })
}

fn inlines_of(blocks: &[Block]) -> Vec<Vec<Inline>> {
    blocks
        .iter()
        .filter_map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph.inlines.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn anchor_names_are_plain_identifiers() {
    assert!(is_anchor_name("_Toc123"));
    assert!(is_anchor_name("intro-2"));
    assert!(!is_anchor_name(""));
    assert!(!is_anchor_name("a b"));
    assert!(!is_anchor_name("a\"b"));
    assert!(is_anchor_name("한글_제목"));
    assert!(!is_anchor_name("a<b"));
}

#[test]
fn only_linked_anchors_stay_and_each_name_once() {
    let mut document = Document {
        blocks: vec![
            paragraph(vec![
                link("#a", "go"),
                link("#gone", "lost"),
                link("https://x", "web"),
            ]),
            paragraph(vec![Inline::Anchor("a".to_string()), text("A")]),
            paragraph(vec![
                Inline::Anchor("_GoBack".to_string()),
                Inline::Anchor("a".to_string()),
            ]),
        ],
        running: vec![vec![paragraph(vec![Inline::Anchor("gone".to_string())])]],
        ..Document::default()
    };

    resolve(&mut document);

    assert_eq!(
        inlines_of(&document.blocks),
        vec![
            vec![link("#a", "go"), text("lost"), link("https://x", "web")],
            vec![Inline::Anchor("a".to_string()), text("A")],
            vec![],
        ]
    );
    assert_eq!(inlines_of(&document.running[0]), vec![Vec::<Inline>::new()]);
}

#[test]
fn a_link_in_a_header_can_point_into_the_body() {
    let mut document = Document {
        blocks: vec![paragraph(vec![Inline::Anchor("top".to_string())])],
        running: vec![vec![paragraph(vec![link("#top", "back")])]],
        ..Document::default()
    };

    resolve(&mut document);

    assert_eq!(
        inlines_of(&document.running[0]),
        vec![vec![link("#top", "back")]]
    );
}

#[test]
fn anchors_in_code_lines_move_before_their_code_block() {
    let code = |inlines: Vec<Inline>| {
        Block::Paragraph(Paragraph {
            role: Role::Code,
            inlines,
            ..Default::default()
        })
    };
    let mut document = Document {
        blocks: vec![
            paragraph(vec![link("#one", "1"), link("#two", "2")]),
            code(vec![text("a")]),
            code(vec![Inline::Anchor("one".to_string()), text("b")]),
            code(vec![Inline::Link {
                target: "x".to_string(),
                inlines: vec![Inline::Anchor("two".to_string()), text("c")],
            }]),
            paragraph(vec![text("after")]),
        ],
        ..Document::default()
    };

    resolve(&mut document);

    assert_eq!(
        document.blocks,
        vec![
            paragraph(vec![link("#one", "1"), link("#two", "2")]),
            paragraph(vec![
                Inline::Anchor("one".to_string()),
                Inline::Anchor("two".to_string())
            ]),
            code(vec![text("a")]),
            code(vec![text("b")]),
            code(vec![Inline::Link {
                target: "x".to_string(),
                inlines: vec![text("c")],
            }]),
            paragraph(vec![text("after")]),
        ]
    );
}
