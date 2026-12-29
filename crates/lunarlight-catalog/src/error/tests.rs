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
    for (error, english, with_path) in [
        (
            missing(&path, Some(7)),
            "en.toml:7: this key is needed and not there",
            "en.toml:7: tag.note: this key is needed and not there",
        ),
        (
            missing(&path, None),
            "en.toml: this key is needed and not there",
            "en.toml: tag.note: this key is needed and not there",
        ),
        (
            missing(&[], Some(7)),
            "en.toml:7: this key is needed and not there",
            "en.toml:7: this key is needed and not there",
        ),
        (
            missing(&[], None),
            "en.toml: this key is needed and not there",
            "en.toml: this key is needed and not there",
        ),
    ] {
        assert_eq!(error.to_string(), english);
        assert_eq!(error.with_path().to_string(), with_path);
    }
    assert_eq!(
        missing(&path, Some(7)).said().json(),
        r#"{"id":"catalog.placed.line","arguments":{"file":"en.toml","line":7,"what":{"id":"catalog.kind.missing_key","arguments":{}}}}"#
    );
    assert_eq!(
        missing(&path, Some(7)).with_path().said().json(),
        r#"{"id":"catalog.placed.line","arguments":{"file":"en.toml","line":7,"what":{"id":"catalog.placed.path","arguments":{"path":null,"what":{"id":"catalog.kind.missing_key","arguments":{}}}}}}"#
    );
}

/// A `.` or a `\` within a key is written behind a `\`, so the path reads
/// back as the steps it is.
#[test]
fn a_path_is_written_as_toml_writes_one() {
    let path = ["a.b".to_owned(), "c\\d".to_owned(), "e".to_owned()];
    let error = Error::new(ErrorKind::BadName, "nl.toml", &path, Some(1));
    assert_eq!(
        error.with_path().to_string(),
        r"nl.toml:1: a\.b.c\\d.e: this is no name of a part of an id or of an argument"
    );
    assert_eq!(error.path(), path);
}

/// What a log takes with `{:?}` is the kind, the file, the line and how
/// many steps the path has, and never a key the file's author wrote.
#[test]
fn debug_leaves_the_path_out() {
    let path = ["sk_live_abc".to_owned(), "message".to_owned()];
    let error = Error::new(ErrorKind::UnknownKey, "nl.toml", &path, Some(3));
    assert_eq!(
        format!("{error:?}"),
        r#"Error { kind: UnknownKey, file: "nl.toml", line: Some(3), steps: 2 }"#
    );
}
