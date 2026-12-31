//! The names what crosses between a Worker and the object it reaches is told
//! by: which side an error failed on, and what a column the storage would
//! not read held. What a statement answers with crosses by the name
//! [`Answers::name`](lunarlight_store::Answers::name) gives it.
//!
//! A call to an object carries JavaScript's values, so an error crosses as
//! its parts, and is made again on the Worker's side as the object made it.
//! Each part is named as `store` names it.

use lunarlight_store::{FailedKind, Unreadable};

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
