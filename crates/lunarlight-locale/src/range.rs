//! Language ranges, and the tags they match (RFC 4647).

use std::borrow::Borrow;
use std::fmt;
use std::str::FromStr;

use crate::fallback::shortened;
use crate::tag::{alphanumeric, cased, letters, malformed, singleton, text};
use crate::{Tag, TagError};

/// What someone asks for: a language tag, or a pattern of one, such as
/// `*-CH` for anything Swiss.
///
/// It need not be a well-formed tag. A `*` after the first subtag changes
/// nothing a range matches, so it is left out: `de-*-DE` is `de-DE`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Range(String);

impl Range {
    /// Reads a range from bytes, as a header hands it over.
    ///
    /// # Errors
    ///
    /// [`TagError::TooLong`] for more than [`Tag::MOST_BYTES`] bytes, whatever
    /// they hold, [`TagError::NotUtf8`] for bytes that are not UTF-8, and
    /// otherwise as [`str::parse`] refuses the text.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, TagError> {
        text(bytes)?.parse()
    }

    /// The range, as it is written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether the range matches a tag, by extended filtering (RFC 4647,
    /// 3.3.2): `de-DE` matches `de-Latn-DE` and `de-DE-1996`, and not `de`.
    #[must_use]
    pub fn matches(&self, tag: &Tag) -> bool {
        let mut subtags = tag.as_str().split('-');
        let mut wanted = self.0.split('-');
        let (language, first) = (wanted.next(), subtags.next());
        (language == Some("*") || language == first)
            && wanted.all(|wanted| {
                subtags
                    .find(|subtag| wanted.eq_ignore_ascii_case(subtag) || singleton(subtag))
                    .is_some_and(|subtag| wanted.eq_ignore_ascii_case(subtag))
            })
    }

    /// The canonical form, when the range is a tag.
    fn canonical(&self) -> String {
        self.0
            .parse::<Tag>()
            .map_or_else(|_| self.0.clone(), |tag| tag.canonical().to_string())
    }
}

impl From<&Tag> for Range {
    fn from(tag: &Tag) -> Self {
        Self(tag.as_str().to_owned())
    }
}

impl FromStr for Range {
    type Err = TagError;

    fn from_str(text: &str) -> Result<Self, TagError> {
        if text.len() > Tag::MOST_BYTES {
            return Err(TagError::TooLong);
        }
        let mut kept = Vec::new();
        for (at, subtag) in text.split('-').enumerate() {
            let known = match at {
                0 => letters(subtag),
                _ => subtag.len() <= 8 && alphanumeric(subtag),
            };
            if subtag != "*" && (subtag.is_empty() || !known) {
                return Err(malformed(subtag));
            }
            if at == 0 || subtag != "*" {
                kept.push(subtag);
            }
        }
        Ok(Self(cased(&kept.join("-"))))
    }
}

impl fmt::Display for Range {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.0)
    }
}

/// The available tags that any of the ranges matches, in the order of the
/// ranges.
#[must_use]
pub fn filter<'a>(ranges: &[Range], available: &'a [Tag]) -> Vec<&'a Tag> {
    let mut left: Vec<&Tag> = available.iter().collect();
    ranges
        .iter()
        .flat_map(|range| {
            left.extract_if(.., |tag| range.matches(tag))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The one available tag that is best for someone who asks for `ranges`,
/// their first choice first (RFC 4647, 3.4).
///
/// Each range is tried in full and then without its last subtags, before the
/// next range is: `nl-BE` is answered with `nl`, and never with `nl-NL`. A
/// deprecated tag and its successor find each other. A range that starts
/// with `*` names no language, so it chooses none.
///
/// `None` is for the caller to answer, with its default language.
#[must_use]
pub fn lookup<'a>(ranges: &[Range], available: &'a [Tag]) -> Option<&'a Tag> {
    best(ranges, available.iter().collect())
}

pub(crate) fn best<'a>(ranges: &[Range], available: Vec<&'a Tag>) -> Option<&'a Tag> {
    // The canonical form goes first, because it is the more specific of the
    // two: `zh-yue-HK` is `yue-HK`. As it is written it may still find `zh`.
    let canonical: Vec<Tag> = available.iter().map(|tag| tag.canonical()).collect();
    let at = ranges.iter().find_map(|range| {
        nearest(&range.canonical(), &canonical).or_else(|| nearest(range.as_str(), &available))
    })?;
    available.into_iter().nth(at)
}

/// Where the tag is that is `range`, or the most that is left of it.
fn nearest(range: &str, tags: &[impl Borrow<Tag>]) -> Option<usize> {
    shortened(range).find_map(|text| tags.iter().position(|tag| tag.borrow().as_str() == text))
}

#[cfg(test)]
mod tests;
