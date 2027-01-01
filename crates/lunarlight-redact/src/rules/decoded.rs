//! A known value as a text writes it escaped: in a URL, in a form and in a
//! JSON string.
//!
//! Each encoder chooses what it escapes, and in which case it writes the
//! digits, so a value spelled as one encoder writes it is missed where
//! another wrote it. So each line is also read decoded, once for each of
//! these escapes, and a value found in a reading is taken out of the bytes
//! it was read from. One reading answers for every encoder of its kind.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::ops::Range;

use lunarlight_encoding::hex_digit;

use super::{Rules, Span, lines};
use crate::scan;

/// The most bytes one escape is written in: a character past U+FFFF as JSON
/// writes it, a pair of `\u` escapes.
pub(crate) const LONGEST_ESCAPE: usize = 12;

/// The most bytes a reading takes for one byte of a value: `\u00XX`.
pub(crate) const MOST_PER_BYTE: usize = 6;

/// The escapes a line is read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Escapes {
    /// `%` and two hexadecimal digits in either case, as a URL writes a
    /// byte.
    Percent,
    /// The same, and `+` as a space, as a form writes one.
    Form,
    /// `\"`, `\\`, `\/`, `\b`, `\f`, `\n`, `\r`, `\t`, and `\u` and four
    /// hexadecimal digits in either case, a pair of them for a character past
    /// U+FFFF, as a JSON string writes them. A `\u` of half a pair alone
    /// says no character, and is read as it is.
    Json,
}

impl Escapes {
    /// Every reading, in the order a line is read in.
    const ALL: [Self; 3] = [Self::Percent, Self::Form, Self::Json];

    /// Whether `byte` may begin an escape.
    fn opens(self, byte: u8) -> bool {
        match self {
            Self::Percent => byte == b'%',
            Self::Form => matches!(byte, b'%' | b'+'),
            Self::Json => byte == b'\\',
        }
    }

    /// How many bytes the escape `text` starts with is written in, with what
    /// it says added to `out`; nothing where `text` starts with none.
    fn read(self, text: &[u8], out: &mut Vec<u8>) -> Option<usize> {
        match (self, text) {
            (Self::Form, [b'+', ..]) => {
                out.push(b' ');
                Some(1)
            }
            (Self::Percent | Self::Form, [b'%', high, low, ..]) => {
                let high = hex_digit(*high)?;
                out.push((high << 4) | hex_digit(*low)?);
                Some(3)
            }
            (Self::Json, [b'\\', sign, ..]) => {
                let said = match sign {
                    b'"' | b'\\' | b'/' => *sign,
                    b'b' => 0x08,
                    b'f' => 0x0c,
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'u' => return unicode(text, out),
                    _ => return None,
                };
                out.push(said);
                Some(2)
            }
            _ => None,
        }
    }

    /// `line` read with these escapes, or nothing where it holds none of
    /// them: that reading is the line, which is read already.
    fn reading(self, line: &[u8]) -> Option<Reading> {
        if !line.iter().any(|byte| self.opens(*byte)) {
            return None;
        }
        scan::looked(line.len());
        let mut reading = Reading {
            bytes: Vec::with_capacity(line.len()),
            from: Vec::with_capacity(line.len()),
        };
        let mut escaped = false;
        let mut at = 0_usize;
        while let Some(rest) = line.get(at..)
            && let Some(first) = rest.first()
        {
            let length = if let Some(length) = self.read(rest, &mut reading.bytes) {
                escaped = true;
                length
            } else {
                reading.bytes.push(*first);
                1
            };
            let end = at.saturating_add(length);
            reading.from.resize(reading.bytes.len(), at..end);
            at = end;
        }
        escaped.then_some(reading)
    }
}

/// The character the `\u` escape `text` starts with says, or the pair of
/// them, added to `out` as UTF-8, and how many bytes it is written in.
fn unicode(text: &[u8], out: &mut Vec<u8>) -> Option<usize> {
    let first = code(text)?;
    let (character, length) = if (0xD800..0xDC00).contains(&first) {
        let second = text
            .get(6..)
            .and_then(code)
            .filter(|second| (0xDC00..0xE000).contains(second))?;
        let high = first.saturating_sub(0xD800) << 10;
        let low = second.saturating_sub(0xDC00);
        (0x1_0000_u32.saturating_add(high).saturating_add(low), 12)
    } else {
        (first, 6)
    };
    // Half a pair alone is no character.
    let character = char::from_u32(character)?;
    let mut buffer = [0; 4];
    out.extend(character.encode_utf8(&mut buffer).as_bytes());
    Some(length)
}

/// The number the `\u` escape `text` starts with writes. Read here and not
/// by the gate's own reader: what removes a value and what checks that it
/// is gone share no code.
fn code(text: &[u8]) -> Option<u32> {
    let [b'\\', b'u', digits @ ..] = text else {
        return None;
    };
    digits.get(..4)?.iter().try_fold(0_u32, |number, digit| {
        Some((number << 4) | u32::from(hex_digit(*digit)?))
    })
}

/// A line as it reads decoded: its bytes, and for each the bytes of the
/// line it was read from.
struct Reading {
    bytes: Vec<u8>,
    from: Vec<Range<usize>>,
}

/// The readings of `line` that are not the line, each once.
fn readings(line: &[u8]) -> Vec<Reading> {
    let mut readings: Vec<Reading> = Vec::new();
    for reading in Escapes::ALL
        .into_iter()
        .filter_map(|escapes| escapes.reading(line))
    {
        if readings.iter().all(|read| read.bytes != reading.bytes) {
            readings.push(reading);
        }
    }
    readings
}

/// The last place at or before `at` where `text`, read from its start, is
/// between two escapes in every reading: where it may be cut, and what
/// follows read alone reads as it does in the whole.
///
/// Where it is cut matters: the `n` after `\\` is a letter, and after a lone
/// `\` it is a line's end.
pub(crate) fn quiet(text: &[u8], at: usize) -> usize {
    let at = at.min(text.len());
    let mut out = Vec::new();
    let mut next = |escapes: Escapes, from: usize| {
        out.clear();
        let rest = text.get(from..).unwrap_or_default();
        from.saturating_add(escapes.read(rest, &mut out).unwrap_or(1))
    };
    let (mut percent, mut json, mut quiet) = (0, 0, 0);
    while percent <= at && json <= at {
        match percent.cmp(&json) {
            Ordering::Equal => {
                quiet = percent;
                if percent == text.len() {
                    break;
                }
                percent = next(Escapes::Percent, percent);
                json = next(Escapes::Json, json);
            }
            Ordering::Less => percent = next(Escapes::Percent, percent),
            Ordering::Greater => json = next(Escapes::Json, json),
        }
    }
    quiet
}

impl Rules {
    /// The known values that the lines of `text` hold escaped, each where it
    /// was read from, and none that is among `found` already.
    pub(super) fn decoded(&self, text: &[u8], found: &[Span]) -> Vec<Span> {
        let known = 1..=self.known();
        if known.is_empty() {
            return Vec::new();
        }
        let mut seen: HashSet<(usize, usize, usize)> = found
            .iter()
            .map(|span| (span.range.start, span.range.end, span.order))
            .collect();
        let mut spans = Vec::new();
        for line in lines(text) {
            for reading in readings(text.get(line.clone()).unwrap_or_default()) {
                let hits = self.exact.try_find_overlapping_iter(&reading.bytes);
                for hit in hits.into_iter().flatten() {
                    let pattern = hit.pattern().as_usize();
                    let first = reading.from.get(hit.start());
                    let last = reading.from.get(hit.end().saturating_sub(1));
                    let (true, Some(first), Some(last)) = (known.contains(&pattern), first, last)
                    else {
                        continue;
                    };
                    let range =
                        line.start.saturating_add(first.start)..line.start.saturating_add(last.end);
                    let order = self.order(pattern);
                    if seen.insert((range.start, range.end, order)) {
                        spans.push(Span::new(range, order));
                    }
                }
            }
        }
        spans
    }
}

#[cfg(test)]
mod tests;
