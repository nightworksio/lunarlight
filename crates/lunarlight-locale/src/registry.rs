//! What the IANA language subtag registry says, from the files in `data/`.
//!
//! Two files, so that a program that never validates a tag does not carry
//! every subtag there is. `data/README.md` says what the lines hold and how
//! to take a newer registry. Everything here is asked in lower case.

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
        return words(SUBTAGS, "language-3").any(|bitmap| holds(bitmap, subtag) == Some(true));
    }
    words(SUBTAGS, kind).any(|word| word == subtag)
}

/// Whether the bit of a word of three letters is set in `bitmap`.
fn holds(bitmap: &str, word: &str) -> Option<bool> {
    let mut at = 0;
    for letter in word.chars() {
        at = at * 26 + letter.to_digit(36)?.checked_sub(10)?;
    }
    let digit = bitmap.chars().nth(usize::try_from(at / 4).ok()?)?;
    Some(digit.to_digit(16)? & (8 >> (at % 4)) != 0)
}
