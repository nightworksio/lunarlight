//! The `Accept-Language` header.

use std::cmp::Reverse;

use crate::range::best;
use crate::{Range, Tag};

/// What an `Accept-Language` header asks for (RFC 9110, 12.5.4).
///
/// ```
/// use lunarlight_locale::{AcceptLanguage, Tag};
///
/// let available: [Tag; 2] = ["en".parse()?, "nl".parse()?];
/// let accept = AcceptLanguage::read("nl-BE, en;q=0.5");
/// assert_eq!(accept.lookup(&available), Some(&available[1]));
/// # Ok::<(), lunarlight_locale::TagError>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AcceptLanguage {
    ranges: Vec<Range>,
    refused: Vec<Range>,
}

impl AcceptLanguage {
    /// How many entries of a header are read. A browser sends a few, and the
    /// header is whatever a stranger sends.
    pub const MOST_ENTRIES: usize = 32;

    /// Reads the value of the header. When it was sent more than once, the
    /// values are joined with a comma first.
    ///
    /// An entry that cannot be read is passed over, as is everything after
    /// the first [`MOST_ENTRIES`](Self::MOST_ENTRIES): a request is not refused for the
    /// language it asks for.
    #[must_use]
    pub fn read(header: &str) -> Self {
        Self::of(header.split(',').take(Self::MOST_ENTRIES).filter_map(entry))
    }

    /// Reads the value of the header from its bytes, as a server hands them
    /// over. An entry that is not UTF-8 is passed over like any other that
    /// cannot be read, and counts towards the first [`MOST_ENTRIES`](Self::MOST_ENTRIES), so
    /// a header is never refused for its bytes.
    #[must_use]
    pub fn read_bytes(header: &[u8]) -> Self {
        Self::of(
            header
                .split(|byte| *byte == b',')
                .take(Self::MOST_ENTRIES)
                .filter_map(|entry| std::str::from_utf8(entry).ok())
                .filter_map(self::entry),
        )
    }

    /// The header with `entries`, each read with its weight.
    fn of(entries: impl Iterator<Item = (Range, u16)>) -> Self {
        let mut entries: Vec<_> = entries.collect();
        entries.sort_by_key(|(_, weight)| Reverse(*weight));
        let (wanted, refused): (Vec<_>, Vec<_>) =
            entries.into_iter().partition(|(_, weight)| *weight > 0);
        let ranges = |entries: Vec<(Range, u16)>| entries.into_iter().map(|(range, _)| range);
        Self {
            ranges: ranges(wanted).collect(),
            refused: ranges(refused)
                .filter(|range| range.as_str() != "*")
                .collect(),
        }
    }

    /// The ranges that are asked for, the most wanted first. Ranges that are
    /// wanted as much are in the order of the header.
    #[must_use]
    pub fn ranges(&self) -> &[Range] {
        &self.ranges
    }

    /// The ranges that are not acceptable, which have a weight of zero. `*`
    /// is not among them: a language nobody asked for is never chosen.
    #[must_use]
    pub fn refused(&self) -> &[Range] {
        &self.refused
    }

    /// The one available tag that is best, as [`lookup`](crate::lookup)
    /// chooses it, among those that are not refused.
    #[must_use]
    pub fn lookup<'a>(&self, available: &'a [Tag]) -> Option<&'a Tag> {
        let acceptable = available.iter().filter(|tag| !self.refuses(tag)).collect();
        best(&self.ranges, acceptable)
    }

    /// Whether the longest range that matches `tag` is one that is refused,
    /// because that is the one that is about it most.
    fn refuses(&self, tag: &Tag) -> bool {
        longest(&self.refused, tag) > longest(&self.ranges, tag)
    }
}

fn longest(ranges: &[Range], tag: &Tag) -> Option<usize> {
    ranges
        .iter()
        .filter(|range| range.matches(tag))
        .map(|range| range.as_str().len())
        .max()
}

/// A range and its weight, in thousandths.
fn entry(text: &str) -> Option<(Range, u16)> {
    let (range, weight) = match text.split_once(';') {
        Some((range, parameter)) => (range, weight(trimmed(parameter))?),
        None => (text, 1000),
    };
    Some((trimmed(range).parse().ok()?, weight))
}

/// The weight in `q=0.8`: from 0 to 1, with no more than three decimals.
fn weight(parameter: &str) -> Option<u16> {
    let value = parameter.strip_prefix(['q', 'Q'])?.strip_prefix('=')?;
    let (whole, decimals) = value.split_once('.').unwrap_or((value, ""));
    if decimals.len() > 3 || !decimals.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    match (whole, format!("{decimals:0<3}").parse().ok()?) {
        ("0", thousandths) => Some(thousandths),
        ("1", 0) => Some(1000),
        _ => None,
    }
}

/// Without the spaces and tabs a header may have around an entry.
fn trimmed(text: &str) -> &str {
    text.trim_matches([' ', '\t'])
}
