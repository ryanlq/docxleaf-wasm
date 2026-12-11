use super::*;

fn shown(value: &str, picture: &str) -> String {
    match Moment::parse(value).unwrap().format(picture, true) {
        Formatted::Text(text) => text,
        Formatted::NeedsNames => panic!("needs names"),
    }
}

#[test]
fn word_pictures_format_as_word_shows_them() {
    let day = "2026-10-22T00:00:00Z";
    assert_eq!(shown(day, "ddd d MMM yyyy"), "Thu 22 Oct 2026");
    assert_eq!(shown(day, "dddd, d MMMM yyyy"), "Thursday, 22 October 2026");
    assert_eq!(shown(day, "'Day' d 'of' MMMM"), "Day 22 of October");
    assert_eq!(shown("2026-10-22", "yyyy-MM-dd"), "2026-10-22");
    assert_eq!(shown("2026-10-22T15:05:00Z", "h:mm am/pm"), "3:05 PM");
    assert_eq!(shown("2026-10-22T12:05:00Z", "h:mm AM/PM"), "12:05 PM");
    assert_eq!(shown("2026-10-22T00:05:00Z", "hh:mm am/pm"), "12:05 AM");
    assert_eq!(shown("2026-10-22T15:05:00Z", "HH:mm"), "15:05");
    assert_eq!(shown("2001-02-03T04:05:06", "d/M/yy H:m:s"), "3/2/01 4:5:6");
}

#[test]
fn the_stored_time_is_read_as_written() {
    assert_eq!(shown("2026-10-22T00:00:00+09:00", "d MMM"), "22 Oct");
    assert_eq!(shown("2026-10-22T12:05:00-05:00", "h:mm AM/PM"), "12:05 PM");
    assert_eq!(shown("2026-10-22T12:05:00.250Z", "HH:mm"), "12:05");
    assert!(Moment::parse("2026-10-22T12:05:00+0900").is_none());
}

#[test]
fn a_long_picture_is_read_in_one_pass() {
    for picture in [
        "x".repeat(4000),
        ",".repeat(4000),
        "d".repeat(4000),
        "dx".repeat(2000),
    ] {
        SCANNED.with(|scanned| scanned.set(0));
        let moment = Moment::parse("2026-10-22").unwrap();
        let _ = moment.format(&picture, true);
        let scanned = SCANNED.with(std::cell::Cell::get);
        assert!(scanned <= picture.len(), "{scanned} for {}", picture.len());
    }
}

#[test]
fn only_real_dates_parse() {
    for value in [
        "not-a-date",
        "2026-13-45",
        "",
        "2026-02-29",
        "2026-10-22T24:00:00",
        "2026-10-22T10:00:00+1",
    ] {
        assert!(Moment::parse(value).is_none(), "{value}");
    }
    assert!(Moment::parse("2024-02-29").is_some());
}

#[test]
fn names_need_english_and_numbers_do_not() {
    let moment = Moment::parse("2026-10-22").unwrap();
    assert_eq!(moment.format("d MMMM yyyy", false), Formatted::NeedsNames);
    assert_eq!(moment.format("h:mm am/pm", false), Formatted::NeedsNames);
    assert_eq!(
        moment.format("dd.MM.yyyy", false),
        Formatted::Text("22.10.2026".to_string())
    );
}

#[test]
fn english_is_known_by_tag_or_number() {
    for language in ["en-AU", "en", "EN-us", "0409", "0c09"] {
        assert!(is_english(language), "{language}");
    }
    for language in ["de-DE", "eng", "0407", "fr"] {
        assert!(!is_english(language), "{language}");
    }
}
