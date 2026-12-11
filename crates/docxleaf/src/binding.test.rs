use super::*;
use crate::error::ErrorKind;

const PROBE: &str = r#"<?xml version="1.0"?><p:root xmlns:p="urn:probe" xmlns:q="urn:other" q:mark="M"><p:name>first</p:name><p:name>sec<!-- c -->ond &amp; <![CDATA[more]]></p:name><p:group><p:name>inner</p:name></p:group><plain>none</plain></p:root>"#;

fn budget() -> TreeBudget {
    TreeBudget::new(&Limits::default())
}

fn stores(items: &[(&str, &str)]) -> Stores {
    let mut stores = Stores::default();
    for (id, xml) in items {
        stores
            .add(id, xml.as_bytes(), &Limits::default(), &mut budget())
            .unwrap();
    }
    stores
}

fn value(xpath: &str) -> Option<String> {
    let stores = stores(&[("{A}", PROBE)]);
    stores
        .value(
            Some("{a}"),
            "xmlns:ns0='urn:probe' xmlns:o=\"urn:other\"",
            xpath,
        )
        .map(str::to_string)
}

#[test]
fn positional_steps_pick_among_same_named_siblings() {
    assert_eq!(value("/ns0:root[1]/ns0:name[1]").as_deref(), Some("first"));
    assert_eq!(
        value("/ns0:root/ns0:name[2]").as_deref(),
        Some("second & more")
    );
    assert_eq!(
        value("/ns0:root[1]/ns0:group[1]/ns0:name[1]").as_deref(),
        Some("inner")
    );
    assert_eq!(value("/ns0:root[1]/ns0:name[3]"), None);
}

#[test]
fn an_element_reads_as_all_of_its_text() {
    assert_eq!(value("/ns0:root[1]/ns0:group[1]").as_deref(), Some("inner"));
    assert_eq!(
        value("/ns0:root[1]/ns0:name[1]/text()").as_deref(),
        Some("first")
    );
}

#[test]
fn names_match_by_namespace_not_prefix() {
    assert_eq!(value("/ns0:root[1]/plain[1]").as_deref(), Some("none"));
    assert_eq!(value("/o:root[1]"), None);
    assert_eq!(value("/x:root[1]"), None);
    assert_eq!(value("/ns0:root[1]/@o:mark").as_deref(), Some("M"));
}

#[test]
fn unsupported_paths_read_nothing() {
    for xpath in [
        "ns0:root[1]",
        "//ns0:name",
        "/ns0:root[1]/ns0:name[last()]",
        "/ns0:root[1]/ns0:name[0]",
        "/ns0:root[1]/*",
        "/@o:mark",
    ] {
        assert_eq!(value(xpath), None, "{xpath}");
    }
}

#[test]
fn an_unknown_store_falls_back_to_the_first_that_fits() {
    let stores = stores(&[
        ("{ONE}", r#"<a xmlns="urn:a"><v>one</v></a>"#),
        ("{TWO}", r#"<b xmlns="urn:b"><v>two</v></b>"#),
    ]);
    let prefixes = "xmlns:b='urn:b'";
    assert_eq!(
        stores.value(Some("{none}"), prefixes, "/b:b[1]/b:v[1]"),
        Some("two")
    );
    assert_eq!(stores.value(None, prefixes, "/b:b[1]/b:v[1]"), Some("two"));
    assert_eq!(
        stores.value(Some("{one}"), prefixes, "/b:b[1]/b:v[1]"),
        None
    );
}

#[test]
fn a_broken_store_is_not_read_and_leaves_no_trace() {
    let mut stores = stores(&[("{GOOD}", "<a><b>kept</b></a>")]);
    stores
        .add("{CUT}", b"<a><b>cut", &Limits::default(), &mut budget())
        .unwrap();
    let deep = "<a>".repeat(100) + &"</a>".repeat(100);
    let limits = Limits {
        max_depth: 10,
        ..Limits::default()
    };
    stores
        .add("{DEEP}", deep.as_bytes(), &limits, &mut budget())
        .unwrap();
    assert_eq!(stores.value(Some("{CUT}"), "", "/a[1]/b[1]"), Some("kept"));
    assert_eq!(stores.value(Some("{GOOD}"), "", "/a[1]/b[1]"), Some("kept"));
}

#[test]
fn the_item_id_comes_from_the_properties_part() {
    let properties = br#"<ds:datastoreItem xmlns:ds="http://schemas.openxmlformats.org/officeDocument/2006/customXml" ds:itemID="{ABC}"/>"#;
    let id = Stores::item_id(properties, &Limits::default(), &mut budget()).unwrap();
    assert_eq!(id.as_deref(), Some("{ABC}"));
}

#[test]
fn a_store_is_charged_to_the_tree_budget() {
    let xml = format!("<r>{}</r>", "<e/>".repeat(10_000));
    let limits = Limits {
        max_tree_bytes: 100_000,
        ..Limits::default()
    };
    let mut budget = TreeBudget::new(&limits);
    let error = Stores::default()
        .add("{S}", xml.as_bytes(), &limits, &mut budget)
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
}

#[test]
fn a_named_store_reads_only_its_own_nodes() {
    let stores = stores(&[
        ("{ONE}", "<r><v>one</v><w a='1'/></r>"),
        ("{TWO}", "<r><v>two</v><w a='2'/></r>"),
    ]);
    assert_eq!(stores.value(Some("{two}"), "", "/r[1]/v[1]"), Some("two"));
    assert_eq!(stores.value(Some("{one}"), "", "/r[1]/v[1]"), Some("one"));
    assert_eq!(stores.value(None, "", "/r[1]/w[1]/@a"), Some("1"));
    assert_eq!(stores.value(Some("{TWO}"), "", "/r[1]/w[1]/@a"), Some("2"));
}

#[test]
fn line_ends_break_only_a_multiline_control() {
    assert_eq!(displayed("one\r\ntwo\u{1}", false), vec!["onetwo"]);
    assert_eq!(displayed("one\r\ntwo", true), vec!["one", "two"]);
}

#[test]
fn many_steps_and_children_stay_linear() {
    let children = 50_000;
    let xml = format!(
        "<r>{}</r>",
        (0..children)
            .map(|index| format!("<c>{index}</c>"))
            .collect::<String>()
    );
    let stores = stores(&[("{S}", xml.as_str())]);
    for index in (1..=children).step_by(997) {
        let xpath = format!("/r[1]/c[{index}]");
        let expected = (index - 1).to_string();
        assert_eq!(
            stores.value(Some("{S}"), "", &xpath),
            Some(expected.as_str())
        );
    }
}
