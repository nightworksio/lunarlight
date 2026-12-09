//! What the documents this crate serves are built of, before
//! `lunarlight_json` writes them as compact JSON.
//!
//! The order of an object's members is the order they are given in, and a
//! string is escaped as `JSON.stringify` escapes it, so the documents
//! written here are the same bytes in every build and in every language,
//! which the shared vectors hold them to.

use lunarlight_json::New;

/// `members` as an object in the order they are given. A member whose
/// value is `None` is left out.
pub(crate) fn object<'v>(members: impl IntoIterator<Item = (&'v str, Option<New<'v>>)>) -> New<'v> {
    New::Object(
        members
            .into_iter()
            .filter_map(|(key, value)| Some((key, value?)))
            .collect(),
    )
}

/// The strings of `items`, as an array.
pub(crate) fn strings(items: &[String]) -> New<'_> {
    New::Array(items.iter().map(|item| New::String(item)).collect())
}

#[cfg(test)]
mod tests;
