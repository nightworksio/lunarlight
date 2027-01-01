//! A body that holds many things of many people, each read by itself: one
//! that cannot be read takes none of the others with it.
//!
//! A homeserver hands a bot what every member of every room wrote, in one
//! body, and Matrix bounds how long an event is and not how deep it nests
//! (<https://spec.matrix.org/latest/client-server-api/#size-limits>). Read
//! as one document, a single event nested past the bound refuses the whole
//! body; the homeserver sends it again, or the next sync starts from the
//! same place, and one member has stopped every command in every room.
//!
//! So a body is read as its outer part, in which each item of the list a
//! reader is after is only named, and each item is read when it is asked
//! for. The outer part is read as strictly as any body, each member named
//! once. Only one item is ever held as a tree, so a long body of items
//! written to take much room takes no more than one of them does.
//!
//! What lies beside the way to the list, such as what a stranger sent the
//! bot's device or an invitation's state, is nothing the reader asks for,
//! and is let go of with no look at what it holds.

use std::ops::Range;

use lunarlight_json::{Document, Limits, Node, Options, Value, parse_object, parse_unique};

/// What stands in the outer part for what nobody asked for: a number, which
/// is no list and no object.
const BESIDE: &[u8] = b"0";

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

/// A body taken apart: its outer part, and each item of the lists in it.
pub(crate) struct Apart<'b> {
    /// The body, each array or object in its lists written as `[n]`, the
    /// place of that item among `items`. No other array holds a number: what
    /// else is an array or an object is on the way, kept, or [`BESIDE`].
    outer: Vec<u8>,
    items: Vec<&'b [u8]>,
    /// How deep the whole body may nest.
    depth: usize,
    /// How deep an item may, for the whole to stay within that.
    within: usize,
}

impl<'b> Apart<'b> {
    /// `body`, which may nest `depth` deep, taken apart at the lists `way`
    /// leads to. A member of the body itself that `beside` names is kept in
    /// the outer part as it is written. None where the body, or what is
    /// opened on the way to a list, is not JSON or names a member twice.
    pub(crate) fn of(
        body: &'b [u8],
        depth: usize,
        way: &[Step<'_>],
        beside: &[&str],
    ) -> Option<Self> {
        let mut apart = Self {
            outer: Vec::new(),
            items: Vec::new(),
            depth,
            within: depth.saturating_sub(way.len()).saturating_sub(1),
        };
        apart.take(body, way, beside)?;
        Some(apart)
    }

    /// Writes `text`, one array or object, to the outer part, as
    /// [`of`](Self::of) says. It calls itself once for each step of `way`
    /// alone, however deep the text nests.
    fn take(&mut self, text: &'b [u8], way: &[Step<'_>], beside: &[&str]) -> Option<()> {
        let held = held(text);
        let names = names(text, &held)?;
        let mut from = 0;
        for (range, name) in held.iter().zip(&names) {
            self.outer.extend_from_slice(text.get(from..range.start)?);
            let item = text.get(range.clone())?;
            match way.split_first() {
                None => {
                    let place = self.items.len();
                    self.outer
                        .extend_from_slice(format!("[{place}]").as_bytes());
                    self.items.push(item);
                }
                Some((step, rest)) if step.leads(name) => self.take(item, rest, &[])?,
                Some(_) if beside.contains(&name.as_str()) => self.outer.extend_from_slice(item),
                Some(_) => self.outer.extend_from_slice(BESIDE),
            }
            from = range.end;
        }
        self.outer.extend_from_slice(text.get(from..)?);
        Some(())
    }

    /// The outer part, one object, each member in it named once. None where
    /// the body is no object.
    pub(crate) fn outer(&self) -> Option<Document<'_>> {
        read(&self.outer, self.depth)
    }

    /// The item that `node`, one of a list of the outer part, stands for,
    /// where it can be read: one object, each member named once, nested no
    /// deeper than the whole body may.
    pub(crate) fn item(&self, node: &Node<'_>) -> Option<Document<'b>> {
        let Value::Array(named) = node.value() else {
            return None;
        };
        let place = usize::try_from(named.get(0)?.as_u64()?).ok()?;
        read(self.items.get(place)?, self.within)
    }
}

/// `text` read as one object, each member named once, nested at most
/// `depth` deep.
fn read(text: &[u8], depth: usize) -> Option<Document<'_>> {
    let limits = Limits::default().bytes(text.len()).depth(depth);
    parse_object(text, &Options::new().limits(limits)).ok()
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
