//! What a redactor leaves where a text says where a secret lives, or shows
//! one on purpose, and holds none it was not handed.
//!
//! A text that tells a person how to set a secret up names it: `secret =
//! "NAME"`, a header shown as `Authorization: Bearer [REDACTED:NAME]`. And a
//! program sometimes hands a person a value it made for them, a link signed
//! for them or a token to paste elsewhere. Keys and shapes take all of these,
//! as they cannot tell a name from a value or a value given away from one
//! that leaked. So the caller says, and nothing is left on a guess:
//!
//! - a **reference** is a name under a key the caller declares
//!   ([`Builder::references`](crate::Builder::references)), or the marker
//!   that names one, and a name is held to a form no random value takes
//!   ([`is_reference`]);
//! - a **handed** value ([`Redactor::handing`](crate::Redactor::handing)) is
//!   an exact one the caller passes, left where it stands alone and nowhere
//!   else.
//!
//! A known value is taken within a reference still: one that is held is a
//! secret, whatever it is written beside.

use std::fmt;
use std::ops::Range;
use std::sync::LazyLock;

use aho_corasick::AhoCorasick;
use lunarlight_secret::Secret;
use regex::bytes::Regex;

use crate::error::RuleError;
use crate::fields::ONE_WORD;
use crate::keys::Keys;
use crate::rules::{self, line_end};
use crate::shape::compiled;

/// The longest name a reference is, in bytes: as long as the longest name a
/// marker shows.
pub(crate) const LONGEST_REFERENCE: usize = 64;

/// The longest word of a reference's name, in bytes. A value written in
/// capitals alone is a Base32 secret, and the shortest that is kept for one,
/// 80 bits, is 16 of them, so no such value is one word of a name.
pub(crate) const LONGEST_WORD: usize = 15;

/// What a marker that names a secret is found by: the marker's beginning, a
/// name of the signs a reference may have, and its end. Whether the name is
/// one is [`is_reference`]'s to say.
pub(crate) const NAMED_MARKER: &str = r"\[REDACTED:([A-Z0-9_]{1,64})\]";

/// The signs that go on a value, beside the ASCII letters and digits: what
/// a token, a path, Base64 in either alphabet and percent-encoding are
/// written with, and what joins a login to its host. A value with one of
/// them before it is the end of a longer one.
pub(crate) const GLUED: &str = "%+-./:@_~";

/// The same after a value, with `=` too: Base64 pads with it, and before a
/// value it ends the key.
pub(crate) const GLUED_AFTER: &str = "%+-./:=@_~";

static FOUND: LazyLock<Result<Regex, RuleError>> =
    LazyLock::new(|| compiled("reference", NAMED_MARKER));

/// Whether `name` is plainly the name of a secret and no secret: words of
/// capitals, each with digits after it or none, or of digits alone, joined by
/// `_`, beginning with a capital: `SERVER_TOKEN`, `S3_KEY`,
/// `DISCORD_2_WEBHOOK`. Each word is at most [`LONGEST_WORD`] long and the
/// name at most [`LONGEST_REFERENCE`].
///
/// A value of small letters, of capitals and small letters, of a digit
/// before a capital, or of a word longer than a word is, reads as a random
/// one, and is none.
pub(crate) fn is_reference(name: &[u8]) -> bool {
    name.len() <= LONGEST_REFERENCE
        && name.first().is_some_and(u8::is_ascii_uppercase)
        && name.split(|byte| *byte == b'_').all(is_word)
}

/// Whether `word` is one word of a reference's name.
fn is_word(word: &[u8]) -> bool {
    let letters = word
        .iter()
        .position(|byte| !byte.is_ascii_uppercase())
        .unwrap_or(word.len());
    (1..=LONGEST_WORD).contains(&word.len())
        && word
            .get(letters..)
            .is_some_and(|digits| digits.iter().all(u8::is_ascii_digit))
}

/// Whether `range` of `text` stands alone: neither the byte before it nor
/// the one after it goes on a value.
pub(crate) fn alone(text: &[u8], range: &Range<usize>) -> bool {
    let before = range
        .start
        .checked_sub(1)
        .and_then(|at| text.get(at))
        .is_some_and(|byte| goes_on(*byte, GLUED));
    let after = text
        .get(range.end)
        .is_some_and(|byte| goes_on(*byte, GLUED_AFTER));
    !before && !after
}

fn goes_on(byte: u8, signs: &str) -> bool {
    byte.is_ascii_alphanumeric() || signs.as_bytes().contains(&byte)
}

/// Where what is left at `range` of `text` begins, with the scheme of a
/// header before it: `Bearer ` and the value is left as the value is. One of
/// [`ONE_WORD`]'s schemes, and spaces between it and the value.
pub(crate) fn with_scheme(text: &[u8], range: &Range<usize>) -> usize {
    let before = text.get(..range.start).unwrap_or_default();
    let spaced = before
        .iter()
        .rposition(|byte| !matches!(byte, b' ' | b'\t'))
        .map_or(0, |last| last.saturating_add(1));
    if spaced == before.len() {
        return range.start;
    }
    let word = before.get(..spaced).unwrap_or_default();
    let start = word
        .iter()
        .rposition(|byte| !byte.is_ascii_alphabetic())
        .map_or(0, |last| last.saturating_add(1));
    let scheme = word.get(start..).unwrap_or_default();
    // A scheme is a word of its own: `9Bearer`, as `XBearer`, is none.
    let alone = start
        .checked_sub(1)
        .and_then(|at| word.get(at))
        .is_none_or(|byte| !byte.is_ascii_digit());
    let known = ONE_WORD
        .iter()
        .any(|one| scheme.eq_ignore_ascii_case(one.as_bytes()));
    if known && alone { start } else { range.start }
}

/// Whether `value`, under the key `key`, is a reference: a name, under one
/// of `references`.
pub(crate) fn named(references: Option<&Keys>, key: &[u8], value: &[u8]) -> bool {
    references.is_some_and(|keys| str::from_utf8(key).is_ok_and(|key| keys.position(key).is_some()))
        && is_reference(value)
}

/// What a redactor leaves: the references, where it reads them, and the
/// values handed.
#[derive(Clone, Default)]
pub(crate) struct Spared {
    /// The keys whose value is a reference where it is a name, where
    /// references are read at all.
    references: Option<Keys>,
    /// The markers that name a secret, found where references are read.
    found: Option<Regex>,
    /// The values handed, each of one line and not blank.
    handed: Vec<Secret<String>>,
    /// The values handed, as one automaton.
    exact: Option<AhoCorasick>,
}

/// The keys of the references, and how many values are handed, never which.
impl fmt::Debug for Spared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Spared")
            .field("references", &self.references)
            .field("handed", &self.handed.len())
            .finish_non_exhaustive()
    }
}

impl Spared {
    /// Reading the references under `keys` where there are any to read.
    pub(crate) fn new(references: Option<Keys>) -> Result<Self, RuleError> {
        let found = references.is_some().then(|| FOUND.clone()).transpose()?;
        Ok(Self {
            references,
            found,
            ..Self::default()
        })
    }

    /// The same, leaving `handed` where each stands alone, and no other
    /// value. A blank value is left out, as it would be found between every
    /// two signs, and so is one of several lines, as a stream that holds
    /// back a line lets go of a text at its end.
    pub(crate) fn handing(&self, handed: &[Secret<String>]) -> Result<Self, RuleError> {
        let handed: Vec<Secret<String>> = handed
            .iter()
            .filter(|value| {
                let value = value.expose();
                !value.trim().is_empty() && line_end(value.as_bytes()).is_none()
            })
            .cloned()
            .collect();
        let exact = if handed.is_empty() {
            None
        } else {
            let values: Vec<&[u8]> = handed
                .iter()
                .map(|value| value.expose().as_bytes())
                .collect();
            Some(rules::exact(&values)?)
        };
        Ok(Self {
            references: self.references.clone(),
            found: self.found.clone(),
            handed,
            exact,
        })
    }

    /// Whether any value is handed.
    pub(crate) fn hands(&self) -> bool {
        self.exact.is_some()
    }

    /// The keys of the references, where they are read.
    pub(crate) fn references(&self) -> Option<&Keys> {
        self.references.as_ref()
    }

    /// Whether `value`, under `key` in a document, is left whole: a name
    /// under a key of the references, or a value handed, or a marker that
    /// names a secret, with a scheme before it or none.
    pub(crate) fn spares(&self, key: &str, value: &str) -> bool {
        let bytes = value.as_bytes();
        let whole = 0..bytes.len();
        self.is_named(key, bytes)
            || self.handed.iter().any(|handed| handed.expose() == value)
            || self.names(bytes).contains(&whole)
    }

    fn is_named(&self, key: &str, value: &[u8]) -> bool {
        named(self.references(), key.as_bytes(), value)
    }

    /// Where in `text` a value handed stands alone, each from the scheme
    /// before it, in order.
    pub(crate) fn handed_in(&self, text: &[u8]) -> Vec<Range<usize>> {
        let Some(exact) = &self.exact else {
            return Vec::new();
        };
        exact
            .try_find_overlapping_iter(text)
            .into_iter()
            .flatten()
            .map(|found| found.range())
            .filter(|range| alone(text, range))
            .map(|range| with_scheme(text, &range)..range.end)
            .collect()
    }

    /// Where in `text` a marker that names a secret stands alone, each from
    /// the scheme before it, in order, where references are read.
    pub(crate) fn names(&self, text: &[u8]) -> Vec<Range<usize>> {
        let Some(found) = &self.found else {
            return Vec::new();
        };
        found
            .captures_iter(text)
            .filter_map(|captures| {
                let marker = captures.get(0)?.range();
                let name = captures.get(1)?.as_bytes();
                (is_reference(name) && alone(text, &marker))
                    .then(|| with_scheme(text, &marker)..marker.end)
            })
            .collect()
    }
}

/// Places in a text, which may overlap, put so that whether a range is
/// within one of them is asked once for each range and not once for each
/// place: in the order they start, each reaching as far as the furthest
/// that starts before it.
#[derive(Debug, Default)]
pub(crate) struct Places(Vec<Range<usize>>);

impl Places {
    pub(crate) fn new(mut places: Vec<Range<usize>>) -> Self {
        places.sort_by_key(|place| place.start);
        let mut furthest = 0;
        for place in &mut places {
            furthest = furthest.max(place.end);
            place.end = furthest;
        }
        Self(places)
    }

    /// Whether `range` is within one of the places.
    pub(crate) fn hold(&self, range: &Range<usize>) -> bool {
        let started = self.0.partition_point(|place| place.start <= range.start);
        started
            .checked_sub(1)
            .and_then(|last| self.0.get(last))
            .is_some_and(|place| place.end >= range.end)
    }
}

#[cfg(test)]
mod tests;
