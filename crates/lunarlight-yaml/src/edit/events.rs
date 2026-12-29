//! The events a text reads as, each with where it is written, by which an
//! edit is found and checked.
//!
//! No edit is a guess: the text an edit writes is read again, and it is
//! handed back only where its events are those of the old text but for the
//! ones the edit says it writes. A slip in where its bytes are placed, which
//! would change another value with it, is refused as [`Kind::Layout`]
//! instead of handed back.
//!
//! [`Kind::Layout`]: crate::Kind::Layout

use std::ops::Range;

use saphyr_parser::{Event, Parser, ScalarStyle};

use super::{Scalar, after_dash, opens_flow, same, scalar_end, unindented};
use crate::Quoting;
use crate::offsets::Offsets;
use crate::read::own;

/// An event of the parser, and where it is.
pub(super) struct Read<'t> {
    pub(super) event: Event<'t>,
    pub(super) start: usize,
    /// Where the parser says the event ends.
    pub(super) end: usize,
    /// Where what the text says up to and with the event ends: past the
    /// last scalar, alias, `-` of an item written as nothing, or bracket.
    pub(super) last: usize,
    /// The same, past the blank lines a block scalar may read as its own.
    pub(super) tail: usize,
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
pub(super) fn events(text: &str) -> Vec<Read<'_>> {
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
                end,
                last,
                tail,
            }
        })
        .collect()
}

/// What each of `events` says, wherever it is.
pub(super) fn said<'e, 't>(events: &'e [Read<'t>]) -> impl Iterator<Item = &'e Event<'t>> {
    events.iter().map(|read| &read.event)
}

/// Whether `new` says what `old` does but for the events of `old` in
/// `range`, which an edit writes as the events `written` takes: those of
/// `new` from the start of `range` on, up to the ones that say what the
/// rest of `old` does.
pub(super) fn but<'t>(
    old: &[Read<'t>],
    new: &[Read<'t>],
    range: &Range<usize>,
    written: impl FnOnce(&[Read<'t>]) -> bool,
) -> bool {
    let (Some(before), Some(after)) = (old.get(..range.start), old.get(range.end..)) else {
        return false;
    };
    let Some(end) = new.len().checked_sub(after.len()) else {
        return false;
    };
    let (Some(head), Some(fresh), Some(tail)) = (
        new.get(..before.len()),
        new.get(before.len()..end),
        new.get(end..),
    ) else {
        return false;
    };
    said(head).eq(said(before)) && said(tail).eq(said(after)) && written(fresh)
}

/// Whether `written` is one scalar that says what `value` does, to the
/// readers `quoting` names, with no anchor and no tag: what an edit writes
/// in a scalar's place, or as an item.
pub(super) fn holds(written: &[Read<'_>], value: Scalar<'_>, quoting: Quoting) -> bool {
    matches!(
        written,
        [Read { event: Event::Scalar(said, style, 0, None), .. }]
            if same(said, *style, value, quoting)
    )
}

/// Whether `written` is what adding the keys of `path` writes, each a
/// mapping within the one before but the last, which holds `value`: each
/// key, a mapping opened after each but the last, `value`, and the mappings
/// closed again. None has an anchor or a tag.
pub(super) fn keyed(
    written: &[Read<'_>],
    path: &[&str],
    value: Scalar<'_>,
    quoting: Quoting,
) -> bool {
    let mut events = said(written);
    let opened = path.len().saturating_sub(1);
    for (number, name) in path.iter().enumerate() {
        let named = matches!(
            events.next(),
            Some(Event::Scalar(key, _, 0, None)) if **key == **name
        );
        let nested =
            number >= opened || matches!(events.next(), Some(Event::MappingStart(0, None)));
        if !(named && nested) {
            return false;
        }
    }
    let valued = matches!(
        events.next(),
        Some(Event::Scalar(said, style, 0, None)) if same(said, *style, value, quoting)
    );
    let closed = (0..opened).all(|_| matches!(events.next(), Some(Event::MappingEnd)));
    valued && closed && events.next().is_none()
}

#[cfg(test)]
mod tests;
