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
}

#[test]
fn an_error_answers_its_code_its_message_and_its_place() {
    let at = Location {
        start: 0,
        end: 0,
        position: lunarlight_lines::Position::new(1, 1),
    };
    let error = Error {
        code: "unclosed",
        message: "the string is not closed".to_owned(),
        at,
    };
    assert_eq!(error.kind(), "unclosed");
    assert_eq!(error.message(), "the string is not closed");
    assert_eq!(error.at(), &at);
}
