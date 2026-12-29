use super::*;

#[test]
fn every_kind_has_its_name_and_says_what_it_means() {
    let kinds = [
        (
            Kind::TooLarge { limit: 2 },
            "too_large",
            "the file is longer than 2 bytes",
        ),
        (
            Kind::TooManyLines { limit: 2 },
            "too_many_lines",
            "the file has more than 2 lines",
        ),
        (
            Kind::TooLarge { limit: 1 },
            "too_large",
            "the file is longer than 1 byte",
        ),
        (
            Kind::TooManyLines { limit: 1 },
            "too_many_lines",
            "the file has more than 1 line",
        ),
        (
            Kind::TooDeep { limit: 80 },
            "too_deep",
            "lists and tables are nested deeper than 80",
        ),
        (Kind::NoPath, "no_path", "the path names no value"),
        (
            Kind::Mismatch,
            "mismatch",
            "the path steps into a value of another kind",
        ),
        (
            Kind::KeyExists,
            "key_exists",
            "the table has that key already",
        ),
        (
            Kind::NoSource,
            "no_source",
            "the path in the file to take from names no value",
        ),
        (
            Kind::SourceMismatch,
            "source_mismatch",
            "the path in the file to take from steps into a value of another kind",
        ),
        (
            Kind::Refused(Reason::DuplicateKey),
            "duplicate_key",
            "a key is written twice",
        ),
    ];
    for (kind, name, says) in kinds {
        assert_eq!(kind.name(), name);
        assert_eq!(kind.to_string(), says);
    }
}

#[test]
fn only_a_refusal_of_a_reader_or_a_program_carries_a_fix() {
    for kind in [
        Kind::TooLarge { limit: 1 },
        Kind::TooManyLines { limit: 1 },
        Kind::TooDeep { limit: 1 },
        Kind::NoPath,
        Kind::Mismatch,
        Kind::KeyExists,
        Kind::NoSource,
        Kind::SourceMismatch,
    ] {
        assert_eq!(kind.fix(), None, "{kind:?}");
        assert_eq!(Error::asked(kind).fix(), None, "{kind:?}");
    }
    let refused = Kind::Refused(Reason::UnknownField);
    assert_eq!(refused.fix(), Some(Reason::UnknownField.fix()));
    assert_eq!(Error::asked(refused).fix(), refused.fix());
}

#[test]
fn an_error_says_where_the_file_is_the_reason_and_nothing_where_it_is_not() {
    let placed = Error::new(Kind::TooManyLines { limit: 1 }, "a\nb\n", 2);
    assert_eq!(
        (placed.at(), placed.line(), placed.column()),
        (Some(2), Some(2), Some(1))
    );
    assert_eq!(
        placed.to_string(),
        "line 2, column 1: the file has more than 1 line"
    );
    assert_eq!(placed.reason(), Kind::TooManyLines { limit: 1 });
    assert_eq!(
        format!("{placed:?}"),
        "Error { kind: TooManyLines { limit: 1 }, at: Some(2), line: Some(2), column: Some(1), steps: None }"
    );
    let asked = Error::asked(Kind::NoPath);
    assert_eq!(
        (asked.at(), asked.line(), asked.column(), asked.path()),
        (None, None, None, None)
    );
    assert_eq!(asked.to_string(), "the path names no value");
    assert_eq!(asked.kind(), "no_path");
}

#[test]
fn a_column_counts_the_characters_of_its_line() {
    let at = |text: &str, offset: usize| {
        let error = Error::new(Kind::NoPath, text, offset);
        (error.line(), error.column())
    };
    // `é` is two bytes and one column, and `👩` four bytes and one.
    assert_eq!(at("ab\né👩x", 9), (Some(2), Some(3)));
    assert_eq!(at("ab\né👩x", 3), (Some(2), Some(1)));
    // A byte inside a character is that character's.
    assert_eq!(at("é👩x", 4), (Some(1), Some(2)));
    // Past the end, where the text ends.
    assert_eq!(at("ab\ncd", 99), (Some(2), Some(3)));
    // A line end is on the line it ends, and a lone `\r` is a character.
    assert_eq!(at("ab\r\ncd", 3), (Some(1), Some(4)));
    assert_eq!(at("ab\rcd", 4), (Some(1), Some(5)));
    assert_eq!(at("", 0), (Some(1), Some(1)));
}

#[test]
fn a_key_path_is_kept_unwritten_and_the_first_named_holds() {
    let error = Error::new(Kind::NoPath, "a = 1\n", 0).about(&["KEY"]);
    assert_eq!(error.path(), Some(["KEY".to_owned()].as_slice()));
    let again = error.clone().about(&["b", "c"]);
    assert_eq!(again.path(), error.path());
    assert_eq!(
        error.to_string(),
        "line 1, column 1: the path names no value"
    );
    assert!(format!("{error:?}").ends_with("steps: Some(1) }"));
    assert!(!format!("{error:?}").contains("KEY"));
    let asked = Error::asked(Kind::Mismatch).about(&["server", "port"]);
    assert_eq!(asked.path().map(<[String]>::len), Some(2));
    assert_eq!(
        asked.to_string(),
        "the path steps into a value of another kind"
    );
}

#[test]
fn a_message_with_its_path_names_the_setting_with_its_dots_escaped() {
    let placed = Error::new(Kind::NoPath, "a = 1\n", 2).about(&["a"]);
    assert_eq!(
        placed.with_path().to_string(),
        "line 1, column 3, setting a: the path names no value"
    );
    let asked = Error::asked(Kind::NoPath).about(&["a.b", "c\\d", "e"]);
    assert_eq!(
        asked.with_path().to_string(),
        "setting a\\.b.c\\\\d.e: the path names no value"
    );
    // The path is a name of the file's author, which no JSON holds.
    assert_eq!(
        lunarlight_said::Says::said(&placed.with_path()).json(),
        r#"{"id":"toml.placed_setting","arguments":{"line":1,"column":3,"setting":null,"fault":{"id":"toml.kind.no_path","arguments":{}}}}"#
    );
    assert_eq!(
        lunarlight_said::Says::said(&asked.with_path()).id(),
        "toml.setting"
    );
    assert_eq!(
        lunarlight_said::Says::said(&placed).id(),
        "said.joined.at_line"
    );
    // About no one setting, it says what its message says.
    let unplaced = Error::new(Kind::TooManyLines { limit: 1 }, "a\nb\n", 2);
    assert_eq!(unplaced.with_path().to_string(), unplaced.to_string());
    assert_eq!(
        Error::asked(Kind::KeyExists).with_path().to_string(),
        "the table has that key already"
    );
    // The message and `Debug` still keep it unwritten.
    assert!(!asked.to_string().contains("setting"));
    assert!(!format!("{asked:?}").contains("a.b"));
}
