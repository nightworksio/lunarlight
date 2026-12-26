//! How the spans a text loses are written: the markers that stand for
//! them, and the names a known value is shown by in its marker.

use std::cmp::Ordering;
use std::ops::Range;

use lunarlight_secret::{Secret, redaction};

use super::{MARKER, Rules, Span, line_end, start};
use crate::drawn::drawn_at;
use crate::taken::{Mark, Shown};

/// The longest name, in bytes, a known value is shown by in its marker.
/// A name is a configuration's word for a secret, and a longer one is more
/// likely a value than a name, and makes a log line hard to read.
pub(crate) const LONGEST_SHOWN_NAME: usize = 64;

/// The signs a name shown in a marker may hold beside the ASCII letters and
/// digits: none that ends a marker, begins another, or breaks a line.
pub(crate) const SHOWN_NAME_SIGNS: &str = "-._";

/// Whether a known value of `name` is shown by it in its marker: a name of
/// one to [`LONGEST_SHOWN_NAME`] ASCII letters, digits and
/// [`SHOWN_NAME_SIGNS`]. Any other is written as no name, since a name that
/// could hold anything could hold a secret, or a marker's end.
fn is_shown(name: &str) -> bool {
    (1..=LONGEST_SHOWN_NAME).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || SHOWN_NAME_SIGNS.as_bytes().contains(&byte))
}

impl Rules {
    /// The marker of `value`, a text a document holds: drawn from it, where
    /// markers are.
    pub(crate) fn marker_of(&self, value: &str) -> String {
        self.key
            .as_ref()
            .map_or_else(|| self.marker.clone(), |key| key.marker(value.as_bytes()))
    }

    /// Whether `value`, a text a document holds, is a marker already.
    pub(crate) fn is_marker(&self, value: &str) -> bool {
        value == self.marker
            || (self.key.is_some()
                && drawn_at(value.as_bytes(), 0).is_some_and(|marker| marker.end == value.len()))
    }

    /// Where the pattern at `pattern` of the automaton is in `text`, found
    /// at `range`. Of a drawn marker, the last pattern where they are drawn,
    /// only the beginning is looked for, and the rest is read here: nothing
    /// where it is not one.
    pub(super) fn found(
        &self,
        text: &[u8],
        pattern: usize,
        range: Range<usize>,
    ) -> Option<Range<usize>> {
        let last = self.exact.patterns_len().saturating_sub(1);
        if self.key.is_some() && pattern == last {
            drawn_at(text, range.start)
        } else {
            Some(range)
        }
    }

    /// The marker `mark` is written as: the one that names it, the one drawn
    /// from its value, or the marker.
    pub(super) fn written<'m>(&'m self, mark: &'m Mark) -> &'m str {
        match mark.shown {
            Shown::Named(at) => self.named.get(at).map_or(&self.marker, String::as_str),
            Shown::Open | Shown::Plain => mark.drawn.as_deref().unwrap_or(&self.marker),
        }
    }

    /// The markers `spans` of `text` are written as, in a part that starts
    /// at `from`, each drawn from its value where markers are.
    pub(super) fn marked(&self, text: &[u8], spans: Vec<Span>, from: usize) -> Marked {
        let mut marked = Marked::new(spans, from, |order| self.shown(order));
        if let Some(key) = &self.key {
            for mark in &mut marked.marks {
                let value = mark.value.clone().and_then(|value| text.get(value));
                mark.drawn = value.map(|value| key.marker(value));
            }
        }
        marked
    }
}

/// The markers that spans are written as.
pub(super) struct Marked {
    /// Where the text starts to be written: past what a span that began
    /// before the part covers, as a marker written earlier answers for it.
    pub(super) from: usize,
    pub(super) marks: Vec<Mark>,
    /// How far the last mark, or a span before the part, stands for.
    pub(super) covered: usize,
}

impl Marked {
    /// The markers `spans` are written as, in a part that starts at `from`.
    /// Spans that overlap, or that join the one before, are one marker,
    /// shown as each span of it is by `shown`, the order of its rule.
    ///
    /// A marker is written between the quote of a span that asks for one
    /// where it stands for exactly that span. Where it stands for more, what
    /// is around the span is gone with it, and so is what the quotes were
    /// for.
    pub(super) fn new(mut spans: Vec<Span>, from: usize, shown: impl Fn(usize) -> Shown) -> Self {
        spans.sort_by_key(|span| (span.range.start, span.order));
        let mut marked = Self {
            from,
            marks: Vec::new(),
            covered: from,
        };
        // The quote that a span asks the last mark to be written between, and
        // where that span ends.
        let mut quoted: Option<(usize, Range<usize>)> = None;
        // Where the text the last mark is drawn from ends, and whether it is
        // a part of a value alone.
        let mut value = Value::default();
        for Span {
            range,
            order,
            joins,
            quote,
            part,
        } in spans
        {
            let taken = order != MARKER;
            let starts = range.start > marked.covered || (range.start == marked.covered && !joins);
            if marked.marks.is_empty() && starts {
                marked.from = marked.covered;
            }
            marked.covered = marked.covered.max(range.end);
            match marked.marks.last_mut() {
                Some(last) if !starts => {
                    if range.start == last.range.start {
                        value.and(range.end, part);
                        last.value = value.of(range.start);
                        if let Some(quote) = quote {
                            quoted = Some((range.end, quote));
                        }
                    }
                    last.range.end = marked.covered;
                    last.taken |= taken;
                    last.shown = last.shown.and(shown(order));
                }
                _ if starts => {
                    marked.quote_last(quoted.take());
                    quoted = quote.map(|quote| (range.end, quote));
                    value = Value {
                        end: range.end,
                        part,
                    };
                    marked.marks.push(Mark {
                        value: value.of(range.start),
                        drawn: None,
                        range: range.start..marked.covered,
                        order,
                        taken,
                        shown: shown(order),
                        quote: None,
                    });
                }
                _ => {}
            }
        }
        marked.quote_last(quoted);
        if marked.marks.is_empty() {
            marked.from = marked.covered;
        }
        marked
    }

    /// Writes the last mark between `quoted`'s quote, where it stands for
    /// exactly what ends where `quoted` says.
    fn quote_last(&mut self, quoted: Option<(usize, Range<usize>)>) {
        if let (Some(last), Some((end, quote))) = (self.marks.last_mut(), quoted)
            && last.range.end == end
        {
            last.quote = Some(quote);
        }
    }
}

/// Where the longest text a rule took from where a mark starts ends, and
/// whether it is a part of a value alone.
#[derive(Clone, Copy, Default)]
struct Value {
    end: usize,
    part: bool,
}

impl Value {
    /// Takes in a span from the same start that ends at `end`, and is a
    /// `part` of a value or not: the longest says, and of two as long,
    /// either that says it is a part.
    fn and(&mut self, end: usize, part: bool) {
        match end.cmp(&self.end) {
            Ordering::Less => {}
            Ordering::Equal => self.part |= part,
            Ordering::Greater => *self = Self { end, part },
        }
    }

    /// The range it is, from `start`, where it is a value.
    fn of(self, start: usize) -> Option<Range<usize>> {
        (!self.part).then_some(start..self.end)
    }
}

/// How each of `known` is shown, where the known values are named, and the
/// named markers that shows them, each once: a value of a name that is shown
/// by the marker that names it, and one of none, or of a name that is not,
/// as the marker.
pub(super) fn shown(known: &[&Secret<String>]) -> (Vec<String>, Vec<Shown>) {
    let mut walls: Vec<String> = Vec::new();
    let shown = known
        .iter()
        .map(|secret| match secret.name().filter(|name| is_shown(name)) {
            Some(name) => {
                let wall = redaction(Some(name));
                Shown::Named(
                    walls
                        .iter()
                        .position(|held| *held == wall)
                        .unwrap_or_else(|| {
                            walls.push(wall);
                            walls.len().saturating_sub(1)
                        }),
                )
            }
            None => Shown::Plain,
        })
        .collect();
    (walls, shown)
}

/// `markers`, in the order they start, those that share text made one.
pub(super) fn apart(mut markers: Vec<Span>) -> Vec<Span> {
    markers.sort_by_key(start);
    let mut apart: Vec<Span> = Vec::with_capacity(markers.len());
    for marker in markers {
        match apart.last_mut() {
            Some(last) if marker.range.start < last.range.end => {
                last.range.end = last.range.end.max(marker.range.end);
            }
            _ => apart.push(marker),
        }
    }
    apart
}

/// Whether `marker` can be told from what is around it: one line, not blank,
/// and not ending the way it begins. `***` beside an asterisk could be found in
/// two places, and a second pass would read another text than the first wrote.
pub(super) fn stands_alone(marker: &str) -> bool {
    let bytes = marker.as_bytes();
    !marker.trim().is_empty()
        && line_end(bytes).is_none()
        && !(1..bytes.len()).any(|at| bytes.get(at..).is_some_and(|end| bytes.starts_with(end)))
}
