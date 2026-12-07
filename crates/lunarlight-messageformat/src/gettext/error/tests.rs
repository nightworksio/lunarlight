use super::*;

#[test]
fn each_kind_has_a_name_and_says_what_is_wrong() {
    let kinds = [
        (
            PluralFormsErrorKind::TooLong,
            "too_long",
            "the plural forms are longer than 1024 bytes",
        ),
        (
            PluralFormsErrorKind::TooMany,
            "too_many",
            "the expression has more than 256 nodes",
        ),
        (
            PluralFormsErrorKind::TooDeep,
            "too_deep",
            "more than 32 parentheses, `!` and `?` are open at once",
        ),
        (
            PluralFormsErrorKind::TooLarge,
            "too_large",
            "the number is too large",
        ),
        (
            PluralFormsErrorKind::Syntax {
                expected: "an operand",
            },
            "syntax_error",
            "an operand should be here",
        ),
        (
            PluralFormsErrorKind::FormsOutOfRange,
            "forms_out_of_range",
            "nplurals is not from 1 to 6",
        ),
        (
            PluralFormsErrorKind::UnknownField,
            "unknown_field",
            "the field is neither nplurals nor plural",
        ),
        (
            PluralFormsErrorKind::DuplicateField,
            "duplicate_field",
            "the field is there twice",
        ),
        (
            PluralFormsErrorKind::MissingNplurals,
            "missing_nplurals",
            "nplurals is missing",
        ),
        (
            PluralFormsErrorKind::MissingPlural,
            "missing_plural",
            "plural is missing",
        ),
    ];
    for (kind, name, said) in kinds {
        assert_eq!(kind.name(), name);
        assert_eq!(kind.to_string(), said);
        let error = PluralFormsError {
            reason: kind,
            span: 7..9,
        };
        assert_eq!(error.to_string(), format!("{said} (at byte 7)"));
        assert_eq!(error.reason(), kind);
    }
}

#[test]
fn an_expression_without_a_value_says_why() {
    let division = EvaluationError::DivisionByZero;
    assert_eq!(division.kind(), "division_by_zero");
    assert_eq!(division.to_string(), "the expression divides by zero");
    let deep = EvaluationError::TooDeep;
    assert_eq!(deep.kind(), "too_deep");
    assert_eq!(
        deep.to_string(),
        "the expression is more than 100 nodes deep"
    );
}
