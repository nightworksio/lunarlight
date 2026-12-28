use lunarlight_said::Says as _;

use super::*;

#[test]
fn each_kind_is_a_message_of_its_name() {
    let kinds = [
        (ErrorKind::NoFile, "the catalog has no such file"),
        (
            ErrorKind::BadLanguage,
            "it is named after no language as its tag is written",
        ),
        (ErrorKind::UnknownKey, "nothing reads this key here"),
        (ErrorKind::MissingKey, "this key is needed and not there"),
        (
            ErrorKind::WrongType,
            "the value is of another type than its key takes",
        ),
        (
            ErrorKind::BadName,
            "this is no name of a part of an id or of an argument",
        ),
        (
            ErrorKind::UnknownWord,
            "the word is none of those its key takes",
        ),
        (
            ErrorKind::RepeatedFile,
            "the code of another entry is written to this file",
        ),
        (
            ErrorKind::TooManyMessages { limit: 5 },
            "it holds more than 5 messages",
        ),
    ];
    for (kind, english) in kinds {
        assert_eq!(kind.to_string(), english);
        assert_eq!(kind.said().id(), format!("catalog.kind.{}", kind.name()));
    }
    let toml = lunarlight_toml::Toml::read("a =", lunarlight_toml::Limits::new()).unwrap_err();
    let kind = ErrorKind::Toml(toml.reason());
    assert_eq!(
        kind.to_string(),
        format!("it is not read as TOML ({})", kind.name())
    );
    assert_eq!(kind.said().id(), "catalog.kind.toml");
}

#[test]
fn an_error_says_where_as_far_as_it_is_known() {
    let path = ["tag".to_owned(), "note".to_owned()];
    let missing = |path: &[String], line| Error::new(ErrorKind::MissingKey, "en.toml", path, line);
    for (error, english) in [
        (
            missing(&path, Some(7)),
            "en.toml:7: tag.note: this key is needed and not there",
        ),
        (
            missing(&path, None),
            "en.toml: tag.note: this key is needed and not there",
        ),
        (
            missing(&[], Some(7)),
            "en.toml:7: this key is needed and not there",
        ),
        (
            missing(&[], None),
            "en.toml: this key is needed and not there",
        ),
    ] {
        assert_eq!(error.to_string(), english);
    }
    assert_eq!(
        missing(&path, Some(7)).said().json(),
        r#"{"id":"catalog.placed.line","arguments":{"file":"en.toml","line":7,"what":{"id":"catalog.placed.path","arguments":{"path":"tag.note","what":{"id":"catalog.kind.missing_key","arguments":{}}}}}}"#
    );
}
