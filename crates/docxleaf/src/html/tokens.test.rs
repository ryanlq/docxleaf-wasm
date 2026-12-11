use super::*;

fn tokens(text: &str) -> Vec<Token<'_>> {
    Tokens::new(text).collect()
}

fn start(name: &str, attributes: &[(&str, &str)]) -> Token<'static> {
    Token::Start(Tag {
        name: name.to_string(),
        attributes: attributes
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect(),
    })
}

#[test]
fn tags_lower_their_names_and_keep_the_first_duplicate_attribute() {
    assert_eq!(
        tokens(r#"<P Class="a" class='b' hidden data-x=y>hi</P>"#),
        vec![
            start("p", &[("class", "a"), ("hidden", ""), ("data-x", "y")]),
            Token::Text("hi"),
            Token::End("p".to_string()),
        ]
    );
}

#[test]
fn comments_and_declarations_are_skipped() {
    assert_eq!(
        tokens("<!DOCTYPE html><!-- <p>no</p> --><?xml x?>yes"),
        vec![Token::Text("yes")]
    );
}

#[test]
fn raw_text_runs_to_its_own_end_tag() {
    assert_eq!(
        tokens("<script>if (a < b) { x = '</p>'; }</SCRIPT>after"),
        vec![
            start("script", &[]),
            Token::Text("if (a < b) { x = '</p>'; }"),
            Token::End("script".to_string()),
            Token::Text("after"),
        ]
    );
}

#[test]
fn a_stray_angle_bracket_is_text() {
    let text: String = tokens("a < b <3")
        .into_iter()
        .filter_map(|token| match token {
            Token::Text(text) => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(text, "a < b <3");
}

#[test]
fn entities_decode_by_name_and_number() {
    assert_eq!(
        decode_entities("&lt;&#65;&#x42;&#150;&nbsp;&AElig;&bogus;&amp"),
        "<AB\u{2013}\u{a0}Æ&bogus;&amp"
    );
}

#[test]
fn a_null_or_out_of_range_reference_becomes_a_replacement() {
    assert_eq!(
        decode_entities("&#0;&#x110000;&#x0E;&#31;"),
        "\u{fffd}\u{fffd}\u{fffd}\u{fffd}"
    );
}

#[test]
fn an_overlong_number_is_one_replacement() {
    assert_eq!(
        decode_entities("&#1234567890123;x&#x00000000000041;"),
        "\u{fffd}xA"
    );
}
