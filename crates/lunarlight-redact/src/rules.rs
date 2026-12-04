//! Where in a text the rules match, and writing it without what they matched.

use std::fmt;
use std::ops::Range;

use aho_corasick::AhoCorasick;
use lunarlight_secret::Secret;

use crate::block::{LONGEST_EDGE, Line, Lines, Open};
use crate::error::RuleError;
use crate::fields::Fields;
use crate::keys::Keys;
use crate::report::Report;
use crate::shape::Shape;

/// The order of the rule for a line too long to be read whole. Before every
/// other, so that where such a line begins nothing else is counted for it.
pub(crate) const OVERLONG: usize = 0;

/// The order of the marker, which is found like a known value and written back
/// as it was. The known values follow it, then the keys, then the shapes.
const MARKER: usize = 1;

/// The bytes a line ends with. No shape matches across one, which is what lets
/// a stream let go of a line.
fn breaks(byte: u8) -> bool {
    matches!(byte, b'\n' | b'\r')
}

/// Where the first line of `text` ends, if it does.
pub(crate) fn line_end(text: &[u8]) -> Option<usize> {
    text.iter().position(|byte| breaks(*byte))
}

/// The lines of `text`, as where each starts and ends, without their breaks.
pub(crate) fn lines(text: &[u8]) -> impl Iterator<Item = Range<usize>> {
    let mut at = 0;
    text.split(|byte| breaks(*byte)).map(move |line| {
        let start = at;
        at += line.len() + 1;
        start..start + line.len()
    })
}

/// Something a rule matched, and the order of the rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Span {
    pub(crate) range: Range<usize>,
    pub(crate) order: usize,
    /// Whether it goes on from a span that ends where it starts, and needs no
    /// marker of its own.
    pub(crate) joins: bool,
}

impl Span {
    pub(crate) fn new(range: Range<usize>, order: usize) -> Self {
        Self {
            range,
            order,
            joins: false,
        }
    }
}

/// The rules: the marker, the known values, the keys and the shapes.
pub(crate) struct Rules {
    marker: String,
    keys: Keys,
    fields: Fields,
    shapes: Vec<Shape>,
    key_lines: Lines,
    /// The marker and the known values, as one automaton.
    exact: AhoCorasick,
    /// What a report calls each rule, by its order.
    names: Vec<String>,
    /// How many bytes at the end of an unfinished text may belong to a known
    /// value, or to a marker that keeps one from counting.
    reach: usize,
}

/// The names of the rules and no value: the automaton is made of the values.
impl fmt::Debug for Rules {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Rules")
            .field("marker", &self.marker)
            .field("rules", &self.names)
            .finish_non_exhaustive()
    }
}

impl Rules {
    /// The rules over `known`, `keys` and `shapes`, writing `marker`.
    ///
    /// A blank value is left out, as a credential that was never set: looked
    /// for, it would be found between every two letters.
    pub(crate) fn new(
        marker: &str,
        known: &[Secret<String>],
        keys: Keys,
        shapes: Vec<Shape>,
    ) -> Result<Self, RuleError> {
        if !stands_alone(marker) {
            return Err(RuleError::Marker {
                marker: marker.to_owned(),
            });
        }
        let known: Vec<&Secret<String>> = known
            .iter()
            .filter(|secret| !secret.expose().trim().is_empty())
            .collect();
        let values = || known.iter().map(|secret| secret.expose().as_bytes());
        let names = ["overlong".to_owned(), String::new()]
            .into_iter()
            .chain(known.iter().map(|secret| {
                secret
                    .name()
                    .map_or_else(|| "known".to_owned(), |name| format!("known:{name}"))
            }))
            .chain(keys.written().map(|entry| format!("key:{entry}")))
            .chain(shapes.iter().map(|shape| format!("shape:{}", shape.name())))
            .collect();
        // With shapes or keys, a stream lets go at the end of a line, and only a value
        // of several lines can lie across one.
        let reach = values()
            .filter(|value| (shapes.is_empty() && keys.is_empty()) || line_end(value).is_some())
            .map(|value| value.len() + marker.len())
            .max()
            .unwrap_or_default();
        Ok(Self {
            exact: AhoCorasick::new(std::iter::once(marker.as_bytes()).chain(values()))
                .or(Err(RuleError::Known))?,
            marker: marker.to_owned(),
            fields: Fields::new()?,
            key_lines: Lines::new()?,
            keys,
            shapes,
            names,
            reach,
        })
    }

    pub(crate) fn marker(&self) -> &str {
        &self.marker
    }

    /// The name of the rule for what is under `key`, if there is one.
    pub(crate) fn key(&self, key: &str) -> Option<String> {
        let position = self.keys.position(key)?;
        self.names.get(self.first_key() + position).cloned()
    }

    fn first_key(&self) -> usize {
        self.first_shape() - self.keys.written().count()
    }

    fn first_shape(&self) -> usize {
        self.names.len() - self.shapes.len()
    }

    /// How much to keep of the end of a line that is too long: what may begin a
    /// known value, or the edge of a private key.
    pub(crate) fn kept(&self) -> usize {
        self.reach.max(LONGEST_EDGE)
    }

    /// The private key that is open after `text`, which is of a line too long
    /// to be read, where `open` was before it.
    pub(crate) fn passed(&self, text: &[u8], open: Option<Open>) -> Option<Open> {
        if self.shapes.iter().any(Shape::is_block) {
            self.key_lines.passed(text, open)
        } else {
            None
        }
    }

    /// Whether a line is read whole or not at all, which is so when there are
    /// shapes or keys: a pattern has no length to hold back.
    pub(crate) fn by_line(&self) -> bool {
        !(self.shapes.is_empty() && self.keys.is_empty())
    }

    /// How much of an unfinished `text` no later text can change the answer
    /// for.
    pub(crate) fn settled(&self, text: &[u8]) -> usize {
        let seen = text.len().saturating_sub(self.reach);
        if self.by_line() {
            text.iter()
                .take(seen)
                .rposition(|byte| breaks(*byte))
                .map_or(0, |at| at + 1)
        } else {
            seen
        }
    }

    /// Everything the rules match in `text` that starts before `until`.
    ///
    /// The known values are looked for as they overlap, because the end of one
    /// may be the start of another, and the leftmost alone would leave the rest
    /// of the second.
    ///
    /// `open` is the private key that is open where `text` starts and, after,
    /// where `until` is. The lines in `unread` are too long to be read.
    pub(crate) fn spans(
        &self,
        text: &[u8],
        until: usize,
        open: &mut Option<Open>,
        unread: &[Range<usize>],
    ) -> Vec<Span> {
        let (mut markers, mut spans): (Vec<Span>, Vec<Span>) = self
            .exact
            .try_find_overlapping_iter(text)
            .into_iter()
            .flatten()
            .map(|found| Span::new(found.range(), MARKER + found.pattern().as_usize()))
            .partition(|span| span.order == MARKER);
        spans.retain(|span| span.range.start < until && !overlaps(&markers, &span.range));
        markers.retain(|marker| marker.range.start < until);
        if self.by_line() {
            let mut from = 0;
            // In a line that is not read, a marker is text like the rest of it.
            let walls = markers
                .iter()
                .filter(|marker| !within(unread, marker.range.start));
            for marker in walls {
                self.read(text, from..marker.range.start, open, unread, &mut spans);
                from = marker.range.end;
                *open = None;
            }
            self.read(text, from..until, open, unread, &mut spans);
        }
        spans.extend(markers);
        spans
    }

    /// Where a text is cut instead of at `at`, if that is within a marker among
    /// `spans`: where the marker starts.
    pub(crate) fn cut(spans: &[Span], at: usize) -> Option<usize> {
        spans
            .iter()
            .find(|span| span.order == MARKER && span.range.end > at)
            .map(|span| span.range.start)
    }

    /// Adds what the keys and the shapes match within `piece`, line by line.
    fn read(
        &self,
        text: &[u8],
        piece: Range<usize>,
        open: &mut Option<Open>,
        unread: &[Range<usize>],
        spans: &mut Vec<Span>,
    ) {
        let Range { start, end } = piece;
        let given = text;
        for line in lines(text.get(piece).unwrap_or_default()) {
            let line = start + line.start..start + line.end;
            let text = text.get(line.clone()).unwrap_or_default();
            // A line within a key goes with its break, or a stream could not
            // let go of the break before it has seen the next line.
            let whole = line.start..end.min(line.end + 1);
            if within(unread, line.start) {
                *open = self.passed(text, *open);
                if open.is_some() {
                    spans.push(Span {
                        range: line.end..whole.end,
                        order: OVERLONG,
                        joins: true,
                    });
                }
                continue;
            }
            self.go_on(text, &whole, open, spans);
            // Where a marker follows, the last word here was not the last of its
            // line. Read as if it were, each marker would uncover another one,
            // and a line of nothing but keys would be read once for every key.
            let ended = given.get(line.end).is_none_or(|byte| breaks(*byte));
            let readable = if ended { trimmed(text) } else { text };
            spans.extend(self.fields.found(readable, &self.keys).into_iter().map(
                |(key, found)| {
                    Span::new(
                        line.start + found.start..line.start + found.end,
                        self.first_key() + key,
                    )
                },
            ));
            for (order, shape) in (self.first_shape()..).zip(&self.shapes) {
                for found in shape.found(text) {
                    let mut range = line.start + found.start..line.start + found.end;
                    if shape.is_block() {
                        *open = self.key_lines.opened(text, &found);
                        if open.is_some() {
                            range.end = whole.end;
                        }
                    }
                    spans.push(Span::new(range, order));
                }
            }
        }
    }

    /// Adds what of a line belongs to the private key that is open.
    fn go_on(
        &self,
        text: &[u8],
        whole: &Range<usize>,
        open: &mut Option<Open>,
        spans: &mut Vec<Span>,
    ) {
        let Some(key) = open else { return };
        let end = match self.key_lines.read(text, key) {
            Line::Within => whole.end,
            Line::Last(end) => {
                *open = None;
                whole.start + end
            }
            Line::Outside => {
                *open = None;
                return;
            }
        };
        // The first of its line, so that it is what joins the marker before it.
        spans.push(Span {
            range: whole.start..end,
            order: OVERLONG,
            joins: true,
        });
    }

    /// Writes the `part` of `text` to `out`, with a marker in place of each
    /// span, and one for spans that overlap. What comes before the part is
    /// already answered for, by a marker written earlier.
    ///
    /// Answers how far past the part the last marker stands for.
    pub(crate) fn write(
        &self,
        text: &[u8],
        part: &Range<usize>,
        mut spans: Vec<Span>,
        out: &mut Vec<u8>,
        report: &mut Report,
    ) -> usize {
        spans.sort_by_key(|span| (span.range.start, span.order));
        let mut written = part.start;
        for Span {
            range,
            order,
            joins,
        } in spans
        {
            if range.start > written || (range.start == written && !joins) {
                out.extend(text.get(written..range.start).unwrap_or_default());
                self.mark(order, out, report);
            }
            written = written.max(range.end);
        }
        out.extend(text.get(written..part.end).unwrap_or_default());
        written.saturating_sub(part.end)
    }

    /// Writes one marker, for the rule of `order`.
    pub(crate) fn mark(&self, order: usize, out: &mut Vec<u8>, report: &mut Report) {
        out.extend(self.marker.as_bytes());
        if order != MARKER {
            report.add(self.names.get(order).map_or("", String::as_str));
        }
    }

    /// `text` without what the rules match, or nothing where they match
    /// nothing.
    ///
    /// Read again until nothing is left to remove. The shapes that ship leave
    /// nothing for a second pass. A shape of the caller's may: one that asks
    /// for the end of a line finds one where a marker now stands. Each pass
    /// replaces text that no pass before it replaced, so this ends.
    pub(crate) fn redacted(&self, text: &[u8], report: &mut Report) -> Option<Vec<u8>> {
        let mut redacted = self.pass(text, report)?;
        while let Some(again) = self.pass(&redacted, report) {
            redacted = again;
        }
        Some(redacted)
    }

    /// `text` with each match replaced once, or nothing where there is none.
    fn pass(&self, text: &[u8], report: &mut Report) -> Option<Vec<u8>> {
        let spans = self.spans(text, text.len(), &mut None, &[]);
        if spans.iter().all(|span| span.order == MARKER) {
            return None;
        }
        let mut out = Vec::with_capacity(text.len());
        self.write(text, &(0..text.len()), spans, &mut out, report);
        Some(out)
    }
}

/// `line` without the spaces it ends with.
fn trimmed(line: &[u8]) -> &[u8] {
    let end = line
        .iter()
        .rposition(|byte| !matches!(byte, b' ' | b'\t'))
        .map_or(0, |last| last + 1);
    line.get(..end).unwrap_or_default()
}

/// Whether `at` is in one of `lines`.
fn within(lines: &[Range<usize>], at: usize) -> bool {
    lines.iter().any(|line| line.contains(&at))
}

/// Whether one of `markers`, which are in order and apart, shares text with
/// `range`.
fn overlaps(markers: &[Span], range: &Range<usize>) -> bool {
    let next = markers.partition_point(|marker| marker.range.end <= range.start);
    markers
        .get(next)
        .is_some_and(|marker| marker.range.start < range.end)
}

/// Whether `marker` can be told from what is around it: one line, not blank,
/// and not ending the way it begins. `***` beside an asterisk could be found in
/// two places, and a second pass would read another text than the first wrote.
fn stands_alone(marker: &str) -> bool {
    let bytes = marker.as_bytes();
    !marker.trim().is_empty()
        && line_end(bytes).is_none()
        && !(1..bytes.len()).any(|at| bytes.get(at..).is_some_and(|end| bytes.starts_with(end)))
}

#[cfg(test)]
mod tests;
