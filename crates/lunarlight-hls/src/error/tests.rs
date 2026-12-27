use super::*;

/// Each kind's name and message, and an error of it on line 2.
fn held(kinds: &[(Kind, &str, &str)]) {
    for &(kind, name, message) in kinds {
        assert_eq!(kind.name(), name);
        assert_eq!(kind.to_string(), message);
        let id = format!("hls.kind.{name}");
        assert_eq!(lunarlight_said::Says::said(&kind).id(), id);
        let error = Error::new(kind, "#EXTM3U\nx", 8);
        assert_eq!(error.kind(), name);
        assert_eq!(error.reason(), kind);
        assert_eq!(error.to_string(), format!("line 2: {message}"));
    }
}

#[test]
fn each_reading_kind_has_a_name_and_a_message_without_the_playlist() {
    held(&[
        (
            Kind::TooLarge { limit: 4 },
            "too_large",
            "the playlist is longer than 4 bytes",
        ),
        (
            Kind::TooManyLines { limit: 5 },
            "too_many_lines",
            "the playlist has more than 5 lines",
        ),
        (
            Kind::TooExpanded { limit: 6 },
            "too_expanded",
            "the playlist's variables add more than 6 bytes to it",
        ),
        (
            Kind::TooLarge { limit: 1 },
            "too_large",
            "the playlist is longer than 1 byte",
        ),
        (
            Kind::TooManyLines { limit: 1 },
            "too_many_lines",
            "the playlist has more than 1 line",
        ),
        (
            Kind::TooExpanded { limit: 1 },
            "too_expanded",
            "the playlist's variables add more than 1 byte to it",
        ),
        (Kind::Encoding, "encoding", "the playlist is not UTF-8"),
        (
            Kind::ByteOrderMark,
            "byte_order_mark",
            "the playlist opens with a byte order mark",
        ),
        (
            Kind::ControlCharacter,
            "control_character",
            "the playlist holds a control character",
        ),
        (
            Kind::NotAPlaylist,
            "not_a_playlist",
            "the text does not open with #EXTM3U",
        ),
        (
            Kind::BadTag,
            "bad_tag",
            "the tag's value is not in its form",
        ),
        (
            Kind::BadAttributes,
            "bad_attributes",
            "the tag's attribute list is not well formed",
        ),
        (
            Kind::RepeatedAttribute,
            "repeated_attribute",
            "the tag names an attribute twice",
        ),
        (
            Kind::RepeatedTag,
            "repeated_tag",
            "the tag may appear only once",
        ),
        (
            Kind::MixedKinds,
            "mixed_kinds",
            "the playlist mixes multivariant and media playlist tags",
        ),
        (
            Kind::VariantWithoutAddress,
            "variant_without_address",
            "the variant is not followed by its address",
        ),
        (
            Kind::UnquotedAddress,
            "unquoted_address",
            "the address is not a quoted string",
        ),
        (Kind::EmptyAddress, "empty_address", "the address is empty"),
    ]);
}

#[test]
fn each_variable_and_rewrite_kind_has_a_name_and_a_message() {
    held(&[
        (
            Kind::BadDefine,
            "bad_define",
            "the variable is not defined as RFC 8216 asks",
        ),
        (
            Kind::RepeatedVariable,
            "repeated_variable",
            "the variable is defined twice",
        ),
        (
            Kind::UndefinedVariable,
            "undefined_variable",
            "the variable is not defined before it",
        ),
        (
            Kind::UnimportedVariable,
            "unimported_variable",
            "the variable is not in the multivariant playlist",
        ),
        (
            Kind::MissingQueryParameter,
            "missing_query_parameter",
            "the playlist's address has no value for the parameter",
        ),
        (
            Kind::BadQueryParameter,
            "bad_query_parameter",
            "the parameter's value cannot be a variable's",
        ),
        (
            Kind::RelativeBase,
            "relative_base",
            "the playlist's address has no scheme",
        ),
        (
            Kind::BadReplacement,
            "bad_replacement",
            "the new address would not read back as itself",
        ),
    ]);
}

#[test]
fn an_error_says_where_and_never_what() {
    let error = Error::new(Kind::EmptyAddress, "#EXTM3U\n#EXT\nseg?token=hush", 13);
    assert_eq!((error.at(), error.line()), (13, 3));
    let shown = format!("{error:?}");
    assert_eq!(shown, "Error { kind: EmptyAddress, at: 13, line: 3 }");
    assert!(!shown.contains("hush"));
}
