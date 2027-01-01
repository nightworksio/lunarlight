//! A body that holds many things of many people, sifted before it is read:
//! one that cannot be read by itself takes none of the others with it.
//!
//! A homeserver hands a bot what every member of every room wrote, in one
//! body, and Matrix bounds how long an event is and not how deep it nests
//! (<https://spec.matrix.org/latest/client-server-api/#size-limits>). Read
//! as one document, a single event nested past the bound refuses the whole
//! body; the homeserver sends it again, or the next sync starts from the
//! same place, and one member has stopped every command in every room.
//!
//! So each item of the list a reader is after is read by itself first, and
//! one that cannot be read is written as [`UNREAD`] in its place. What is
//! left is then read as strictly as any body, each member named once and the
//! whole within its bounds.
//!
//! What lies beside the way to the list, such as what a stranger sent the
//! bot's device or an invitation's state, is nothing the reader asks for,
//! and is written as [`UNREAD`] with no look at what it holds.

use std::ops::Range;

use lunarlight_json::{Limits, Options, Value, parse_object, parse_unique};

/// What stands in the place of an item that cannot be read, and of what
/// nobody asked for: a number, which is no event, no message and no list,
/// and one byte, so that a body is never longer sifted than it was.
const UNREAD: u8 = b'0';

/// One step of the way from a body to its list.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Step<'s> {
    /// The member of this name.
    Named(&'s str),
    /// Every member, whatever its name, such as each room of a sync.
    Each,
}

impl Step<'_> {
    /// Whether it leads through the member `name`.
    fn leads(self, name: &str) -> bool {
        match self {
            Self::Named(named) => named == name,
            Self::Each => true,
        }
    }
}

/// `body`, each item of the list `way` leads to that is no object nested so
/// that the whole stays within `depth`, with each member named once, written
/// as [`UNREAD`]. A member of the body itself that `beside` names is kept as
/// it is written, and every other array and object off the way is written as
/// [`UNREAD`] too. None where the body, or what is opened on the way to the
/// list, is not JSON or names a member twice.
pub(crate) fn sifted(
    body: &[u8],
    depth: usize,
    way: &[Step<'_>],
    beside: &[&str],
) -> Option<Vec<u8>> {
    let mut written = Vec::with_capacity(body.len());
    sift(body, depth, way, beside, &mut written)?;
    Some(written)
}

/// Writes `text`, one array or object that may nest `depth` deep, as
/// [`sifted`] says. It calls itself once for each step of `way` alone,
/// however deep the text nests.
fn sift(
    text: &[u8],
    depth: usize,
    way: &[Step<'_>],
    beside: &[&str],
    written: &mut Vec<u8>,
) -> Option<()> {
    let within = depth.saturating_sub(1);
    let held = held(text);
    let names = names(text, &held)?;
    let mut from = 0;
    for (range, name) in held.iter().zip(&names) {
        written.extend_from_slice(text.get(from..range.start)?);
        let item = text.get(range.clone())?;
        match way.split_first() {
            None if readable(item, within) => written.extend_from_slice(item),
            Some((step, rest)) if step.leads(name) => sift(item, within, rest, &[], written)?,
            Some(_) if beside.contains(&name.as_str()) => written.extend_from_slice(item),
            _ => written.push(UNREAD),
        }
        from = range.end;
    }
    written.extend_from_slice(text.get(from..)?);
    Some(())
}

/// Whether `item` is read by itself: one object, nested at most `depth`
/// deep, each of its members named once.
fn readable(item: &[u8], depth: usize) -> bool {
    let limits = Limits::default().bytes(item.len()).depth(depth);
    parse_object(item, &Options::new().limits(limits)).is_ok()
}

/// Where each array and object directly in `text`, itself an array or an
/// object, stands. What is in them is passed over by its brackets and its
/// strings alone, so one that is no JSON inside still ends where its
/// brackets do.
fn held(text: &[u8]) -> Vec<Range<usize>> {
    let mut held = Vec::new();
    let mut open = 0_usize;
    let mut from = 0;
    let mut at = 0;
    while let Some(byte) = text.get(at) {
        let next = match byte {
            b'"' => closed(text, at),
            _ => at.saturating_add(1),
        };
        match byte {
            b'{' | b'[' => {
                if open == 1 {
                    from = at;
                }
                open = open.saturating_add(1);
            }
            b'}' | b']' => {
                if open == 2 {
                    held.push(from..next);
                }
                open = open.saturating_sub(1);
            }
            _ => {}
        }
        at = next;
    }
    held
}

/// Where the string whose opening quote is at `start` of `text` ends: just
/// after its closing quote, or at the end of a text that closes it nowhere.
fn closed(text: &[u8], start: usize) -> usize {
    let mut at = start.saturating_add(1);
    while let Some(byte) = text.get(at) {
        at = match byte {
            b'"' => return at.saturating_add(1),
            b'\\' => at.saturating_add(2),
            _ => at.saturating_add(1),
        };
    }
    text.len()
}

/// The name of each array and object of `text` that stands at `held`,
/// nothing for an item of an array. They are read as JSON is, with each of
/// those values empty, so an escape in a name is read and a name written
/// twice is refused.
fn names(text: &[u8], held: &[Range<usize>]) -> Option<Vec<String>> {
    let mut outer = Vec::new();
    let mut from = 0;
    for range in held {
        outer.extend_from_slice(text.get(from..range.start)?);
        outer.extend_from_slice(b"[]");
        from = range.end;
    }
    outer.extend_from_slice(text.get(from..)?);
    let outer = std::str::from_utf8(&outer).ok()?;
    let limits = Limits::default().bytes(outer.len()).depth(2);
    let read = parse_unique(outer, &Options::new().limits(limits)).ok()?;
    let names = read
        .root()
        .children()
        .filter(|child| matches!(child.value(), Value::Array(_)))
        .map(|child| child.name().to_owned())
        .collect();
    Some(names)
}

#[cfg(test)]
mod tests;
