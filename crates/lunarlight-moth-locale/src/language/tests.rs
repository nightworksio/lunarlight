use super::*;
use crate::languages::tests::reading;

/// What a handler takes of a request in the language `tag`.
fn language(tag: &str) -> Language {
    Language(reading(tag))
}

#[test]
fn a_page_is_told_in_one_language() {
    let hello = Sentence::plain("acme.hello", "Hello");
    let other = Sentence::plain("acme.other", "Other");
    let told = language("nl").together([&hello, &hello]);
    assert_eq!(
        (told.text, told.language.as_str()),
        (vec!["Hallo".to_owned(); 2], "nl")
    );
    // One of them is in no catalog, so neither is told in another language.
    let told = language("nl").together([&hello, &other]);
    assert_eq!(told.text, ["Hello", "Other"]);
    assert_eq!(told.language, "en");
}

#[test]
fn a_page_is_marked_with_its_language_and_its_direction() {
    for (tag, direction) in [("nl", Direction::Ltr), ("he", Direction::Rtl)] {
        let language = language(tag);
        assert_eq!(
            (language.tag().as_str(), language.direction()),
            (tag, direction)
        );
    }
}

#[test]
fn an_entity_tag_is_another_in_each_language() {
    assert_eq!(language("nl").etag("\"v7\""), "\"v7-nl\"");
    assert_eq!(language("he").etag("W/\"v7\""), "W/\"v7-he\"");
    assert_eq!(language("nl").etag("v7"), "v7-nl");
}
