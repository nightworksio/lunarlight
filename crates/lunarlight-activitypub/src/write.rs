//! A document written as JSON text, its members in the order given.
//!
//! The order of an object's members is this crate's own, and not that of a
//! map: `serde_json` keeps the order members are inserted in where its
//! `preserve_order` feature is on and sorts them where it is off, and a
//! feature any other crate in a build turns on is on for this one too. The
//! documents written here are the same bytes in every build and in every
//! language, which the shared vectors hold them to.

use serde_json::Value;

/// `text` as a JSON string, escaped as `serde_json` escapes it: a quote, a
/// backslash and each control character, and nothing else.
pub(crate) fn string(text: &str) -> String {
    Value::from(text).to_string()
}

/// `items`, each JSON text already, as a JSON array.
pub(crate) fn array(items: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", items.into_iter().collect::<Vec<_>>().join(","))
}

/// `members`, each a key and its value as JSON text, as a JSON object in
/// the order they are given. A member whose value is `None` is left out.
pub(crate) fn object<'a>(members: impl IntoIterator<Item = (&'a str, Option<String>)>) -> String {
    let written: Vec<String> = members
        .into_iter()
        .filter_map(|(key, value)| value.map(|value| format!("{}:{value}", string(key))))
        .collect();
    format!("{{{}}}", written.join(","))
}

#[cfg(test)]
mod tests;
