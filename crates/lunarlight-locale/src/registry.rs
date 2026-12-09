//! What the IANA language subtag registry says, from the files in `data/`.
//!
//! Two files, so that a program that never validates a tag does not carry
//! every subtag there is. `data/README.md` says what the lines hold and how
//! to take a newer registry. Everything here but ISO 639-1's codes is asked in
//! lower case.

use crate::bitmap;

/// The grandfathered tags, the replacements and the extended languages.
const CANONICAL: &str = include_str!("../data/canonical.txt");

/// Every subtag there is.
const SUBTAGS: &str = include_str!("../data/subtags.txt");

/// The words on the line of `data` that is about `kind`.
fn words(data: &'static str, kind: &str) -> impl Iterator<Item = &'static str> {
    data.lines()
        .filter_map(|line| line.split_once(' '))
        .find(|(named, _)| *named == kind)
        .into_iter()
        .flat_map(|(_, words)| words.split(' '))
}

/// Whether `code` is a code of ISO 639-1, the two-letter codes of languages,
/// in any case: `nl` and `NL` are, and `nld` and `nl-BE` are not.
///
/// The deprecated codes `iw`, `in`, `ji`, `jw` and `mo` are not, though
/// [`Tag::canonical`](crate::Tag::canonical) reads each as its successor
/// (`he`, `id`, `yi`, `jv` and `ro`), nor is `bh`, which the registry
/// replaces with a collection, nor `sh`, which ISO 639-1 withdrew and the
/// registry keeps without marking it.
///
/// ```
/// use lunarlight_locale::is_iso_639_1;
///
/// assert!(is_iso_639_1("he"));
/// assert!(!is_iso_639_1("iw"));
/// ```
#[must_use]
pub fn is_iso_639_1(code: &str) -> bool {
    code.len() == 2 && words(CANONICAL, "iso-639-1").any(|word| word.eq_ignore_ascii_case(code))
}

/// Whether `tag` was registered whole, before there were subtags.
pub(crate) fn is_grandfathered(tag: &str) -> bool {
    words(CANONICAL, "grandfathered").any(|word| word == tag)
}

/// Whether `extlang` is an extended language of `language`.
pub(crate) fn extends(language: &str, extlang: &str) -> bool {
    words(CANONICAL, &format!("extlang-{language}")).any(|word| word == extlang)
}

/// Each deprecated subtag of this kind, or whole `tag`, and what replaces it.
pub(crate) fn replacements(kind: &str) -> impl Iterator<Item = (&'static str, &'static str)> {
    words(CANONICAL, kind).filter_map(|word| word.split_once('='))
}

/// What replaces a deprecated `subtag` of this kind, or a whole `tag`.
pub(crate) fn replacement(kind: &str, subtag: &str) -> Option<&'static str> {
    replacements(kind).find_map(|(old, new)| (old == subtag).then_some(new))
}

/// Whether there is a `subtag` of this kind.
pub(crate) fn is_registered(kind: &str, subtag: &str) -> bool {
    if kind == "language" && subtag.len() == 3 {
        return words(SUBTAGS, "language-3").any(|map| bitmap::holds(map, subtag));
    }
    words(SUBTAGS, kind).any(|word| word == subtag)
}

#[cfg(test)]
mod tests;
