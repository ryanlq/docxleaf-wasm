use super::*;
use crate::fixture::parse_xml as parse;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn parse_str(text: &str) -> Result<Tree, Error> {
    parse(text.as_bytes(), &Limits::default())
}

#[test]
fn resolves_any_prefix_to_its_namespace() {
    let tree = parse_str(&format!(
        r#"<x:document xmlns:x="{W}"><x:body><x:p x:rsidR="1"/></x:body></x:document>"#
    ))
    .unwrap();
    let root = tree.root();

    assert!(root.is(Ns::W, "document"));
    let paragraph = root
        .child(Ns::W, "body")
        .unwrap()
        .child(Ns::W, "p")
        .unwrap();
    assert_eq!(paragraph.attribute(Ns::W, "rsidR"), Some("1"));
}

#[test]
fn reads_the_strict_namespace_as_the_transitional_one() {
    let tree =
        parse_str(r#"<w:p xmlns:w="http://purl.oclc.org/ooxml/wordprocessingml/main"/>"#).unwrap();
    let root = tree.root();

    assert!(root.is(Ns::W, "p"));
}

#[test]
fn unescapes_entities_and_character_references_into_one_text() {
    let tree = parse_str(&format!(
        r#"<w:t xmlns:w="{W}">a &amp; b &#x41;&#66;<![CDATA[<c>]]></w:t>"#
    ))
    .unwrap();
    let root = tree.root();

    assert_eq!(
        root.children().collect::<Vec<_>>(),
        vec![Child::Text("a & b AB<c>")]
    );
}

fn alternate(body: &str) -> String {
    format!(
        r#"<w:r xmlns:w="{W}" xmlns:mc="{MARKUP_COMPATIBILITY}" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" xmlns:c14="http://schemas.microsoft.com/office/drawing/2010/compatibility"><mc:AlternateContent>{body}</mc:AlternateContent></w:r>"#
    )
}

fn alternate_text(body: &str) -> String {
    parse_str(&alternate(body)).unwrap().root().text()
}

#[test]
fn reads_an_understood_choice_instead_of_the_fallback() {
    let text = alternate_text(
        r#"<mc:Choice Requires="wps"><w:t>new</w:t></mc:Choice><mc:Fallback><w:t>old</w:t></mc:Fallback>"#,
    );

    assert_eq!(text, "new");
}

#[test]
fn skips_a_choice_requiring_an_unknown_namespace() {
    let later = alternate_text(
        r#"<mc:Choice Requires="c14"><w:t>one</w:t></mc:Choice><mc:Choice Requires="w14"><w:t>two</w:t></mc:Choice><mc:Fallback><w:t>old</w:t></mc:Fallback>"#,
    );
    let fallback = alternate_text(
        r#"<mc:Choice Requires="c14"><w:t>one</w:t></mc:Choice><mc:Fallback><w:t>old</w:t></mc:Fallback>"#,
    );

    assert_eq!(later, "two");
    assert_eq!(fallback, "old");
}

#[test]
fn selects_a_choice_with_two_prefixes_only_when_both_are_understood() {
    let both = alternate_text(
        r#"<mc:Choice Requires="wps w14"><w:t>both</w:t></mc:Choice><mc:Fallback><w:t>old</w:t></mc:Fallback>"#,
    );
    let one = alternate_text(
        r#"<mc:Choice Requires="wps c14"><w:t>both</w:t></mc:Choice><mc:Fallback><w:t>old</w:t></mc:Fallback>"#,
    );

    assert_eq!(both, "both");
    assert_eq!(one, "old");
}

#[test]
fn needs_a_prefix_declared_in_scope() {
    let undeclared = alternate_text(
        r#"<mc:Choice Requires="nope"><w:t>new</w:t></mc:Choice><mc:Fallback><w:t>old</w:t></mc:Fallback>"#,
    );
    let on_choice = alternate_text(
        r#"<mc:Choice Requires="x" xmlns:x="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"><w:t>new</w:t></mc:Choice><mc:Fallback><w:t>old</w:t></mc:Fallback>"#,
    );

    assert_eq!(undeclared, "old");
    assert_eq!(on_choice, "new");
}

#[test]
fn drops_alternate_content_with_no_understood_choice_and_no_fallback() {
    let tree = parse_str(&alternate(
        r#"<mc:Choice Requires="c14"><w:t>one</w:t></mc:Choice>"#,
    ))
    .unwrap();
    let root = tree.root();

    assert!(root.children().next().is_none());
}

#[test]
fn resolves_nested_alternate_content_on_its_own() {
    let text = alternate_text(
        r#"<mc:Choice Requires="wps"><mc:AlternateContent><mc:Choice Requires="c14"><w:t>inner new</w:t></mc:Choice><mc:Fallback><w:t>inner old</w:t></mc:Fallback></mc:AlternateContent></mc:Choice><mc:Fallback><w:t>outer old</w:t></mc:Fallback>"#,
    );

    assert_eq!(text, "inner old");
}

#[test]
fn decodes_utf16_with_a_byte_order_mark() {
    let text = format!(r#"<w:t xmlns:w="{W}">한글</w:t>"#);
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));

    assert_eq!(
        parse(&bytes, &Limits::default()).unwrap().root().text(),
        "한글"
    );
}

#[test]
fn rejects_a_document_type_declaration() {
    let error = parse_str(r#"<!DOCTYPE x [<!ENTITY a "b">]><x>&a;</x>"#).unwrap_err();

    assert_eq!(error.kind(), ErrorKind::BadXml);
}

#[test]
fn rejects_malformed_xml() {
    for text in ["<a><b></a>", "<a>", "", "text", "<a/><b/>", "<a>&nope;</a>"] {
        assert_eq!(
            parse_str(text).unwrap_err().kind(),
            ErrorKind::BadXml,
            "{text}"
        );
    }
}

#[test]
fn stops_at_the_depth_limit() {
    let limits = Limits {
        max_depth: 3,
        ..Limits::default()
    };

    assert!(parse(b"<a><b><c/></b></a>", &limits).is_ok());
    assert_eq!(
        parse(b"<a><b><c><d/></c></b></a>", &limits)
            .unwrap_err()
            .kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn stops_at_the_tree_budget() {
    let text = format!("<a>{}</a>", "<b c=\"value\">text</b>".repeat(100));
    let fits = Limits {
        max_tree_bytes: 1_000_000,
        ..Limits::default()
    };
    let tight = Limits {
        max_tree_bytes: 2_000,
        ..Limits::default()
    };

    assert!(parse(text.as_bytes(), &fits).is_ok());
    assert_eq!(
        parse(text.as_bytes(), &tight).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn one_budget_spans_every_part_parsed_with_it() {
    let limits = Limits {
        max_tree_bytes: 1_300,
        ..Limits::default()
    };
    let part = format!("<a>{}</a>", "x".repeat(400));
    let mut budget = TreeBudget::new(&limits);

    assert!(parse_within(part.as_bytes(), &limits, &mut budget).is_ok());
    assert!(parse_within(part.as_bytes(), &limits, &mut budget).is_ok());
    assert_eq!(
        parse_within(part.as_bytes(), &limits, &mut budget)
            .unwrap_err()
            .kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn many_small_elements_count_their_overhead_not_only_their_bytes() {
    let text = format!("<a>{}</a>", "<b/>".repeat(1_000));
    let limits = Limits {
        max_tree_bytes: 5 * text.len() as u64,
        ..Limits::default()
    };

    assert_eq!(
        parse(text.as_bytes(), &limits).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn control_characters_that_xml_forbids_are_dropped_from_text_and_attributes() {
    let xml = format!("<w:t xmlns:w=\"{W}\" w:val=\"a\u{1}b\">x\u{0}y\tz</w:t>");

    let tree = parse_str(&xml).unwrap();
    let root = tree.root();

    assert_eq!(root.text(), "xy\tz");
    assert_eq!(root.attribute(Ns::W, "val"), Some("ab"));
}

#[test]
fn the_word_2010_and_2012_namespaces_resolve() {
    let tree = parse_str(
        r#"<a xmlns:x="http://schemas.microsoft.com/office/word/2010/wordml" xmlns:y="http://schemas.microsoft.com/office/word/2012/wordml" x:one="1" y:two="2"/>"#,
    )
    .unwrap();
    let root = tree.root();

    assert_eq!(root.attribute(Ns::W14, "one"), Some("1"));
    assert_eq!(root.attribute(Ns::W15, "two"), Some("2"));
}

#[test]
fn a_node_stays_within_24_bytes() {
    assert!(size_of::<NodeData>() <= 24, "{}", size_of::<NodeData>());
    assert!(size_of::<AttributeData>() <= 16);
}

#[test]
fn text_around_alternate_content_reads_in_order() {
    let around = parse_str(&format!(
        r#"<w:t xmlns:w="{W}" xmlns:mc="{MARKUP_COMPATIBILITY}" xmlns:c14="http://schemas.microsoft.com/office/drawing/2010/compatibility">a<mc:AlternateContent><mc:Choice Requires="c14">dropped</mc:Choice></mc:AlternateContent>b<mc:AlternateContent><mc:Fallback>c</mc:Fallback></mc:AlternateContent>d</w:t>"#
    ))
    .unwrap();

    assert_eq!(around.root().text(), "abcd");
}

#[test]
fn alternate_content_may_be_the_root_element() {
    let tree = parse_str(&format!(
        r#"<mc:AlternateContent xmlns:mc="{MARKUP_COMPATIBILITY}" xmlns:w="{W}"><mc:Fallback><w:p/></mc:Fallback></mc:AlternateContent>"#
    ))
    .unwrap();

    assert!(tree.root().is(Ns::W, "p"));
}

#[test]
fn many_sibling_alternate_contents_resolve_each_once() {
    let one = r#"<mc:AlternateContent><mc:Choice Requires="wps"><w:t>y</w:t></mc:Choice><mc:Fallback><w:t>n</w:t></mc:Fallback></mc:AlternateContent>"#;
    let xml = format!(
        r#"<w:r xmlns:w="{W}" xmlns:mc="{MARKUP_COMPATIBILITY}" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">{}</w:r>"#,
        one.repeat(20_000)
    );

    assert_eq!(parse_str(&xml).unwrap().root().text(), "y".repeat(20_000));
}

#[test]
fn nested_alternate_contents_reach_the_depth_limit_not_beyond() {
    let limits = Limits {
        max_depth: 50,
        ..Limits::default()
    };
    let mut body = String::from("<w:t>x</w:t>");
    for _ in 0..200 {
        body = format!(
            r#"<mc:AlternateContent><mc:Choice Requires="wps">{body}</mc:Choice></mc:AlternateContent>"#
        );
    }

    let error = parse(alternate(&body).as_bytes(), &limits).unwrap_err();

    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
}

#[test]
fn a_wide_element_lists_its_children_in_linear_steps() {
    let text = format!("<a>{}</a>", "<b/>t".repeat(50_000));
    let tree = parse_str(&text).unwrap();
    let root = tree.root();

    assert_eq!(root.elements().count(), 50_000);
    assert_eq!(root.children().count(), 100_000);
    assert_eq!(root.text().len(), 50_000);
}

#[test]
fn a_name_is_stored_once_and_found_again() {
    let limits = Limits::default();
    let mut budget = TreeBudget::new(&limits);
    let mut tree = Tree::new();
    let first = tree.intern("p", &mut budget).unwrap();
    let second = tree.intern("r", &mut budget).unwrap();

    assert_eq!(tree.intern("p", &mut budget).unwrap(), first);
    assert_ne!(first, second);
    assert_eq!(tree.name_of(second), "r");
    assert_eq!(tree.name_text, "pr");
}

#[test]
fn names_that_differ_only_in_length_or_past_eight_bytes_stay_apart() {
    let limits = Limits::default();
    let mut budget = TreeBudget::new(&limits);
    let mut tree = Tree::new();
    let names = [
        "ab",
        "ab\u{0}",
        "",
        "\u{0}",
        "paragraphStyle",
        "paragraphStylf",
        "paragraphStyleX",
        "abcdefgh",
        "abcdefgh\u{0}",
    ];
    let ids: Vec<u32> = names
        .iter()
        .map(|name| tree.intern(name, &mut budget).unwrap())
        .collect();

    for (name, id) in names.iter().zip(&ids) {
        assert_eq!(tree.intern(name, &mut budget).unwrap(), *id);
        assert_eq!(tree.name_of(*id), *name);
    }
    let mut unique = ids.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), names.len());
}

#[test]
fn a_prefix_keeps_the_children_that_closed_before_the_error() {
    let text = r#"<a><b>1</b><c><d>cut"#;
    let limits = Limits::default();
    let tree = parse_prefix(text.as_bytes(), &limits, &mut TreeBudget::new(&limits)).unwrap();
    let names: Vec<&str> = tree.root().elements().map(Element::name).collect();

    assert_eq!(names, ["b"]);
    assert_eq!(parse_str(text).unwrap_err().kind(), ErrorKind::BadXml);
}

#[test]
fn a_prefix_of_a_part_cut_inside_its_root_start_tag_is_an_error() {
    let limits = Limits::default();

    assert_eq!(
        parse_prefix(b"<a x=", &limits, &mut TreeBudget::new(&limits))
            .unwrap_err()
            .kind(),
        ErrorKind::BadXml
    );
}

#[test]
fn a_prefix_keeps_the_whole_tree_when_the_error_comes_after_the_root() {
    let limits = Limits::default();
    let tree = parse_prefix(b"<a><b/></a><c/>", &limits, &mut TreeBudget::new(&limits)).unwrap();

    assert_eq!(tree.root().elements().count(), 1);
}

#[test]
fn a_prefix_still_obeys_the_tree_budget() {
    let limits = Limits {
        max_tree_bytes: 300,
        ..Limits::default()
    };
    let text = format!("<a>{}", "<b/>".repeat(1_000));

    assert_eq!(
        parse_prefix(text.as_bytes(), &limits, &mut TreeBudget::new(&limits))
            .unwrap_err()
            .kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn alternate_content_requiring_a_namespace_word_writes_is_taken() {
    for (prefix, uri) in [
        (
            "w15",
            "http://schemas.microsoft.com/office/word/2012/wordml",
        ),
        (
            "w16se",
            "http://schemas.microsoft.com/office/word/2015/wordml/symex",
        ),
        (
            "w16cid",
            "http://schemas.microsoft.com/office/word/2016/wordml/cid",
        ),
        (
            "w16",
            "http://schemas.microsoft.com/office/word/2018/wordml",
        ),
        (
            "w16cex",
            "http://schemas.microsoft.com/office/word/2018/wordml/cex",
        ),
        (
            "w16sdtdh",
            "http://schemas.microsoft.com/office/word/2020/wordml/sdtdatahash",
        ),
        (
            "w16du",
            "http://schemas.microsoft.com/office/word/2023/wordml/word16du",
        ),
        (
            "w16sdtfl",
            "http://schemas.microsoft.com/office/word/2024/wordml/sdtformatlock",
        ),
    ] {
        let xml = format!(
            r#"<w:r xmlns:w="{W}" xmlns:mc="{MARKUP_COMPATIBILITY}" xmlns:{prefix}="{uri}"><mc:AlternateContent><mc:Choice Requires="{prefix}"><w:t>new</w:t></mc:Choice><mc:Fallback><w:t>old</w:t></mc:Fallback></mc:AlternateContent></w:r>"#
        );

        assert_eq!(parse_str(&xml).unwrap().root().text(), "new", "{prefix}");
    }
}

const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

#[test]
fn a_prefix_rebound_in_a_nested_scope_resolves_there_and_is_restored_after() {
    let tree = parse_str(&format!(
        r#"<x:body xmlns:x="{W}"><x:p x:a="1"/><x:p xmlns:x="{A}" x:a="2"/><x:q xmlns:x="{A}"><x:r x:a="3"/></x:q><x:p x:a="4"/></x:body>"#
    ))
    .unwrap();
    let children: Vec<_> = tree.root().elements().collect();

    assert!(tree.root().is(Ns::W, "body"));
    assert!(children[0].is(Ns::W, "p"));
    assert_eq!(children[0].attribute(Ns::W, "a"), Some("1"));
    assert!(children[1].is(Ns::A, "p"));
    assert_eq!(children[1].attribute(Ns::A, "a"), Some("2"));
    assert!(children[2].is(Ns::A, "q"));
    let inner = children[2].elements().next().unwrap();
    assert!(inner.is(Ns::A, "r"));
    assert_eq!(inner.attribute(Ns::A, "a"), Some("3"));
    assert!(children[3].is(Ns::W, "p"));
    assert_eq!(children[3].attribute(Ns::W, "a"), Some("4"));
}

#[test]
fn a_default_namespace_applies_to_elements_but_not_to_unprefixed_attributes() {
    let tree = parse_str(&format!(
        r#"<body xmlns="{W}"><p a="1"/><p xmlns="{A}"/><p/></body>"#
    ))
    .unwrap();
    let children: Vec<_> = tree.root().elements().collect();

    assert!(children[0].is(Ns::W, "p"));
    assert_eq!(children[0].attribute(Ns::None, "a"), Some("1"));
    assert!(children[1].is(Ns::A, "p"));
    assert!(children[2].is(Ns::W, "p"));
}

#[test]
fn more_prefixes_than_the_cache_holds_still_resolve() {
    let declarations: String = (0..40)
        .map(|index| format!(r#" xmlns:p{index}="{W}""#))
        .collect();
    let children: String = (0..40)
        .map(|index| format!(r#"<p{index}:p p{index}:a="{index}"/>"#))
        .collect();
    let tree = parse_str(&format!(
        r#"<w:body xmlns:w="{W}"{declarations}>{children}</w:body>"#
    ))
    .unwrap();

    for (index, child) in tree.root().elements().enumerate() {
        assert!(child.is(Ns::W, "p"));
        assert_eq!(
            child.attribute(Ns::W, "a"),
            Some(index.to_string().as_str())
        );
    }
}

#[test]
fn a_declaration_holds_through_plain_descendants_and_ends_with_its_element() {
    let tree = parse_str(&format!(
        r#"<x:body xmlns:x="{W}"><a:wrap xmlns:a="{A}"><x:p><x:r/></x:p><a:s/></a:wrap><a:t/></x:body>"#
    ))
    .unwrap();
    let children: Vec<_> = tree.root().elements().collect();
    let inside: Vec<_> = children[0].elements().collect();

    assert!(children[0].is(Ns::A, "wrap"));
    assert!(inside[0].is(Ns::W, "p"));
    assert!(inside[1].is(Ns::A, "s"));
    assert!(children[1].is(Ns::Other, "t"));
}

#[test]
fn a_declaration_on_an_empty_element_ends_with_it() {
    let tree = parse_str(&format!(
        r#"<x:body xmlns:x="{W}"><a:p xmlns:a="{A}"/><a:p/></x:body>"#
    ))
    .unwrap();
    let children: Vec<_> = tree.root().elements().collect();

    assert!(children[0].is(Ns::A, "p"));
    assert!(children[1].is(Ns::Other, "p"));
}

#[test]
fn binding_the_xml_prefix_to_another_namespace_is_bad_xml() {
    let error = parse_str(&format!(
        r#"<w:body xmlns:w="{W}"><w:p xmlns:xml="urn:other"/></w:body>"#
    ))
    .unwrap_err();

    assert_eq!(error.kind(), ErrorKind::BadXml);
}

#[test]
fn the_word_xmlns_in_an_attribute_value_declares_nothing() {
    let tree = parse_str(&format!(
        r#"<w:body xmlns:w="{W}"><w:p w:val="xmlns:w"/><w:p/></w:body>"#
    ))
    .unwrap();
    let children: Vec<_> = tree.root().elements().collect();

    assert_eq!(children[0].attribute(Ns::W, "val"), Some("xmlns:w"));
    assert!(children[1].is(Ns::W, "p"));
}

#[test]
fn a_raised_depth_limit_reads_past_sixty_five_thousand_levels() {
    let depth = 70_000;
    let limits = Limits {
        max_depth: depth + 1,
        ..Limits::default()
    };
    let text = format!("{}{}", "<a>".repeat(depth), "</a>".repeat(depth));

    assert!(parse(text.as_bytes(), &limits).is_ok());
}
