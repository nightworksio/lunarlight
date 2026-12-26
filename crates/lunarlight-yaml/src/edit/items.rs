//! An item of a sequence added or taken out, with every other byte of the
//! text as it was.
//!
//! [`push`] adds an item after a sequence's last, [`insert_at`] adds one at
//! an index, and [`remove_at`] takes one out. Each is given the path of the
//! sequence, as [`set`](super::set) is given that of a scalar.
//!
//! # Where an item is written
//!
//! In a block sequence an item is a line of its own, its `-` at the column
//! of the others. It goes right after the lines of the item before it, and
//! after the comments written deeper than the `-` straight below them, which
//! are that item's. So a comment above an item stays above it, and an item
//! added first goes above the comment that stands right above the first.
//!
//! In brackets an item goes right before the one whose index it takes, or
//! after the last, on the same line, or on one of its own where the items
//! beside it are. Whether the last item has a `,` after it is kept.
//!
//! # What goes with an item
//!
//! An item that is taken out takes its own lines, and a comment at the end
//! of the last of them. Every other comment stays, and so does every blank
//! line. A block sequence cannot be empty, so where its last item goes, what
//! is left is `[]`, after the `:` of its key or where the item stood.
//!
//! # No edit is a guess
//!
//! The text that would be written is read again, and it is handed back only
//! where it says what the old one did but for the one item. Where it does
//! not, as where a comment left behind would be read as a line of the block
//! above it, or where an item cannot go without a comment that is not its
//! own, the edit is refused as [`Kind::Layout`].

use std::ops::Range;

use lunarlight_lines::{Ends, split};
use saphyr_parser::{Event, Parser, ScalarStyle};

use super::{
    Scalar, after_dash, after_line, column, index, line_end, opening, opens_flow, same, scalar_end,
    spell, unindented,
};
use crate::offsets::Offsets;
use crate::read::{blanks, own};
use crate::{Error, Kind, Options, read};

/// `text` with `value` added as an item after the last of the sequence at
/// `path`.
///
/// ```
/// use lunarlight_yaml::Options;
/// use lunarlight_yaml::edit::{Scalar, push};
///
/// let text = "hosts:\n  - a # the first\n  # The one beside it.\n  - b\nport: 80\n";
/// let added = push(text, &["hosts"], Scalar::Text("c"), &Options::new())?;
/// assert_eq!(added, text.replace("  - b\n", "  - b\n  - c\n"));
/// # Ok::<(), lunarlight_yaml::Error>(())
/// ```
///
/// # Errors
///
/// Whatever [`read`] refuses the text for. [`Kind::NoPath`] where a key or
/// an index on the path is not there, [`Kind::Mismatch`] where the path
/// steps into a scalar, names an item by what is no index or names what is
/// no sequence, and [`Kind::Shared`] where it reaches the sequence through
/// an alias or an anchor. [`Kind::Layout`] where the item cannot be written
/// there with every other value as it is. The bounds of `options` over the
/// text that would be written, as [`read`] refuses it.
pub fn push(
    text: &str,
    path: &[&str],
    value: Scalar<'_>,
    options: &Options,
) -> Result<String, Error> {
    added(text, path, None, value, options)
}

/// `text` with `value` added to the sequence at `path` as its item at
/// `index`, from 0, before the one that has it. The number of its items is
/// the index after its last.
///
/// # Errors
///
/// As [`push`], and [`Kind::NoPath`] where `index` is past the sequence's
/// end.
pub fn insert_at(
    text: &str,
    path: &[&str],
    index: usize,
    value: Scalar<'_>,
    options: &Options,
) -> Result<String, Error> {
    added(text, path, Some(index), value, options)
}

/// `text` without the item at `index`, from 0, of the sequence at `path`,
/// whatever the item is.
///
/// ```
/// use lunarlight_yaml::Options;
/// use lunarlight_yaml::edit::remove_at;
///
/// let options = Options::new();
/// let one = remove_at("hosts:\n  # Kept.\n  - a\n  - b\n", &["hosts"], 0, &options)?;
/// assert_eq!(one, "hosts:\n  # Kept.\n  - b\n");
/// let none = remove_at(&one, &["hosts"], 0, &options)?;
/// assert_eq!(none, "hosts: []\n  # Kept.\n");
/// # Ok::<(), lunarlight_yaml::Error>(())
/// ```
///
/// # Errors
///
/// As [`push`], [`Kind::NoPath`] where the sequence has no such item, and
/// [`Kind::Shared`] where the item holds an anchor, which an alias
/// elsewhere may name.
pub fn remove_at(
    text: &str,
    path: &[&str],
    index: usize,
    options: &Options,
) -> Result<String, Error> {
    read(text, options)?;
    let old = events(text);
    let list = List::find(text, &old, path)?;
    let item = list
        .items
        .get(index)
        .ok_or_else(|| list.refused(Kind::NoPath))?;
    let inside = old.get(item.clone()).unwrap_or_default();
    if let Some(shared) = inside.iter().find(|read| anchored(&read.event)) {
        return Err(Error::new(Kind::Shared, text, shared.start));
    }
    let written = list
        .without(index)
        .map(|cuts| applied(text, &cuts))
        .filter(|written| {
            let new = events(written);
            let kept = old.iter().take(item.start).chain(old.iter().skip(item.end));
            said(&new).eq(kept.map(|read| &read.event))
        })
        .ok_or_else(|| list.refused(Kind::Layout))?;
    read(&written, options)?;
    Ok(written)
}

/// `text` with `value` added at `index` of the sequence at `path`, or after
/// its last item.
fn added(
    text: &str,
    path: &[&str],
    index: Option<usize>,
    value: Scalar<'_>,
    options: &Options,
) -> Result<String, Error> {
    read(text, options)?;
    let old = events(text);
    let list = List::find(text, &old, path)?;
    let count = list.items.len();
    let index = index.unwrap_or(count);
    if index > count {
        return Err(list.refused(Kind::NoPath));
    }
    // The event the new item is before: the next item's first, or the end.
    let at = list.items.get(index).map_or(list.close, |item| item.start);
    let spelled = spell::scalar(value, None, list.open.is_some(), options.quoting);
    let written = list
        .with(index, &spelled)
        .map(|cuts| applied(text, &cuts))
        .filter(|written| {
            let new = events(written);
            let new_item = new.get(at).is_some_and(|read| {
                matches!(&read.event, Event::Scalar(said, style, 0, None)
                    if same(said, *style, value, options.quoting))
            });
            let others = || {
                let after = new.iter().skip(at.saturating_add(1));
                new.iter().take(at).chain(after).map(|read| &read.event)
            };
            new_item
                .then(others)
                .is_some_and(|others| said(&old).eq(others))
        })
        .ok_or_else(|| list.refused(Kind::Layout))?;
    read(&written, options)?;
    Ok(written)
}

/// Bytes of a text, and what is written in their place, one after another.
type Cut = (Range<usize>, String);

/// `text` with each of `cuts` made, which are in the text's order.
fn applied(text: &str, cuts: &[Cut]) -> String {
    let mut written = String::with_capacity(text.len());
    let mut from = 0;
    for (range, new) in cuts {
        written.push_str(text.get(from..range.start).unwrap_or_default());
        written.push_str(new);
        from = range.end;
    }
    written.push_str(text.get(from..).unwrap_or_default());
    written
}

/// An event of the parser, and where it is.
struct Read<'t> {
    event: Event<'t>,
    start: usize,
    /// Where what the text says up to and with the event ends: past the
    /// last scalar, alias, `-` of an item written as nothing, or bracket.
    last: usize,
    /// The same, past the blank lines a block scalar may read as its own.
    tail: usize,
}

/// What holds the value that is read next.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Holder {
    Sequence,
    Mapping,
    /// A collection in brackets.
    Flow,
}

/// The events of `text`, up to what the parser refuses.
fn events(text: &str) -> Vec<Read<'_>> {
    let offsets = Offsets::new(text);
    let mut open: Vec<Holder> = Vec::new();
    let (mut last, mut tail) = (0, 0);
    Parser::new_from_str(text)
        .map_while(Result::ok)
        .map(|(event, span)| {
            let start = offsets.byte(span.start.index());
            let end = offsets.byte(span.end.index());
            let reach = match &event {
                Event::Scalar(said, ScalarStyle::Plain, 0, None) if said.is_empty() => {
                    // Written as nothing, it is as long as the `-` it follows.
                    (open.last() == Some(&Holder::Sequence)).then(|| {
                        let dash = after_dash(text, start).unwrap_or(start);
                        (dash, dash)
                    })
                }
                Event::Scalar(_, style, ..) => {
                    Some((scalar_end(text, start, end, *style), unindented(text, end)))
                }
                Event::Alias(_) => Some((end, end)),
                Event::SequenceStart(..) | Event::MappingStart(..) => {
                    let flow = opens_flow(text, start, end);
                    open.push(match &event {
                        _ if flow => Holder::Flow,
                        Event::SequenceStart(..) => Holder::Sequence,
                        _ => Holder::Mapping,
                    });
                    let bracket = own(text, start).saturating_add(1);
                    flow.then_some((bracket, bracket))
                }
                Event::SequenceEnd | Event::MappingEnd => {
                    let bracket = start.saturating_add(1);
                    (open.pop() == Some(Holder::Flow)).then_some((bracket, bracket))
                }
                _ => None,
            };
            (last, tail) = reach.unwrap_or((last, tail));
            Read {
                event,
                start,
                last,
                tail,
            }
        })
        .collect()
}

/// What each of `events` says, wherever it is.
fn said<'e, 't>(events: &'e [Read<'t>]) -> impl Iterator<Item = &'e Event<'t>> {
    events.iter().map(|read| &read.event)
}

/// Whether `event` is a value that has an anchor.
const fn anchored(event: &Event<'_>) -> bool {
    match event {
        Event::Scalar(_, _, anchor, _)
        | Event::SequenceStart(anchor, _)
        | Event::MappingStart(anchor, _) => *anchor != 0,
        _ => false,
    }
}

/// The events of each value the collection at `node` holds: its items, or
/// its keys and their values in turn.
fn children(events: &[Read<'_>], node: usize) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut depth = 0_usize;
    let mut from = node.saturating_add(1);
    for (at, read) in events.iter().enumerate().skip(from) {
        match read.event {
            Event::SequenceStart(..) | Event::MappingStart(..) => {
                depth = depth.saturating_add(1);
            }
            Event::SequenceEnd | Event::MappingEnd if depth == 0 => break,
            Event::SequenceEnd | Event::MappingEnd => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 {
            let next = at.saturating_add(1);
            found.push(from..next);
            from = next;
        }
    }
    found
}

/// The sequence an edit is of.
struct List<'t, 'e> {
    text: &'t str,
    events: &'e [Read<'t>],
    /// Its event, that of each of its items and that of its end.
    node: usize,
    items: Vec<Range<usize>>,
    close: usize,
    /// Whether it is the value of a mapping's key.
    member: bool,
    /// Where its `[` is, where it has one.
    open: Option<usize>,
}

/// An item where it is written.
struct Placed {
    /// Its `-`, or its first character in brackets.
    start: usize,
    /// Where what it says ends.
    end: usize,
    /// The same, past the blank lines a block scalar may read as its own.
    tail: usize,
    /// The `,` after it, in brackets.
    comma: Option<usize>,
}

impl<'t, 'e> List<'t, 'e> {
    /// The sequence at `path` of `text`, which reads as `events`.
    fn find(text: &'t str, events: &'e [Read<'t>], path: &[&str]) -> Result<Self, Error> {
        let mut node = events
            .iter()
            .position(|read| !matches!(read.event, Event::StreamStart | Event::DocumentStart(_)))
            .unwrap_or_default();
        let mut member = false;
        let refused = |kind, node: usize| {
            let at = events.get(node).map_or(0, |read| read.start);
            Error::new(kind, text, at)
        };
        for step in path {
            let next = step_in(events, node, step).map_err(|kind| refused(kind, node))?;
            member = matches!(
                events.get(node).map(|read| &read.event),
                Some(Event::MappingStart(..))
            );
            node = next;
        }
        match events.get(node).map(|read| &read.event) {
            Some(Event::SequenceStart(0, _)) => {}
            Some(Event::SequenceStart(..) | Event::Alias(_)) => {
                return Err(refused(Kind::Shared, node));
            }
            _ => return Err(refused(Kind::Mismatch, node)),
        }
        let items = children(events, node);
        let start = events.get(node).map_or(0, |read| read.start);
        // What is written up to a `[` ends past it, and a block sequence's
        // first `-` is not counted yet.
        let open = events
            .get(node)
            .is_some_and(|read| read.last > start)
            .then_some(start);
        Ok(Self {
            text,
            events,
            node,
            close: items.last().map_or(node.saturating_add(1), |item| item.end),
            items,
            member,
            open,
        })
    }

    /// The refusal of an edit of this sequence.
    fn refused(&self, kind: Kind) -> Error {
        let at = self.events.get(self.node).map_or(0, |read| read.start);
        Error::new(kind, self.text, at)
    }

    /// The cuts that write `spelled` as the item at `index`.
    fn with(&self, index: usize, spelled: &str) -> Option<Vec<Cut>> {
        match self.open {
            Some(open) => {
                let (items, close) = self.in_brackets(open)?;
                Some(self.with_in_brackets(&(open..close), &items, index, spelled))
            }
            None => self.with_a_line(index, spelled),
        }
    }

    /// The cuts that take the item at `index` out.
    fn without(&self, index: usize) -> Option<Vec<Cut>> {
        match self.open {
            Some(open) => {
                let (items, close) = self.in_brackets(open)?;
                self.without_in_brackets(&(open..close), &items, index)
            }
            None => self.without_its_lines(index),
        }
    }

    /// The `:` of the key this block sequence is the value of.
    fn colon(&self) -> Option<usize> {
        let key = self.node.checked_sub(1)?;
        marked(self.text, self.events.get(key)?.last, ':')
    }

    /// Where the item whose events are `item` ends, which starts no earlier
    /// than `floor`: a value written as nothing ends past the `:` before it.
    fn ends(&self, item: &Range<usize>, floor: usize) -> Option<(usize, usize)> {
        let last = self.events.get(item.end.checked_sub(1)?)?;
        let end = last.last.max(floor);
        let end = marked(self.text, end, ':').map_or(end, |colon| colon.saturating_add(1));
        Some((end, last.tail.max(end)))
    }

    /// Each item of a block sequence, by its `-`.
    fn in_lines(&self) -> Option<Vec<Placed>> {
        let mut before = if self.member {
            self.colon()?.saturating_add(1)
        } else {
            self.events.get(self.node)?.start
        };
        let mut placed = Vec::with_capacity(self.items.len());
        for item in &self.items {
            let start = marked(self.text, before, '-')?;
            let (end, tail) = self.ends(item, start.saturating_add(1))?;
            before = end;
            placed.push(Placed {
                start,
                end,
                tail,
                comma: None,
            });
        }
        Some(placed)
    }

    /// Each item in the brackets that open at `open`, and where they close.
    fn in_brackets(&self, open: usize) -> Option<(Vec<Placed>, usize)> {
        let mut before = open.saturating_add(1);
        let mut placed = Vec::with_capacity(self.items.len());
        for item in &self.items {
            let start = self.events.get(item.start)?.start;
            let (end, tail) = self.ends(item, start)?;
            let comma = marked(self.text, end, ',');
            before = comma.map_or(end, |comma| comma.saturating_add(1));
            placed.push(Placed {
                start,
                end,
                tail,
                comma,
            });
        }
        Some((placed, marked(self.text, before, ']')?))
    }

    /// The cut that writes `spelled` as a line of a block sequence.
    fn with_a_line(&self, index: usize, spelled: &str) -> Option<Vec<Cut>> {
        let text = self.text;
        let placed = self.in_lines()?;
        let first = placed.first()?.start;
        let column = column(text, first);
        let (margin, end) = (" ".repeat(column), line_end(text));
        if let Some(before) = index.checked_sub(1) {
            let own = past_comments(text, after_line(text, placed.get(before)?.tail), column);
            let (range, lead) = opening(text, own);
            return Some(vec![(range, format!("{lead}{margin}- {spelled}{end}"))]);
        }
        let line = first.saturating_sub(column);
        let cut = if spaces(text, line..first) {
            let at = above(text, line);
            (at..at, format!("{margin}- {spelled}{end}"))
        } else {
            (first..first, format!("- {spelled}{end}{margin}"))
        };
        Some(vec![cut])
    }

    /// The cuts that take the lines of the item at `index` out of a block
    /// sequence, and leave `[]` where it was the only one.
    fn without_its_lines(&self, index: usize) -> Option<Vec<Cut>> {
        let text = self.text;
        let placed = self.in_lines()?;
        let item = placed.get(index)?;
        let line = item.start.saturating_sub(column(text, item.start));
        let alone = spaces(text, line..item.start);
        let past = after_line(text, item.end);
        if placed.len() == 1 {
            if self.member && alone {
                let after = self.colon()?.saturating_add(1);
                return Some(vec![
                    (after..after, " []".to_owned()),
                    (line..past, String::new()),
                ]);
            }
            let rest = text.get(item.end..)?;
            let length = rest.find(['\n', '\r']).unwrap_or(rest.len());
            let end = item.end.saturating_add(length);
            return Some(vec![(item.start..end, "[]".to_owned())]);
        }
        if alone {
            return Some(vec![(line..past, String::new())]);
        }
        // The first item of a sequence that starts on the line of what holds
        // it: the next one takes its place there.
        let next = placed.get(index.saturating_add(1))?.start;
        blank(text, past..next).then(|| vec![(item.start..next, String::new())])
    }

    /// The cuts that write `spelled` as the item at `index` of `items`,
    /// between the brackets at the ends of `brackets`.
    fn with_in_brackets(
        &self,
        brackets: &Range<usize>,
        items: &[Placed],
        index: usize,
        spelled: &str,
    ) -> Vec<Cut> {
        let text = self.text;
        let end = line_end(text);
        if let Some(next) = items.get(index) {
            let at = next.start;
            let new = match indentation(text, at) {
                Some(margin) => format!("{spelled},{end}{margin}"),
                None => format!("{spelled}, "),
            };
            return vec![(at..at, new)];
        }
        let Some(beside) = items.last() else {
            let inside = brackets.start.saturating_add(1)..brackets.end;
            let range = if blank(text, inside.clone()) {
                inside
            } else {
                brackets.end..brackets.end
            };
            return vec![(range, spelled.to_owned())];
        };
        let past = beside.past();
        let lined = indentation(text, beside.start).filter(|_| ends_line(text, past));
        match (lined, beside.comma) {
            (Some(margin), comma) => {
                let at = after_line(text, past);
                let (before, after) = if comma.is_some() {
                    ("", ",")
                } else {
                    (",", "")
                };
                vec![
                    (past..past, before.to_owned()),
                    (at..at, format!("{margin}{spelled}{after}{end}")),
                ]
            }
            (None, Some(_)) => vec![(past..past, format!(" {spelled},"))],
            (None, None) => vec![(past..past, format!(", {spelled}"))],
        }
    }

    /// The cuts that take the item at `index` of `items` out of the
    /// brackets at the ends of `brackets`.
    fn without_in_brackets(
        &self,
        brackets: &Range<usize>,
        items: &[Placed],
        index: usize,
    ) -> Option<Vec<Cut>> {
        let text = self.text;
        let item = items.get(index)?;
        let (from, past) = (item.start, item.past());
        let before = index.checked_sub(1).and_then(|before| items.get(before));
        let comma = before.and_then(|before| before.comma);
        let next = items.get(index.saturating_add(1));
        let mut cuts = Vec::new();
        // The last item without a `,` after it leaves one that has none.
        if let (Some(comma), None, None) = (comma, next, item.comma) {
            cuts.push((comma..comma.saturating_add(1), String::new()));
        }
        // From past the bracket or the `,` before it, and up to the next
        // item or the bracket after it, where no comment stands between.
        let opened = comma.unwrap_or(brackets.start).saturating_add(1);
        let closed = next.map_or(brackets.end, |next| next.start);
        // An item on lines of its own takes them whole, a comment at the end
        // of the last with them.
        let margin = indentation(text, from).filter(|_| ends_line(text, past));
        let gone = margin.map_or(past, |_| after_line(text, past));
        let (free, clear) = (blank(text, opened..from), blank(text, gone..closed));
        let range = if items.len() == 1 && free && clear {
            opened..closed
        } else if let Some(margin) = margin {
            from.saturating_sub(margin.len())..gone
        } else if next.is_some() && clear {
            from..closed
        } else if free {
            opened..past
        } else {
            from..past
        };
        cuts.push((range, String::new()));
        Some(cuts)
    }
}

impl Placed {
    /// Where it ends in brackets, past the `,` after it.
    fn past(&self) -> usize {
        self.comma.map_or(self.end, |comma| comma.saturating_add(1))
    }
}

/// The value `step` names in the collection at `node`, or why it names none.
fn step_in(events: &[Read<'_>], node: usize, step: &str) -> Result<usize, Kind> {
    let read = events.get(node).ok_or(Kind::NoPath)?;
    let found = match &read.event {
        Event::Alias(_) => return Err(Kind::Shared),
        Event::SequenceStart(..) | Event::MappingStart(..) if anchored(&read.event) => {
            return Err(Kind::Shared);
        }
        Event::SequenceStart(..) => {
            let index = index(step).ok_or(Kind::Mismatch)?;
            children(events, node).get(index).map(|item| item.start)
        }
        Event::MappingStart(..) => {
            children(events, node)
                .as_chunks::<2>()
                .0
                .iter()
                .find_map(|[key, value]| {
                    let key = events.get(key.start)?;
                    matches!(&key.event, Event::Scalar(name, ..) if name == step)
                        .then_some(value.start)
                })
        }
        _ => return Err(Kind::Mismatch),
    };
    found.ok_or(Kind::NoPath)
}

/// Where `mark` is, where it is what comes after byte `at` of `text`, past
/// white space, line ends and comments.
fn marked(text: &str, at: usize, mark: char) -> Option<usize> {
    let at = blanks(text, at);
    text.get(at..)?.starts_with(mark).then_some(at)
}

/// Whether `range` of `text` is spaces alone.
fn spaces(text: &str, range: Range<usize>) -> bool {
    text.get(range)
        .is_some_and(|text| text.trim_start_matches(' ').is_empty())
}

/// Whether `range` of `text` is white space and line ends alone.
fn blank(text: &str, range: Range<usize>) -> bool {
    text.get(range)
        .is_some_and(|text| text.trim_start_matches([' ', '\t', '\n', '\r']).is_empty())
}

/// What stands before byte `at` on its line, where it is white space alone.
fn indentation(text: &str, at: usize) -> Option<&str> {
    let before = text.get(..at)?;
    let line = before.trim_end_matches([' ', '\t']);
    line.ends_with(['\n', '\r'])
        .then(|| before.get(line.len()..))
        .flatten()
}

/// Whether nothing but white space and a comment comes after byte `at` on
/// its line, and another line does.
fn ends_line(text: &str, at: usize) -> bool {
    text.get(at..).is_some_and(|rest| {
        rest.trim_start_matches([' ', '\t'])
            .starts_with(['#', '\n', '\r'])
    })
}

/// Whether `line` holds a comment alone.
fn comment(line: &str) -> bool {
    line.trim_start_matches([' ', '\t']).starts_with('#')
}

/// `at`, where a line of `text` starts, moved past the lines from there on
/// that hold a comment alone, deeper than `column`.
fn past_comments(text: &str, at: usize, column: usize) -> usize {
    let rest = text.get(at..).unwrap_or_default();
    let past = split(rest, Ends::All)
        .take_while(|line| {
            let written = rest.get(line.content.clone()).unwrap_or_default();
            let margin = written
                .len()
                .saturating_sub(written.trim_start_matches(' ').len());
            comment(written) && margin > column
        })
        .last()
        .map_or(0, |line| line.whole.end);
    at.saturating_add(past)
}

/// `at`, where a line of `text` starts, moved up over the lines right above
/// it that hold a comment alone.
fn above(text: &str, at: usize) -> usize {
    let before = text.get(..at).unwrap_or_default();
    split(before, Ends::All)
        .take_while(|line| line.whole.start < at)
        .fold(None, |first, line| {
            let written = before.get(line.content).unwrap_or_default();
            let own = written.trim_start_matches('\u{feff}');
            let mark = written.len().saturating_sub(own.len());
            comment(own).then(|| first.unwrap_or(line.whole.start.saturating_add(mark)))
        })
        .unwrap_or(at)
}

#[cfg(test)]
mod tests;
