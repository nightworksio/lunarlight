//! Where a file's lines and elements are, and how it writes what it holds:
//! what an edit reads before it writes, so that what it writes looks as if
//! the file's author had.

use std::ops::{ControlFlow, Range};

use super::literal::Quote;
use super::read::{Array, Item, Node};
use super::scan::Scan;

/// A file's text, and where things are in it.
#[derive(Clone, Copy)]
pub(super) struct Layout<'t> {
    pub(super) scan: Scan<'t>,
}

/// What is after an element: its comma, where it has one, the byte after
/// that comma or after the element, and the start of the next line where
/// nothing but space and comments is between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Tail {
    pub(super) comma: Option<usize>,
    pub(super) after: usize,
    pub(super) line: Option<usize>,
}

/// How the file writes what it holds, read from the whole of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Style {
    /// The quotes most of its strings are in.
    pub(super) quote: Quote,
    /// What an element on lines of its own is indented by, past the line
    /// of the array it is in.
    pub(super) unit: String,
    /// Whether an array on lines of its own has a comma after its last
    /// element.
    pub(super) trailing: bool,
    /// The line end its first line ends with.
    pub(super) end: &'static str,
}

impl<'t> Layout<'t> {
    pub(super) const fn new(text: &'t str) -> Self {
        Self {
            scan: Scan { text, depth: 0 },
        }
    }

    pub(super) const fn text(self) -> &'t str {
        self.scan.text
    }

    fn slice(self, from: usize, to: usize) -> &'t str {
        self.text().get(from..to).unwrap_or_default()
    }

    /// The first byte of the line `at` is on.
    pub(super) fn line_start(self, at: usize) -> usize {
        let before = self.slice(0, at);
        before.rfind('\n').map_or(0, |end| end.saturating_add(1))
    }

    /// The space the line `at` is on starts with.
    pub(super) fn indent(self, at: usize) -> &'t str {
        self.indent_of_line(self.line_start(at))
    }

    /// The space the line that starts at `start` starts with.
    fn indent_of_line(self, start: usize) -> &'t str {
        let line = self.slice(start, self.text().len());
        let length = line
            .len()
            .saturating_sub(line.trim_start_matches([' ', '\t']).len());
        self.slice(start, start.saturating_add(length))
    }

    /// Whether nothing but space and comments is before `at` on its line.
    pub(super) fn heads(self, at: usize) -> bool {
        self.scan.space(self.line_start(at)).ok() == Some(at)
    }

    /// The start of the next line, where nothing but space and comments is
    /// between `at` and it.
    pub(super) fn rest_of_line(self, at: usize) -> Option<usize> {
        // Each step goes a byte or more on, so there are no more steps than
        // bytes. An element is in an array, so a line is past it, or what
        // closes the array.
        let mut steps = 0..=self.text().len();
        let walked = steps.try_fold(at, |at, _| match self.scan.byte(at) {
            Some(b'\n') => ControlFlow::Break(Some(at.saturating_add(1))),
            Some(b' ' | b'\t' | b'\r') => ControlFlow::Continue(at.saturating_add(1)),
            Some(b'#' | b'/') => self
                .past_comment(at)
                .map_or(ControlFlow::Break(None), ControlFlow::Continue),
            _ => ControlFlow::Break(None),
        });
        walked.break_value().flatten()
    }

    /// The end of the comment at `at` on its own line, or nothing where no
    /// comment is at `at`.
    fn past_comment(self, at: usize) -> Option<usize> {
        let after = self.scan.space(at).ok()?;
        let inside = self.slice(at, after);
        // Space past a comment's own line is the next line's.
        let end = inside
            .find('\n')
            .map_or(after, |end| at.saturating_add(end));
        (end != at).then_some(end)
    }

    /// What is after `item`.
    pub(super) fn tail(self, item: &Item) -> Tail {
        let next = self.scan.space(item.at.end).unwrap_or(item.at.end);
        let comma = (self.scan.byte(next) == Some(b',')).then_some(next);
        let after = comma.map_or(item.at.end, |comma| comma.saturating_add(1));
        Tail {
            comma,
            after,
            line: self.rest_of_line(after),
        }
    }

    /// Where `item`, the element at `index` of `array` on lines of its own,
    /// starts with the comments above it: the first of the lines of
    /// comments straight above its own line, after the element before it.
    pub(super) fn block_start(self, array: &Array, index: usize, item: &Item) -> usize {
        let lower = index
            .checked_sub(1)
            .and_then(|before| array.items.get(before))
            .map_or(array.open, |before| self.tail(before).after);
        let mut start = self.line_start(item.at.start);
        while let Some(end) = start.checked_sub(1) {
            let above = self.line_start(end);
            let line = self.slice(above, end).trim_matches([' ', '\t', '\r']);
            let comment = line.starts_with("//")
                || line.starts_with("/*")
                || line.starts_with('*')
                || (line.starts_with('#') && !line.starts_with("#["));
            // The line `lower` is on holds the element before, or the
            // array's bracket, which nothing above it belongs to.
            if above <= self.line_start(lower) || !comment {
                break;
            }
            start = above;
        }
        start
    }

    /// Whether the elements of `array` are on lines of their own: a line
    /// ends between its opening bracket and its first element, or its
    /// closing bracket where it has none.
    pub(super) fn lined(self, array: &Array) -> bool {
        let first = array
            .items
            .first()
            .map_or(array.close(), |item| item.at.start);
        self.slice(array.open, first).contains('\n')
    }

    /// The elements of `array` that the one at `index` is aligned with:
    /// it and those on the lines straight above and below it, each on lines
    /// of its own, with no blank line, and nothing else, between.
    pub(super) fn group(self, array: &Array, index: usize) -> Range<usize> {
        let items = &array.items;
        let own = |at: usize| items.get(at).filter(|item| self.heads(item.at.start));
        let next = |at: usize| {
            let below = at.saturating_add(1);
            let (Some(item), Some(next)) = (items.get(at), own(below)) else {
                return false;
            };
            self.tail(item).line == Some(self.block_start(array, below, next))
        };
        if own(index).is_none() {
            return index..index;
        }
        let mut start = index;
        while let Some(before) = start.checked_sub(1).filter(|before| next(*before)) {
            start = before;
        }
        let mut end = index;
        while next(end) {
            end = end.saturating_add(1);
        }
        start..end.saturating_add(1)
    }

    /// The column, in characters from the start of the line, the `=>` of
    /// the elements `group` of `array` are aligned in: where two or more
    /// have a key, each `=>` is in that column, and one has more than a
    /// space before it.
    pub(super) fn aligned(self, array: &Array, group: Range<usize>) -> Option<usize> {
        let mut column = None;
        let mut keyed = 0_usize;
        let mut padded = false;
        for item in array.items.get(group).unwrap_or_default() {
            let (Some(key), Some(arrow)) = (&item.key, item.arrow) else {
                continue;
            };
            let at = self.column(arrow);
            if column.is_some_and(|column| column != at) {
                return None;
            }
            column = Some(at);
            keyed = keyed.saturating_add(1);
            padded |= self.slice(key.end, arrow).len() > 1;
        }
        column.filter(|_| keyed > 1 && padded)
    }

    /// The column of `at`, in characters from the start of its line.
    pub(super) fn column(self, at: usize) -> usize {
        self.slice(self.line_start(at), at).chars().count()
    }

    /// How the file writes what `root` holds.
    pub(super) fn style(self, root: &Array) -> Style {
        let (mut single, mut double) = (0_usize, 0_usize);
        let (mut with, mut without) = (0_usize, 0_usize);
        let mut unit = None;
        let mut arrays = vec![root];
        while let Some(array) = arrays.pop() {
            let lined = self.lined(array);
            if let (true, Some(last)) = (lined, array.items.last()) {
                if self.tail(last).comma.is_some() {
                    with = with.saturating_add(1);
                } else {
                    without = without.saturating_add(1);
                }
            }
            // The array's own indent, read once and only where an element
            // of it is on a line of its own.
            let mut outer = None;
            // Where the space before the next element starts: after the
            // element before it, or the array's opening bracket.
            let mut gap = array.open;
            for item in &array.items {
                let quoted = item.key.iter().map(|key| key.start);
                let text = match &item.value {
                    Node::Text { at, .. } => Some(at.start),
                    Node::Array(inner) => {
                        arrays.push(inner);
                        None
                    }
                    Node::Kept(_) => None,
                };
                for at in quoted.chain(text) {
                    let skip = usize::from(matches!(self.scan.byte(at), Some(b'b' | b'B')));
                    match self.scan.byte(at.saturating_add(skip)) {
                        Some(b'\'') => single = single.saturating_add(1),
                        Some(b'"') => double = double.saturating_add(1),
                        _ => {}
                    }
                }
                let from = std::mem::replace(&mut gap, item.at.end);
                if unit.is_some() || !lined {
                    continue;
                }
                // An element heads its line only where a line ends between it
                // and what is before it, and that line starts in the space
                // between the two. Where none ends there, a comma is in that
                // space, and it does not: a line ends before the first
                // element of an array on lines of its own. Reading only that space, and never back over a line other
                // elements share, keeps the whole of this linear in the
                // file: a file of many elements on one line would be read
                // back over for each of them.
                let start = self
                    .slice(from, item.at.start)
                    .rfind('\n')
                    .map_or(from, |feed| from.saturating_add(feed).saturating_add(1));
                if self.scan.space(start).ok() != Some(item.at.start) {
                    continue;
                }
                let outer = *outer.get_or_insert_with(|| self.indent(array.at.start));
                unit = self
                    .indent_of_line(start)
                    .strip_prefix(outer)
                    .filter(|unit| !unit.is_empty());
            }
        }
        Style {
            quote: if double > single {
                Quote::Double
            } else {
                Quote::Single
            },
            unit: unit.unwrap_or("    ").to_owned(),
            trailing: with >= without,
            end: crate::lined::line_end(self.text()),
        }
    }
}
