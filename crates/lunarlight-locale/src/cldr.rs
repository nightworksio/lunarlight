//! What CLDR says of likely subtags and of aliases, from two files in
//! `data/`.
//!
//! The files are read where they lie, and nothing is taken apart before it
//! is asked for: each line is found when the crate is built, a word among
//! sorted `key=value` words by halving, and a language of three letters by
//! its bit in a bitmap. `data/README.md` says what the lines hold.

use std::cmp::Ordering;

/// The likely subtags.
const LIKELY: &str = include_str!("../data/likely.txt");

/// The aliases.
const ALIASES: &str = include_str!("../data/aliases.txt");

/// Which of the languages of three letters are in [`LANGUAGES`].
const BITMAP: &str = line(LIKELY, "languages-3");

/// The script and region of each language whose bit is set in [`BITMAP`].
const LANGUAGES: &str = line(LIKELY, "languages");

/// What is likely for every other key.
const TAGS: &str = line(LIKELY, "tags");

/// The whole tags that are replaced.
const LEGACY: &str = line(ALIASES, "legacy");

/// The rules.
const RULES: &str = line(ALIASES, "rules");

/// How many characters a language of three letters has in the `languages`
/// line: a script of four letters and a region of two.
const WIDTH: usize = 6;

/// The language, script and region CLDR finds likely for a languageId.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Likely {
    /// `und` where CLDR knows the script but not the language.
    pub(crate) language: String,
    pub(crate) script: String,
    pub(crate) region: String,
}

/// What CLDR finds likely for `key`: `und` or a language, with a script, a
/// region or both, in the case RFC 5646 recommends.
pub(crate) fn likely(key: &str) -> Option<Likely> {
    if let Some(found) = three(key) {
        return Some(Likely {
            language: key.to_owned(),
            script: found.get(..4)?.to_owned(),
            region: found.get(4..)?.to_owned(),
        });
    }
    let mut parts = find(TAGS, key)?.split('-');
    Some(Likely {
        language: parts.next()?.to_owned(),
        script: parts.next()?.to_owned(),
        region: parts.next()?.to_owned(),
    })
}

/// What replaces a whole tag that is no languageId, such as `i-klingon`,
/// asked in lower case.
pub(crate) fn legacy(tag: &str) -> Option<&'static str> {
    find(LEGACY, tag)
}

/// What replaces the subtags of a rule's type, a languageId in lower case
/// such as `sh` or `und-su`: one languageId, or for a region several, with
/// commas between them.
pub(crate) fn rule(typed: &str) -> Option<&'static str> {
    find(RULES, typed)
}

/// The words of the first line of `data` that is about `kind`, or none.
///
/// It is a `const fn`, so that each line is found when the crate is built
/// rather than each time it is asked for.
const fn line(data: &'static str, kind: &str) -> &'static str {
    let mut rest = data.as_bytes();
    while !rest.is_empty() {
        let (this, next) = split_line(rest);
        if let Some(words) = after(this, kind.as_bytes())
            && let Ok(words) = std::str::from_utf8(words)
        {
            return words;
        }
        rest = next;
    }
    ""
}

/// The first line of `bytes`, and what follows its line feed.
const fn split_line(bytes: &[u8]) -> (&[u8], &[u8]) {
    let mut length = 0;
    let mut rest = bytes;
    while let Some((byte, more)) = rest.split_first() {
        rest = more;
        if *byte == b'\n' {
            return (prefix(bytes, length), rest);
        }
        length += 1;
    }
    (bytes, rest)
}

/// The first `length` bytes of `bytes`, or all of them where there are
/// fewer.
const fn prefix(bytes: &[u8], length: usize) -> &[u8] {
    match bytes.split_at_checked(length) {
        Some((prefix, _)) => prefix,
        None => bytes,
    }
}

/// What follows `kind` and a space at the start of `line`.
const fn after<'a>(line: &'a [u8], kind: &[u8]) -> Option<&'a [u8]> {
    let (mut line, mut kind) = (line, kind);
    while let Some((wanted, more)) = kind.split_first() {
        match line.split_first() {
            Some((byte, rest)) if *byte == *wanted => {
                line = rest;
                kind = more;
            }
            _ => return None,
        }
    }
    match line.split_first() {
        Some((b' ', words)) => Some(words),
        _ => None,
    }
}

/// The value of `key` among `key=value` words with spaces between them,
/// sorted by the bytes of their keys: halving the words left, from the word
/// in the middle of them.
///
/// Each word compared leaves at most half of what was left, and no text is
/// longer than `isize::MAX` bytes, so a round for each bit of a `usize` is
/// always enough. Bounding the rounds by it keeps a search from going on.
fn find<'w>(words: &'w str, key: &str) -> Option<&'w str> {
    let mut left = words;
    for _ in 0..usize::BITS {
        let middle = left.len() / 2;
        let start = left.get(..middle)?.rfind(' ').map_or(0, |at| at + 1);
        let (before, word) = left.split_at_checked(start)?;
        let (word, after) = word.split_once(' ').unwrap_or((word, ""));
        // Nothing left is no word, and so no `=`.
        let (named, value) = word.split_once('=')?;
        match named.cmp(key) {
            Ordering::Equal => return Some(value),
            Ordering::Less => left = after,
            Ordering::Greater => left = before,
        }
    }
    None
}

/// The script and region of a language of three letters in lower case,
/// when its bit is set in the bitmap.
///
/// The bitmap has one bit for each word of three letters, in alphabetical
/// order, four to a hexadecimal digit, the first in its highest bit. The
/// `languages` line holds the script and the region of each language whose
/// bit is set, in the same order, so a language's are after those of the
/// languages whose bits are set before its own.
fn three(language: &str) -> Option<&'static str> {
    if language.len() != 3 {
        return None;
    }
    let mut at = 0;
    for byte in language.bytes() {
        let letter = byte.checked_sub(b'a').filter(|letter| *letter < 26)?;
        at = at * 26 + usize::from(letter);
    }
    let bitmap = BITMAP.as_bytes();
    let digit = |byte: &u8| char::from(*byte).to_digit(16);
    let own = digit(bitmap.get(at / 4)?)?;
    if own & (8 >> (at % 4)) == 0 {
        return None;
    }
    let before = bitmap
        .get(..at / 4)?
        .iter()
        .filter_map(digit)
        .map(u32::count_ones)
        .sum::<u32>()
        + (own >> (4 - at % 4)).count_ones();
    let start = usize::try_from(before).ok()? * WIDTH;
    LANGUAGES.get(start..start + WIDTH)
}

/// The type of every rule, in lower case.
#[cfg(test)]
pub(crate) fn rule_types() -> impl Iterator<Item = &'static str> {
    keys(RULES)
}

/// Every whole tag that is replaced, in lower case.
#[cfg(test)]
pub(crate) fn legacy_types() -> impl Iterator<Item = &'static str> {
    keys(LEGACY)
}

/// Every key that has a likely language, script and region.
#[cfg(test)]
pub(crate) fn likely_keys() -> impl Iterator<Item = String> {
    let letters = (b'a'..=b'z').flat_map(|first| {
        (b'a'..=b'z').flat_map(move |second| (b'a'..=b'z').map(move |third| [first, second, third]))
    });
    letters
        .filter_map(|word| String::from_utf8(word.to_vec()).ok())
        .filter(|word| three(word).is_some())
        .chain(keys(TAGS).map(str::to_owned))
}

#[cfg(test)]
fn keys(words: &'static str) -> impl Iterator<Item = &'static str> {
    words
        .split(' ')
        .filter_map(|word| word.split_once('=').map(|(key, _)| key))
}

#[cfg(test)]
mod tests;
