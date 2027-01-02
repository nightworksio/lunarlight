use super::*;

#[test]
fn every_kind_is_named_as_a_vector_spells_it() {
    use CallKind as C;
    use DeclarationKind as D;
    use ImportKind as I;

    assert_eq!(
        [
            D::Module,
            D::Class,
            D::Struct,
            D::Interface,
            D::Trait,
            D::Enum,
            D::Case,
            D::Implementation,
            D::Function,
            D::Method,
            D::Property,
            D::Constant,
            D::Variable,
            D::Type,
            D::Macro,
        ]
        .map(D::name),
        [
            "module",
            "class",
            "struct",
            "interface",
            "trait",
            "enum",
            "case",
            "implementation",
            "function",
            "method",
            "property",
            "constant",
            "variable",
            "type",
            "macro",
        ]
    );
    assert_eq!(
        [
            ParentKind::Extends,
            ParentKind::Implements,
            ParentKind::Uses
        ]
        .map(ParentKind::name),
        ["extends", "implements", "uses"]
    );
    assert_eq!(
        [
            C::Function,
            C::Method,
            C::Static,
            C::New,
            C::Macro,
            C::Element,
            C::Construct,
            C::Directive,
        ]
        .map(C::name),
        [
            "function",
            "method",
            "static",
            "new",
            "macro",
            "element",
            "construct",
            "directive",
        ]
    );
    assert_eq!(
        [ExitKind::Return, ExitKind::Throw].map(ExitKind::name),
        ["return", "throw"]
    );
    assert_eq!(
        [I::Name, I::Function, I::Constant, I::Everything, I::Effects,].map(I::name),
        ["name", "function", "constant", "everything", "effects"]
    );
    assert_eq!(
        [
            ErrorKind::Syntax,
            ErrorKind::Refused,
            ErrorKind::NestingTooDeep,
            ErrorKind::UnreadableToken,
            ErrorKind::UnknownLanguage,
        ]
        .map(ErrorKind::name),
        [
            "syntax",
            "refused",
            "nesting_too_deep",
            "unreadable_token",
            "unknown_language",
        ]
    );
}

#[test]
fn an_error_answers_its_kind_its_message_and_its_place() {
    let at = Location {
        start: 0,
        end: 0,
        position: lunarlight_lines::Position::new(1, 1),
    };
    let error = Error::new(
        ErrorKind::Syntax,
        Reason::parser("the string is not closed"),
        at,
    );
    assert_eq!(
        (error.kind(), error.unread(), error.parser_code()),
        ("syntax", ErrorKind::Syntax, None)
    );
    assert_eq!(error.to_string(), "the string is not closed");
    assert_eq!(error.reason().to_string(), error.to_string());
    assert_eq!(error.at(), &at);
}

#[test]
fn a_credential_a_parser_quotes_is_withheld_wherever_its_error_is_shown() {
    let at = Location {
        start: 0,
        end: 0,
        position: lunarlight_lines::Position::new(1, 1),
    };
    let said = "unexpected token in postgres://app:hunter2@db/app";
    let error = Error::new(ErrorKind::Syntax, Reason::parser(said), at);
    for shown in [
        error.to_string(),
        format!("{error:?}"),
        error.reason().to_string(),
        format!("{:?}", error.reason()),
    ] {
        assert!(!shown.contains("hunter2"), "{shown}");
        assert!(shown.contains("unexpected token"), "{shown}");
    }
    let Reason::Parser(words) = error.reason() else {
        panic!("a parser's refusal is held as one");
    };
    assert_eq!(words.as_str(), error.to_string());
}

#[test]
fn each_reason_says_what_is_wrong() {
    for (reason, said) in [
        (Reason::UnclosedComment, "nothing closes this comment"),
        (Reason::UnclosedEcho, "nothing closes this echo"),
        (Reason::UnclosedDirective, "nothing closes this directive"),
        (Reason::UnclosedVerbatim, "nothing closes this `@verbatim`"),
        (Reason::UnclosedPhp, "nothing closes this `@php`"),
        (Reason::UnclosedTag, "nothing closes this tag"),
        (Reason::Unclosed, "nothing closes this"),
        (Reason::TooDeep, "the code is nested too deep to be read"),
        (
            Reason::TooDeepFromHere,
            "the code is nested too deep, and is not read from here on",
        ),
        (
            Reason::Language,
            "the block is in a language that is not read",
        ),
        (Reason::Expression, "the expression cannot be read"),
    ] {
        assert_eq!(reason.to_string(), said);
    }
}
