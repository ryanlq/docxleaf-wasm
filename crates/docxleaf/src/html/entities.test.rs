use super::*;

#[test]
fn the_table_is_sorted_for_binary_search() {
    assert!(NAMED.windows(2).all(|pair| match pair {
        [first, second] => first.0 < second.0,
        _ => true,
    }));
}

#[test]
fn names_are_case_sensitive() {
    assert_eq!(named("Eacute"), Some('É'));
    assert_eq!(named("eacute"), Some('é'));
    assert_eq!(named("EACUTE"), None);
    assert_eq!(named("apos"), Some('\''));
}
