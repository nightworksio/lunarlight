//! The names what crosses between a Worker and the object it reaches is told
//! by: what a statement answers with, which side an error failed on, and
//! what a column the storage would not read held.
//!
//! A call to an object carries JavaScript's values, so an error crosses as
//! its parts, and is made again on the Worker's side as the object made it.
//! Each part is named as `store` names it.

use lunarlight_store::{Answers, FailedKind, Unreadable};

/// The name of what a statement answers with, as it crosses.
pub(crate) const fn answers_name(answers: Answers) -> &'static str {
    match answers {
        Answers::Rows => "rows",
        Answers::Changes => "changes",
    }
}

/// What a statement answers with, of the name it crossed with.
pub(crate) fn answers_named(name: &str) -> Option<Answers> {
    [Answers::Rows, Answers::Changes]
        .into_iter()
        .find(|answers| answers_name(*answers) == name)
}

/// The side an error failed on, of the name it crossed with.
///
/// One this side does not know of was made by another version of the store,
/// and is told as a store that could not be reached, which may answer once
/// both are the same again.
pub(crate) fn failed_named(name: &str) -> FailedKind {
    let known = [
        FailedKind::Unavailable,
        FailedKind::Refused,
        FailedKind::Unaddressed,
        FailedKind::Foreign,
        FailedKind::Standby,
    ];
    let failed = known.into_iter().find(|failed| failed.name() == name);
    failed.unwrap_or(FailedKind::Unavailable)
}

/// The type a column held, where it held a type the store reads none of.
pub(crate) fn typed(held: &Unreadable) -> Option<&str> {
    match held {
        Unreadable::Type(typed) => Some(typed),
        _ => None,
    }
}

/// What a column held, of the name it crossed with and its type, or `None`
/// where this side knows of no such kind.
pub(crate) fn held_named(name: &str, typed: Option<String>) -> Option<Unreadable> {
    match (name, typed) {
        ("type", Some(typed)) => Some(Unreadable::Type(typed)),
        (name, _) => [
            Unreadable::Fraction,
            Unreadable::TextNotUtf8,
            Unreadable::Rounded,
        ]
        .into_iter()
        .find(|held| held.name() == name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_statement_answers_with_crosses_by_its_name() {
        for answers in [Answers::Rows, Answers::Changes] {
            assert_eq!(answers_named(answers_name(answers)), Some(answers));
        }
        assert_eq!(answers_name(Answers::Rows), "rows");
        assert_eq!(answers_name(Answers::Changes), "changes");
        for name in ["", "Rows", "row", "count"] {
            assert_eq!(answers_named(name), None, "{name}");
        }
    }

    #[test]
    fn the_side_an_error_failed_on_crosses_by_its_name() {
        for failed in [
            FailedKind::Unavailable,
            FailedKind::Refused,
            FailedKind::Unaddressed,
            FailedKind::Foreign,
            FailedKind::Standby,
        ] {
            assert_eq!(failed_named(failed.name()), failed);
        }
        for name in ["", "gone", "Refused"] {
            assert_eq!(failed_named(name), FailedKind::Unavailable, "{name}");
        }
    }

    #[test]
    fn what_a_column_held_crosses_by_its_name_and_its_type() {
        for held in [
            Unreadable::Fraction,
            Unreadable::TextNotUtf8,
            Unreadable::Rounded,
            Unreadable::Type("numeric".to_owned()),
        ] {
            let typed = typed(&held).map(str::to_owned);
            assert_eq!(held_named(held.name(), typed), Some(held.clone()));
        }
        assert_eq!(typed(&Unreadable::Type("bool".to_owned())), Some("bool"));
        assert_eq!(typed(&Unreadable::Fraction), None);
        assert_eq!(held_named("type", None), None);
        assert_eq!(
            held_named("fraction", Some("numeric".to_owned())),
            Some(Unreadable::Fraction)
        );
        for name in ["", "imaginary", "Fraction"] {
            assert_eq!(held_named(name, None), None, "{name}");
        }
    }
}
