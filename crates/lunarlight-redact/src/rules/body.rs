//! The body of a private key whose end stands on a line with no beginning
//! above it: the lines the end runs back over, and those a stream holds as
//! an end still to come may.

use std::ops::Range;

use super::{Carried, MARKER, Rules, Span, breaks, lines, within};
use crate::block::{FULL, Line, Open, RUN, body_end, count};
use crate::scan::{self, is_space};
use crate::shape::Shape;

/// The most lines a stream holds back for an end still to come: those one end
/// runs back over, and as many again above an end that stands among them.
const MOST_HELD: usize = 2 * RUN;

impl Rules {
    /// Adds the private key that ends in `line` where none began before it:
    /// the lines of its body right above it, after `floor`, and its end.
    pub(super) fn run_back(
        &self,
        given: &[u8],
        floor: usize,
        line: &Range<usize>,
        unread: &[Range<usize>],
        spans: &mut Vec<Span>,
    ) {
        let Some(order) = self.shapes.iter().position(Shape::is_block) else {
            return;
        };
        let text = given.get(line.clone()).unwrap_or_default();
        let Some(end) = self.key_lines.first_end(text) else {
            return;
        };
        let before = count(text.get(..end.start).unwrap_or_default());
        let body = |above: Range<usize>| {
            let read = !within(unread, above.start);
            let above = given.get(above).unwrap_or_default();
            read.then(|| self.key_lines.body(above, before)).flatten()
        };
        if let Some(start) = run_start(given, floor, line.start, body) {
            spans.push(Span::new(
                start..line.start.saturating_add(end.end),
                self.first_shape().saturating_add(order),
            ));
        }
    }

    /// Where to let go of an unfinished `text` instead of at `until`, the
    /// start of a line: before each line that the end of a private key may run
    /// back over in some reading, an end that is still to come or one that
    /// stands in a line that is held.
    ///
    /// One rule says which those are. A reading takes the front off a word at
    /// most, and leaves a marker there, over which no end runs back. So the
    /// lines an end reaches in any reading each end as a line of a body does as
    /// they arrived, up to the first whose word has more before it. That is
    /// asked of the text as it is, and of no rule: what the readings take need
    /// not be known.
    ///
    /// Two things are told from it. What the first reading takes as a key that
    /// was open before `text`, as `carried` says, is gone whole. And no more
    /// than [`MOST_HELD`] lines are held: [`spans`](Self::spans) reads the ends
    /// in what is held with what is let go of before them.
    pub(crate) fn held_back(&self, text: &[u8], until: usize, carried: Option<&Carried>) -> usize {
        if !self.shapes.iter().any(Shape::is_block) {
            return until;
        }
        let open = carried.and_then(|carried| carried.open);
        let floor = self.after_key(text.get(..until).unwrap_or_default(), open);
        let (mut to, mut next) = (until, until);
        // How many lines more the ends below may run back over, and whether
        // the next is the nearest to one of them, which alone may be short.
        let (mut left, mut nearest) = (RUN, true);
        for _ in 0..MOST_HELD {
            let Some(line) = previous(text, floor, next).filter(|_| left > 0) else {
                break;
            };
            let start = line.start;
            let line = text.get(line).unwrap_or_default();
            let Some(word) = body_end(line) else { break };
            let ahead = line.get(..word.start).unwrap_or_default();
            let top = ahead.last().is_some_and(|byte| !is_space(*byte));
            let ends = self.key_lines.first_end(ahead).is_some();
            // A marker may be written between quotes, and the one after it is
            // of the word then.
            let full = word.len().saturating_add(usize::from(top)) >= FULL;
            // The lines after a key that begins in a line are its own. Holding
            // them is no fault, so it is asked only of a line that would be
            // held for the end of its word.
            let keeps = top && !ends && self.key_lines.found(line).1.is_some();
            if keeps || !(full || nearest) {
                break;
            }
            if full {
                to = start;
            }
            left = match (ends, top) {
                (true, _) => RUN,
                (false, true) => 0,
                (false, false) => left.saturating_sub(1),
            };
            nearest = ends;
            next = start;
        }
        to
    }

    /// The private keys that begin before `until` and end in a line from
    /// there on, before `wall`, the marker that is next. `floor` is as
    /// [`run_back`](Self::run_back) has it.
    pub(super) fn ends_after(
        &self,
        text: &[u8],
        floor: usize,
        until: usize,
        wall: usize,
        unread: &[Range<usize>],
    ) -> Vec<Span> {
        let mut spans = Vec::new();
        for line in lines(text.get(until..wall).unwrap_or_default()) {
            let line = until.saturating_add(line.start)..until.saturating_add(line.end);
            // A line that is not read ends no key, and no end runs back over it.
            if within(unread, line.start) {
                break;
            }
            self.run_back(text, floor, &line, unread, &mut spans);
            // Nor over a line that is of no body.
            if text.get(line).and_then(body_end).is_none() {
                break;
            }
        }
        let before = ..until;
        spans.retain(|span| before.contains(&span.range.start));
        spans
    }

    /// Where the lines of `text` that are of the key that is `open` before it
    /// end: at the first that is not one or that a marker is in, as no key goes
    /// on past one, or at the end of `text`. A key is read here as a reading
    /// does: the one that begins last in a line is the one that goes on after
    /// it.
    fn after_key(&self, text: &[u8], open: Option<Open>) -> usize {
        if open.is_none() {
            return 0;
        }
        let found = self.exact.try_find_overlapping_iter(text);
        let walls = found.into_iter().flatten().filter_map(|found| {
            let pattern = found.pattern().as_usize();
            let wall = self.found(text, pattern, found.range())?;
            (self.order(pattern) == MARKER).then_some(wall.start)
        });
        let before = text.get(..walls.min().unwrap_or(text.len()));
        let end = scan::back(before.unwrap_or_default(), |byte| !breaks(byte));
        let mut key = open;
        for line in lines(text.get(..end).unwrap_or_default()) {
            let read = text.get(line.clone()).unwrap_or_default();
            let within = key
                .as_mut()
                .is_some_and(|key| matches!(self.key_lines.read(read, key), Line::Within));
            if !within {
                return line.start;
            }
            let (begun, open) = self.key_lines.found(read);
            if !begun.is_empty() {
                key = open;
            }
        }
        end
    }
}

/// Where the body of a key begins whose lines end right above the line at
/// `at`, read back from it as far as `floor` and as [`RUN`] lines: at the
/// last word of the first of them. `body` is where that word is in a line
/// that can be of one. The nearest may be of any length, as a key's last line
/// is; the others are full. Nothing where none is, as a word on a line of its
/// own is no key.
fn run_start(
    text: &[u8],
    floor: usize,
    at: usize,
    mut body: impl FnMut(Range<usize>) -> Option<Range<usize>>,
) -> Option<usize> {
    let mut at = at;
    let mut start = None;
    for taken in 0..RUN {
        let Some(line) = previous(text, floor, at) else {
            break;
        };
        let Some(word) = body(line.clone()) else {
            break;
        };
        let full = word.len() >= FULL;
        if taken > 0 && !full {
            break;
        }
        // The nearest line alone may be short, and a short one is no start.
        if full {
            start = Some(line.start.saturating_add(word.start));
        }
        at = line.start;
    }
    start
}

/// The line before the one that starts at `at`, where it starts at `floor`
/// or after it.
fn previous(text: &[u8], floor: usize, at: usize) -> Option<Range<usize>> {
    let (&last, rest) = text.get(floor..at)?.split_last()?;
    // A Windows break is one.
    let rest = match last {
        b'\n' => rest.strip_suffix(b"\r").unwrap_or(rest),
        _ => rest,
    };
    let start = scan::back(rest, |byte| !breaks(byte));
    Some(floor.saturating_add(start)..floor.saturating_add(rest.len()))
}
