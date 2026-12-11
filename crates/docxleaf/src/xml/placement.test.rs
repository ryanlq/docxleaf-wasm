use super::SCHEMA_NAMES;

#[test]
fn schema_names_are_sorted_and_unique() {
    assert!(SCHEMA_NAMES.windows(2).all(|pair| pair[0] < pair[1]));
}
