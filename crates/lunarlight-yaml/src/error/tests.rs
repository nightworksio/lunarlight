use super::*;

#[test]
fn each_kind_has_a_name_and_a_message() {
    let kinds = [
        (Kind::Syntax, "syntax", "the text is not YAML"),
        (Kind::Empty, "empty", "the text holds no document"),
        (
            Kind::Documents,
            "documents",
            "the text holds more than one document",
        ),
        (Kind::Tag, "tag", "a value is written with a tag"),
        (Kind::MergeKey, "merge_key", "a mapping has a merge key"),
        (Kind::Key, "key", "a key is not a scalar"),
        (
            Kind::DuplicateKey,
            "duplicate_key",
            "a mapping has a key twice",
        ),
        (
            Kind::Alias,
            "alias",
            "an alias names the value it is inside",
        ),
        (
            Kind::Overflow,
            "overflow",
            "an integer is larger than 64 bits hold",
        ),
        (
            Kind::TooLarge { limit: 3 },
            "too_large",
            "the text is longer than 3 bytes",
        ),
        (
            Kind::TooDeep { limit: 2 },
            "too_deep",
            "the text nests deeper than 2 once its aliases are expanded",
        ),
        (
            Kind::TooMany { limit: 5 },
            "too_many",
            "the text holds more than 5 values once its aliases are expanded",
        ),
        (
            Kind::TooLong { limit: 7 },
            "too_long",
            "the values say more than 7 bytes once the aliases are expanded",
        ),
        (
            Kind::TooLarge { limit: 1 },
            "too_large",
            "the text is longer than 1 byte",
        ),
        (
            Kind::TooMany { limit: 1 },
            "too_many",
            "the text holds more than 1 value once its aliases are expanded",
        ),
        (
            Kind::TooLong { limit: 1 },
            "too_long",
            "the values say more than 1 byte once the aliases are expanded",
        ),
        (
            Kind::Layout,
            "layout",
            "the item cannot be added or taken out with the rest as it is",
        ),
        (
            Kind::LongKey,
            "long_key",
            "a key to add is too long to be read back as one",
        ),
    ];
    for (kind, name, message) in kinds {
        assert_eq!(kind.name(), name);
        assert_eq!(kind.to_string(), message);
        // A text longer than is read is said as every reader says it.
        let id = match name {
            "too_large" => "said.refused.text_too_long".to_owned(),
            _ => format!("yaml.kind.{name}"),
        };
        assert_eq!(lunarlight_said::Says::said(&kind).id(), id);
    }
}

#[test]
fn an_error_is_a_kind_a_byte_and_a_line() {
    let error = Error::new(Kind::DuplicateKey, "a: 1\r\nb: 2\ra: 3", 12);
    assert_eq!(error.reason(), Kind::DuplicateKey);
    assert_eq!(error.at(), 12);
    assert_eq!(
        error.line(),
        3,
        "\\r\\n is one line end, and a lone \\r is one"
    );
    assert_eq!(error.to_string(), "line 3: a mapping has a key twice");
    assert_eq!(
        format!("{error:?}"),
        "Error { kind: DuplicateKey, at: 12, line: 3 }"
    );
}

#[test]
fn an_error_never_holds_a_part_of_the_text() {
    let text = "password: hunter2\npassword: hunter3\n";
    let error = Error::new(Kind::DuplicateKey, text, 18);
    for shown in [
        error.to_string(),
        format!("{error:?}"),
        format!("{error:#?}"),
    ] {
        assert!(!shown.contains("hunter"), "{shown}");
        assert!(!shown.contains("password"), "{shown}");
    }
}

#[test]
fn an_error_is_an_error_that_compares_and_copies() {
    let error = Error::new(Kind::TooMany { limit: 1 }, "[a, b]", 4);
    let same: &dyn std::error::Error = &error;
    assert_eq!(same.to_string(), error.to_string());
    assert_eq!(error.clone(), error);
    assert_ne!(error, Error::new(Kind::TooMany { limit: 2 }, "[a, b]", 4));
    assert_ne!(error, Error::new(Kind::TooMany { limit: 1 }, "[a, b]", 1));
}
