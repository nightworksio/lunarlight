//! The names of elements and attributes, as XML 1.0 (fifth edition) spells
//! them, and the prefix a namespace puts before one.
//!
//! The tokens are read by a reader that takes anything up to a space or a
//! `>` for a name, so `<a/ >` would be an element called `a/`. Holding a
//! name to the grammar is what keeps such a tag from being read as markup
//! that means something.

/// The characters a name may start with, besides the ASCII letters, `_` and
/// `:`, as inclusive ranges.
const START: &[(char, char)] = &[
    ('\u{c0}', '\u{d6}'),
    ('\u{d8}', '\u{f6}'),
    ('\u{f8}', '\u{2ff}'),
    ('\u{370}', '\u{37d}'),
    ('\u{37f}', '\u{1fff}'),
    ('\u{200c}', '\u{200d}'),
    ('\u{2070}', '\u{218f}'),
    ('\u{2c00}', '\u{2fef}'),
    ('\u{3001}', '\u{d7ff}'),
    ('\u{f900}', '\u{fdcf}'),
    ('\u{fdf0}', '\u{fffd}'),
    ('\u{10000}', '\u{effff}'),
];

/// The characters a name may hold after its first, besides those it may
/// start with, the ASCII digits, `-` and `.`.
const REST: &[(char, char)] = &[
    ('\u{b7}', '\u{b7}'),
    ('\u{300}', '\u{36f}'),
    ('\u{203f}', '\u{2040}'),
];

fn within(ranges: &[(char, char)], char: char) -> bool {
    ranges
        .iter()
        .any(|(first, last)| (*first..=*last).contains(&char))
}

fn starts(char: char) -> bool {
    char.is_ascii_alphabetic() || char == '_' || char == ':' || within(START, char)
}

pub(crate) fn continues(char: char) -> bool {
    starts(char) || char.is_ascii_digit() || char == '-' || char == '.' || within(REST, char)
}

/// Whether `text` is a name.
pub(crate) fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(starts) && chars.all(continues)
}

/// The prefix of a name and what follows it: `ns2:Amt` is `ns2` and `Amt`.
/// A name of two colons is split at the first, as a namespace-aware reader
/// splits it.
pub(crate) fn split(name: &str) -> (Option<&str>, &str) {
    match name.split_once(':') {
        Some((prefix, local)) => (Some(prefix), local),
        None => (None, name),
    }
}

/// Whether `char` is space as XML counts it: the `S` of XML 1.0, section
/// 2.3, which has no form feed. Unicode's other spaces are text. HTML's
/// space (`html::lex::is_space`) looks alike and follows the HTML
/// standard, which has the form feed, so the two are kept apart.
#[must_use]
pub const fn is_space(char: char) -> bool {
    matches!(char, ' ' | '\t' | '\n' | '\r')
}

#[cfg(test)]
mod tests;
