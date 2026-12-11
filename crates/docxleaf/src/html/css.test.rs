use super::*;

fn sheet(css: &str) -> Sheet {
    let mut sheet = Sheet::default();
    sheet.add(css);
    sheet
}

#[test]
fn the_most_specific_rule_wins() {
    let sheet = sheet("#main { display: block } p.note { display: none } .note { display: block }");
    assert_eq!(sheet.display("p", Some("note"), None), Some(Display::None));
    assert_eq!(
        sheet.display("div", Some("note"), None),
        Some(Display::Shown)
    );
    assert_eq!(
        sheet.display("p", Some("note"), Some("main")),
        Some(Display::Shown)
    );
    assert_eq!(sheet.display("p", None, None), None);
}

#[test]
fn a_later_rule_of_equal_weight_wins() {
    let sheet = sheet(".a { display: none } .b { display: block }");
    assert_eq!(sheet.display("p", Some("a b"), None), Some(Display::Shown));
    let sheet = self::sheet(".b { display: block } .a { display: none }");
    assert_eq!(sheet.display("p", Some("a b"), None), Some(Display::None));
}

#[test]
fn comments_at_rules_and_complex_selectors_are_skipped() {
    let sheet = sheet(concat!(
        "/* .a { display: none } */",
        "@media print { .b { display: none } }",
        "div .c, .d:hover, .e { display: none }",
    ));
    assert_eq!(sheet.display("p", Some("a"), None), None);
    assert_eq!(sheet.display("p", Some("b"), None), None);
    assert_eq!(sheet.display("p", Some("c"), None), None);
    assert_eq!(sheet.display("p", Some("d"), None), None);
    assert_eq!(sheet.display("p", Some("e"), None), Some(Display::None));
}

#[test]
fn the_last_display_declaration_counts() {
    assert_eq!(
        display_of("display: none; color: red; DISPLAY : Block"),
        Some(Display::Shown)
    );
    assert_eq!(display_of("color: red"), None);
}
