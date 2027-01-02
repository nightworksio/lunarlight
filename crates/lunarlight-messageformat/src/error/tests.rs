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
            ErrorKind::Syntax {
                expected: Expected::Name,
            },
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
            "the key is none the selector chooses by",
        ),
        (
            "unsupported_operation",
            ErrorKind::UnsupportedOperation,
            "the function cannot do what its options ask",
        ),
    ];
    let starts = Starts::of("a\nbc\nd");
    for (name, kind, words) in said {
        assert_eq!(kind.name(), name);
        let error = MessageError::new(kind, &(3..5), &starts);
        assert_eq!(error.to_string(), format!("line 2: {words}"));
        assert_eq!(error.place(), Place::at(3, 2));
        assert_eq!(error.span(), 3..5);
    }
}

#[test]
fn an_error_is_on_the_line_of_its_first_byte() {
    let text = "{a}\r\n{b}\r{c}\n{";
    let errors = Message::parse(text, crate::Syntax::One).unwrap_err();
    let places: Vec<_> = errors
        .iter()
        .map(|error| (error.place().line(), error.span()))
        .collect();
    assert_eq!(places, [(4, 14..14)]);
    let message = Message::parse(
        ".local $a = {1}\n.local $a = {2}\n{{x}}",
        crate::Syntax::Two,
    );
    let errors = message.unwrap_err();
    assert_eq!(errors[0].kind(), "duplicate_declaration");
    assert_eq!(errors[0].place().line(), 2);
    let message = Message::parse("x\n{$a}", crate::Syntax::Two).unwrap();
    let written =
        crate::Formatter::new("en".parse().unwrap()).format(&message, &crate::Arguments::new());
    assert_eq!(written.errors[0].kind(), "unresolved_variable");
    assert_eq!(written.errors[0].place(), Place::at(2, 2));
}

#[test]
fn a_function_answers_with_mf2_s_five_kinds_of_a_function_s_error() {
    let names: Vec<&str> = FunctionErrorKind::ALL
        .iter()
        .map(|kind| kind.name())
        .collect();
    assert_eq!(
        names,
        [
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
        assert_eq!(FunctionErrorKind::named(kind.name()), Some(kind));
    }
    // A kind of a message's own errors is none a function gives.
    assert_eq!(FunctionErrorKind::named("syntax_error"), None);
}

#[test]
fn what_should_be_there_has_a_name_and_a_message() {
    let said = Expected::ALL.map(|expected| (expected.name(), expected.to_string()));
    let as_pairs: Vec<(&str, &str)> = said
        .iter()
        .map(|(name, words)| (*name, words.as_str()))
        .collect();
    assert_eq!(
        as_pairs,
        [
            ("argument_name", "the name of an argument"),
            ("comma_or_close", ", or }"),
            ("type", "a type"),
            ("comma_and_cases", ", and the cases"),
            (
                "plural_or_select",
                "plural or select, which replaced choice,"
            ),
            ("number_under_hundred", "a number under 100"),
            ("number", "a number"),
            ("case_or_close", "a case, or }"),
            ("nested", "a message in { and }"),
            ("close", "}"),
            ("end", "the end of the message"),
            (
                "declaration_or_pattern",
                "a declaration, or a pattern in {{ and }}"
            ),
            ("variable", "a variable"),
            ("space", "white space"),
            ("equals", "="),
            ("expression", "an expression in { and }"),
            ("space_and_variable", "white space and a variable"),
            ("space_and_variant", "white space and a variant"),
            ("space_or_pattern", "white space, or a pattern in {{ and }}"),
            ("escape", "a \\ before this character, or another character"),
            ("close_pattern", "}}"),
            ("function", "a function"),
            ("name", "a name"),
            ("value", "a value"),
            ("close_quote", "the | after a value"),
        ]
    );
    for expected in Expected::ALL {
        let kind = ErrorKind::Syntax { expected };
        assert_eq!(kind.to_string(), format!("{expected} should be here"));
    }
}
