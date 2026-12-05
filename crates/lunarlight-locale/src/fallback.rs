//! The less specific tags behind a tag.

use std::collections::BTreeSet;
use std::iter::once;

use crate::Tag;
use crate::tag::singleton;

/// The tags to look for, most specific first: each of `tags`, followed by
/// what is left of it as subtags are dropped from its end (RFC 4647, 3.4).
///
/// `nl-BE` falls back to `nl`. Put the language everything is written in
/// last: `nl-BE` and `en` give `nl-BE`, `nl`, `en`. No tag is there twice.
///
/// A shorter tag is not always one its reader can use: what is written in
/// `zh` is mostly in another script than `zh-Hant`.
#[must_use]
pub fn fallbacks(tags: &[Tag]) -> Vec<Tag> {
    let mut seen = BTreeSet::new();
    tags.iter()
        .flat_map(|tag| shortened(tag.as_str()))
        .filter_map(|text| text.parse().ok())
        .filter(|tag: &Tag| seen.insert(tag.clone()))
        .collect()
}

/// `text`, and what is left of it each time a subtag is dropped.
///
/// What ends in the letter or digit of an extension, or in an `x`, is passed
/// over, because that says nothing by itself.
pub(crate) fn shortened(text: &str) -> impl Iterator<Item = &str> {
    let shorter = text
        .rmatch_indices('-')
        .filter_map(|(end, _)| text.get(..end))
        .filter(|rest| !rest.rsplit('-').next().is_some_and(singleton));
    once(text).chain(shorter)
}
