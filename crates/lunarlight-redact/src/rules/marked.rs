//! How the spans a text loses are written: the markers that stand for
//! them, and the names a known value is shown by in its marker.

use std::cmp::Ordering;
use std::ops::Range;

use lunarlight_secret::{Secret, redaction};

use super::{MARKER, Rules, Span, line_end, start};
use crate::drawn::drawn_at;
use crate::report::Report;
use crate::taken::{Mark, Shown};

/// The longest name, in bytes, a known value is shown by in its marker.
/// A name is a configuration's word for a secret, and a longer one is more
/// likely a value than a name, and makes a log line hard to read.
pub(crate) const LONGEST_SHOWN_NAME: usize = 64;

/// The signs a name shown in a marker may hold beside the ASCII letters and
/// digits: none that ends a marker, begins another, or breaks a line.
pub(crate) const SHOWN_NAME_SIGNS: &str = "-._";

/// The fewest bytes a marker has. A shorter one is a sign text is full of,
/// `*` or `-`, which a known value holds more often than not, and a reader
/// searching a log for it finds everywhere.
pub(crate) const SHORTEST_MARKER: usize = 3;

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

    /// Whether `value`, a text a document holds, is a marker already, or the
    /// text a known value is replaced by.
    pub(crate) fn is_marker(&self, value: &str) -> bool {
        value == self.marker
            || self.replacements.iter().any(|text| text == value)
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
    pub(crate) fn written<'m>(&'m self, mark: &'m Mark) -> &'m str {
        match mark.shown {
            Shown::Named(at) => self.named.get(at).map_or(&self.marker, String::as_str),
            Shown::Open | Shown::Plain => mark.drawn.as_deref().unwrap_or(&self.marker),
        }
    }

    /// The markers `spans` of `text` are written as, in a part that starts
    /// at `from`, each drawn from its value where markers are. One that a
    /// text before this one left `open` is the first of them, drawn already.
    pub(super) fn marked(
        &self,
        text: &[u8],
        spans: Vec<Span>,
        from: usize,
        open: Option<Mark>,
    ) -> Marked {
        let mut marked = Marked::new(spans, from, open, |order| self.shown(order));
        if let Some(key) = &self.key {
            for mark in &mut marked.marks {
                if let Some(value) = mark.value.clone().and_then(|value| text.get(value)) {
                    mark.drawn = Some(key.marker(value));
                }
            }
        }
        marked
    }

    /// Writes the marker of a mark left `open`, which a line too long to be
    /// read is in as well. No name is written, as none says what such a line
    /// holds.
    pub(crate) fn close(&self, open: Mark, out: &mut Vec<u8>, report: &mut Report) {
        let mark = Mark {
            shown: Shown::Plain,
            ..open
        };
        out.extend(self.written(&mark).as_bytes());
        self.count(mark.order, report);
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
    /// Whether the last mark goes on over the lines of a private key after
    /// the one the key begins on. What is in those names it no more.
    joined: bool,
}

impl Marked {
    /// The markers `spans` are written as, in a part that starts at `from`.
    /// Spans that overlap, or that join the one before, are one marker,
    /// shown as each span of it is by `shown`, the order of its rule, but for
    /// what is on the lines of a private key after the one it begins on: a
    /// stream has written the marker by then. A mark that the text before
    /// left `open` goes on from `from`.
    ///
    /// A marker is written between the quote of a span that asks for one
    /// where it stands for exactly that span. Where it stands for more, what
    /// is around the span is gone with it, and so is what the quotes were
    /// for.
    pub(super) fn new(
        mut spans: Vec<Span>,
        from: usize,
        open: Option<Mark>,
        shown: impl Fn(usize) -> Shown,
    ) -> Self {
        spans.sort_by_key(|span| (span.range.start, span.order));
        let open = open.map(|mark| Mark {
            range: from..from,
            value: None,
            ..mark
        });
        let mut marked = Self {
            from,
            marks: open.into_iter().collect(),
            covered: from,
            joined: false,
        };
        // Where in this text the last mark starts: one left open, nowhere.
        let mut begun = None;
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
            // What follows the last break of a text is a line of nothing.
            // Whether the key goes on there is said by what comes after it.
            if joins && range.is_empty() {
                continue;
            }
            let taken = order != MARKER;
            let starts = range.start > marked.covered || (range.start == marked.covered && !joins);
            if marked.marks.is_empty() && starts {
                marked.from = marked.covered;
            }
            marked.covered = marked.covered.max(range.end);
            match marked.marks.last_mut() {
                Some(last) if !starts => {
                    if begun == Some(range.start) {
                        value.and(range.end, part);
                        last.value = value.of(range.start);
                        if let Some(quote) = quote {
                            quoted = Some((range.end, quote));
                        }
                    }
                    last.range.end = marked.covered;
                    // A known value that holds a marker from its first
                    // byte is what the mark is written and counted for. Markers
                    // are apart, so what overlaps one that is left is taken.
                    if !last.taken {
                        last.order = order;
                        last.taken = true;
                    }
                    marked.joined |= joins;
                    if !marked.joined {
                        last.shown = last.shown.and(shown(order));
                    }
                }
                _ if starts => {
                    marked.quote_last(quoted.take());
                    marked.joined = false;
                    begun = Some(range.start);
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

    /// Takes out the last mark where it goes on past `end` and is named, and
    /// so is not written yet: a value of another name that starts further on
    /// and overlaps it would make it the plain marker.
    pub(super) fn left_open(&mut self, end: usize) -> Option<Mark> {
        let open = self.covered > end && !self.joined;
        self.marks
            .pop_if(|last| open && matches!(last.shown, Shown::Named(_)))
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

/// How known values are written: by the marker, by their names, or as a text
/// the caller chose for them.
#[derive(Default)]
pub(crate) struct Showing<'r> {
    pub(super) by_name: bool,
    /// The text each known value is replaced by, by its place among them,
    /// where it has one of its own.
    replaced: Vec<Option<&'r str>>,
}

impl<'r> Showing<'r> {
    /// Values written by the marker that names them, where `by_name`, and by
    /// the marker elsewhere.
    pub(crate) fn by_name(by_name: bool) -> Self {
        Self {
            by_name,
            ..Self::default()
        }
    }

    /// The same, where each value is replaced by the text at its place in
    /// `replaced`, if there is one.
    pub(crate) fn replacing(self, replaced: Vec<Option<&'r str>>) -> Self {
        Self { replaced, ..self }
    }

    /// The text of its own that each value is replaced by, in the order of
    /// the values, and none for every one past those it was told of.
    pub(super) fn replacements(self) -> impl Iterator<Item = Option<&'r str>> {
        self.replaced.into_iter().chain(std::iter::repeat(None))
    }
}

/// How each of `known` is shown, which has a text of its own that replaces it
/// or none, and the markers beside `marker` that shows them, each once: a
/// value with such a text by that, one of a name that is shown by the marker
/// that names it, where values are shown `by_name`, and every other by the
/// marker.
///
/// Nothing is said of any where none is shown otherwise than by the marker.
pub(super) fn shown(
    marker: &str,
    by_name: bool,
    known: &[(&Secret<String>, Option<&str>)],
) -> (Vec<String>, Vec<Shown>) {
    let mut walls: Vec<String> = Vec::new();
    if !by_name && known.iter().all(|(_, replacement)| replacement.is_none()) {
        return (walls, Vec::new());
    }
    let shown = known
        .iter()
        .map(|(secret, replacement)| {
            let name = || secret.name().filter(|name| by_name && is_shown(name));
            let wall = match replacement {
                Some(text) => (*text).to_owned(),
                None => match name() {
                    Some(name) => redaction(Some(name)),
                    None => return Shown::Plain,
                },
            };
            if wall == marker {
                return Shown::Plain;
            }
            Shown::Named(
                walls
                    .iter()
                    .position(|held| *held == wall)
                    .unwrap_or_else(|| {
                        walls.push(wall);
                        walls.len().saturating_sub(1)
                    }),
            )
        })
        .collect();
    (walls, shown)
}

/// Whether `text`, which replaces a known value, can be told from what is
/// around it, and from each of `others`, the markers a redactor writes beside
/// it: none of them begins within another, or as another does.
pub(super) fn is_told_apart<'o>(text: &str, others: impl IntoIterator<Item = &'o str>) -> bool {
    stands_alone(text)
        && others
            .into_iter()
            .filter(|other| *other != text)
            .all(|other| {
                !(begins_within(text, other)
                    || begins_within(other, text)
                    || other.starts_with(text)
                    || text.starts_with(other))
            })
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

/// Whether `marker` can be told from what is around it: one line of at least
/// [`SHORTEST_MARKER`] bytes, not blank, and not ending the way it begins.
/// `***` beside an asterisk could be found in two places, and a second pass
/// would read another text than the first wrote.
pub(super) fn stands_alone(marker: &str) -> bool {
    marker.len() >= SHORTEST_MARKER
        && !marker.trim().is_empty()
        && line_end(marker.as_bytes()).is_none()
        && !begins_within(marker, marker)
}

/// Whether `other` begins within `marker`, past its start, so that the end
/// of `marker` may be the beginning of `other`. Of a marker `x[`, an `x`
/// before `[REDACTED:DB]` would be found as one, and be kept from the rules
/// that take it out where another marker follows.
pub(super) fn begins_within(marker: &str, other: &str) -> bool {
    (1..marker.len()).any(|at| {
        let end = marker.bytes().skip(at);
        end.zip(other.bytes()).all(|(one, other)| one == other)
    })
}
