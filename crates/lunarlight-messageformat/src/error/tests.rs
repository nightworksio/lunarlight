use super::*;

#[test]
fn an_error_says_what_is_wrong_and_where() {
    let said = [
        ("too_long", ErrorKind::TooLong, "the message is too long"),
        (
            "too_deep",
            ErrorKind::TooDeep,
            "there are over 32 messages within each other",
        ),
        (
            "syntax_error",
            ErrorKind::Syntax { expected: "a name" },
            "a name should be here",
        ),
        (
            "variant_key_mismatch",
            ErrorKind::VariantKeyMismatch,
            "the variant does not have one key for each selector",
        ),
        (
            "missing_fallback_variant",
            ErrorKind::MissingFallbackVariant,
            "no variant is there for every other value",
        ),
        (
            "missing_selector_annotation",
            ErrorKind::MissingSelectorAnnotation,
            "nothing says how to choose by this variable",
        ),
        (
            "duplicate_declaration",
            ErrorKind::DuplicateDeclaration,
            "the variable was declared or used before",
        ),
        (
            "duplicate_option_name",
            ErrorKind::DuplicateOptionName,
            "the option is there twice",
        ),
        (
            "duplicate_variant",
            ErrorKind::DuplicateVariant,
            "another variant has the same keys",
        ),
        (
            "unresolved_variable",
            ErrorKind::UnresolvedVariable,
            "there is no value for the variable",
        ),
        (
            "unknown_function",
            ErrorKind::UnknownFunction,
            "there is no such function",
        ),
        (
            "bad_selector",
            ErrorKind::BadSelector,
            "nothing can be chosen by this value",
        ),
        (
            "bad_operand",
            ErrorKind::BadOperand,
            "the function cannot take this value",
        ),
        (
            "bad_option",
            ErrorKind::BadOption,
            "the function cannot take these options",
        ),
        (
            "bad_variant_key",
            ErrorKind::BadVariantKey,
            "the key is neither a number nor a plural category",
        ),
        (
            "unsupported_operation",
            ErrorKind::UnsupportedOperation,
            "the function cannot do what its options ask",
        ),
    ];
    for (name, kind, words) in said {
        assert_eq!(kind.name(), name);
        let error = MessageError {
            reason: kind,
            span: 3..5,
        };
        assert_eq!(error.to_string(), format!("{words} (at byte 3)"));
    }
}

#[test]
fn a_function_answers_with_every_kind_but_the_reader_s_and_the_formatter_s() {
    let names: Vec<&str> = FunctionErrorKind::ALL
        .iter()
        .map(|kind| kind.name())
        .collect();
    assert_eq!(
        names,
        [
            "too_long",
            "too_deep",
            "variant_key_mismatch",
            "missing_fallback_variant",
            "missing_selector_annotation",
            "duplicate_declaration",
            "duplicate_option_name",
            "duplicate_variant",
            "unresolved_variable",
            "unknown_function",
            "bad_selector",
            "bad_operand",
            "bad_option",
            "bad_variant_key",
            "unsupported_operation",
        ]
    );
    for kind in FunctionErrorKind::ALL {
        let message = ErrorKind::from(kind);
        assert_eq!(message, kind.kind());
        assert_eq!(message.name(), kind.name());
        assert_eq!(kind.to_string(), message.to_string());
    }
}
