//! What the tests of several readers share.

use lunarlight_xml::{Element, Options, parse};

use crate::model::{Entry, Statement};
use crate::money::{Currency, Money};

/// `minor` units of the currency `code`.
pub(crate) fn money(minor: i64, code: &str) -> Money {
    Money::new(minor, Currency::new(code).unwrap()).unwrap()
}

/// Each entry's amount in minor units, in the statement's order.
pub(crate) fn moves(statement: &Statement) -> Vec<i64> {
    statement
        .entries
        .iter()
        .map(|entry| entry.amount.minor())
        .collect()
}

/// The fields of `entry` its reader kept as they were written, each as its
/// name and its value.
pub(crate) fn raw(entry: &Entry) -> Vec<(&str, &str)> {
    entry
        .raw
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect()
}

/// The root element of `text`, read as XML within 64 levels.
pub(crate) fn tree(text: &str) -> Element<'_> {
    parse(text, Options::new(64)).unwrap().into_root()
}
