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
