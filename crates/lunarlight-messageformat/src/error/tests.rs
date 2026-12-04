use super::*;

#[test]
fn an_error_says_what_is_wrong_and_where() {
    let said = [
        (ErrorKind::TooLong, "the message is longer than 65536 bytes"),
        (
            ErrorKind::TooDeep,
            "there are over 32 messages within each other",
        ),
        (
            ErrorKind::Syntax { expected: "a name" },
            "a name should be here",
        ),
        (
            ErrorKind::VariantKeyMismatch,
            "the variant does not have one key for each selector",
        ),
        (
            ErrorKind::MissingFallbackVariant,
            "no variant is there for every other value",
        ),
        (
            ErrorKind::MissingSelectorAnnotation,
            "nothing says how to choose by this variable",
        ),
        (
            ErrorKind::DuplicateDeclaration,
            "the variable was declared or used before",
        ),
        (ErrorKind::DuplicateOptionName, "the option is there twice"),
        (
            ErrorKind::DuplicateVariant,
            "another variant has the same keys",
        ),
        (
            ErrorKind::UnresolvedVariable,
            "there is no value for the variable",
        ),
        (ErrorKind::UnknownFunction, "there is no such function"),
        (
            ErrorKind::BadSelector,
            "nothing can be chosen by this value",
        ),
        (ErrorKind::BadOperand, "the function cannot take this value"),
        (
            ErrorKind::BadOption,
            "the function cannot take these options",
        ),
        (
            ErrorKind::BadVariantKey,
            "the key is neither a number nor a plural category",
        ),
        (
            ErrorKind::UnsupportedOperation,
            "the function cannot do what its options ask",
        ),
    ];
    for (kind, words) in said {
        let error = MessageError { kind, span: 3..5 };
        assert_eq!(error.to_string(), format!("{words} (at byte 3)"));
    }
}
