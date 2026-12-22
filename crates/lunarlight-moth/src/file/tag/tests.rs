use super::*;

/// The tag `text` is.
fn tag(text: &str) -> Tag {
    Tag::read(text).unwrap()
}

#[test]
fn a_tag_is_read_as_it_is_written_strong_or_weak() {
    for written in ["\"v1\"", "W/\"v1\"", "\"\"", "W/\"\"", "\"!#~\""] {
        assert_eq!(tag(written).written(), written);
    }
    assert_ne!(tag("\"v1\""), tag("W/\"v1\""));
    assert_ne!(tag("\"v1\""), tag("\"v2\""));
}

#[test]
fn a_text_that_is_no_one_tag_is_not_read() {
    for none in [
        "",
        "v1",
        "\"v1",
        "v1\"",
        "w/\"v1\"",
        "W/v1",
        "W/",
        "\"v1\" ",
        " \"v1\"",
        "\"v1\"x",
        "\"a\"b\"",
        "\"a b\"",
        "\"a\tb\"",
        "\"a\u{7f}\"",
        "\"\u{e9}\"",
        "\"a\", \"b\"",
    ] {
        assert_eq!(Tag::read(none), None, "{none:?}");
    }
}

#[test]
fn two_tags_are_strongly_the_same_where_neither_is_weak() {
    let (strong, weak) = (tag("\"v1\""), tag("W/\"v1\""));
    assert!(strong.strongly(&strong));
    assert!(!strong.strongly(&weak));
    assert!(!weak.strongly(&strong));
    assert!(!weak.strongly(&weak));
    assert!(!strong.strongly(&tag("\"v2\"")));
}

#[test]
fn two_tags_are_weakly_the_same_where_they_say_the_same() {
    let (strong, weak) = (tag("\"v1\""), tag("W/\"v1\""));
    assert!(strong.weakly(&strong));
    assert!(strong.weakly(&weak));
    assert!(weak.weakly(&strong));
    assert!(weak.weakly(&weak));
    assert!(!strong.weakly(&tag("\"v2\"")));
    assert!(!weak.weakly(&tag("W/\"v2\"")));
}

#[test]
fn a_list_is_any_version_or_tags_parted_by_commas() {
    assert_eq!(Listed::read("*"), Some(Listed::Any));
    assert_eq!(Listed::read(" \t* \t"), Some(Listed::Any));
    let two = Some(Listed::Tags(vec![tag("\"a\""), tag("W/\"b\"")]));
    for written in [
        "\"a\", W/\"b\"",
        "\"a\",W/\"b\"",
        "\"a\" , W/\"b\"",
        " \"a\"\t,\tW/\"b\" ",
    ] {
        assert_eq!(Listed::read(written), two, "{written:?}");
    }
    assert_eq!(
        Listed::read("\"a\""),
        Some(Listed::Tags(vec![tag("\"a\"")]))
    );
    assert_eq!(Listed::read("\"\""), Some(Listed::Tags(vec![tag("\"\"")])));
}

#[test]
fn a_list_that_is_not_written_as_one_is_not_read() {
    for none in [
        "",
        " ",
        "a",
        "**",
        "*, \"a\"",
        "\"a\", *",
        "\"a\",",
        ",\"a\"",
        "\"a\",,\"b\"",
        "\"a\" \"b\"",
        "\"a\"; \"b\"",
        "\"a\", b",
    ] {
        assert_eq!(Listed::read(none), None, "{none:?}");
    }
}

#[test]
fn a_list_names_a_version_where_it_is_any_or_a_tag_of_it_is_the_same() {
    assert!(Listed::Any.names(|_| false));
    let listed = Listed::read("\"a\", \"b\"").unwrap();
    assert!(listed.names(|named| *named == tag("\"a\"")));
    assert!(listed.names(|named| *named == tag("\"b\"")));
    assert!(!listed.names(|named| *named == tag("\"c\"")));
    assert!(!listed.names(|_| false));
}
