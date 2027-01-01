//! A list of many people's things, each item read by itself: one that
//! cannot be read takes none of the others with it.
//!
//! A service hands over what many strangers wrote in one text, a batch of
//! events or every message of every room, and bounds how long an item is
//! and not how deep it nests. Read as one document, a single item nested
//! past the bound refuses the whole text. Whoever sent it sends it again,
//! and one stranger has stopped everybody's.
//!
//! So a text is read as its outer part, in which each item of the list a
//! reader is after is only named, and each item is read when it is asked
//! for. The outer part is read as strictly as any text, each key named
//! once. Only one item need ever be held as a tree, so a long text of items
//! written to take much room takes no more than one of them does.
//!
//! An item ends where its brackets do, so one that is no JSON inside costs
//! no other either. The text is walked once for each step of the way to the
//! list, and a call is made for each step alone, however deep it nests.

use std::ops::Range;

use crate::document::{Document, Node, Value};
use crate::parse::{parse_object, parse_unique};
use crate::{Error, Kind, Limits, Options};

/// What stands in the outer part for what nobody asked for: a number, which
/// is no list and no object.
const BESIDE: &[u8] = b"0";

/// One step of the way from a text's own value to the lists in it that an
/// [`Itemised`] reads item by item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toward<'s> {
    /// The member of this name.
    Named(&'s str),
    /// Every member, whatever its name.
    Each,
}

impl Toward<'_> {
    /// Whether it leads through the member `name`.
    fn leads(self, name: &str) -> bool {
        match self {
            Self::Named(named) => named == name,
            Self::Each => true,
        }
    }
}

/// A text whose lists are read item by item: its outer part, and each item.
///
/// ```
/// use lunarlight_json::{Itemised, Kind, Options, Toward};
///
/// let text = br#"{"next":"s2","events":[{"id":1},{"id":2,"id":3},{"id":4}]}"#;
/// let read = Itemised::of(text, &Options::new(), &[Toward::Named("events")], &[])?;
/// let outer = read.outer()?;
/// assert_eq!(outer.root().get("next".into()).and_then(|next| next.as_str()), Some("s2"));
///
/// let events = outer.root().get("events".into()).expect("it has events");
/// let read: Vec<_> = events
///     .children()
///     .filter_map(|event| read.item(&event))
///     .map(|event| event.read().map(|event| event.text().to_owned()))
///     .collect();
/// assert_eq!(read[0].as_deref(), Ok(r#"{"id":1}"#));
/// assert_eq!(read[1].as_ref().map_err(|error| error.reason()), Err(Kind::Repeated));
/// assert_eq!(read[2].as_deref(), Ok(r#"{"id":4}"#));
/// # Ok::<(), lunarlight_json::Error>(())
/// ```
pub struct Itemised<'t> {
    outer: Pieces<'t>,
    items: Vec<Item<'t>>,
    /// How deep the whole text may nest.
    depth: usize,
    /// How deep an item may, for the whole to stay within that.
    within: usize,
}

/// How many items it has, and nothing of what they say.
impl std::fmt::Debug for Itemised<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Itemised")
            .field("items", &self.items.len())
            .finish_non_exhaustive()
    }
}

/// An item of an [`Itemised`]: an array or an object that is not read yet.
#[derive(Clone, Copy)]
pub struct Item<'t> {
    bytes: &'t [u8],
    depth: usize,
}

/// How long it is, and nothing of what it says.
impl std::fmt::Debug for Item<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Item")
            .field("bytes", &self.bytes.len())
            .finish_non_exhaustive()
    }
}

impl<'t> Item<'t> {
    /// Its bytes, as they are written.
    #[must_use]
    pub const fn bytes(&self) -> &'t [u8] {
        self.bytes
    }

    /// How deep it may nest, for the text it is in to stay within its
    /// limits.
    #[must_use]
    pub const fn most_depth(&self) -> usize {
        self.depth
    }

    /// The item, read as [`parse_object`] reads a text of its own.
    ///
    /// # Errors
    ///
    /// As [`parse_object`], each place counted in the item's own bytes and
    /// the depth in its own levels: to place it in the whole text would read
    /// that text again for every item that is off.
    pub fn read(&self) -> Result<Document<'t>, Error> {
        parse_object(self.bytes, &within(self.bytes.len(), self.depth))
    }
}

impl<'t> Itemised<'t> {
    /// `bytes`, within the limits of `options`, taken apart at the lists
    /// `way` leads to: the text's own value where it is empty.
    ///
    /// What lies beside the way is let go of with no look at what it holds,
    /// and reads as `0` in the outer part, but for a member of the text's own
    /// value that `beside` names, which is kept there as it is written.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLarge`] for more bytes than the limits allow, before any is
    /// read, and as [`parse_unique`] where the text, or what is opened on the
    /// way to a list, is not JSON around its items or names a key twice.
    pub fn of(
        bytes: &'t [u8],
        options: &Options,
        way: &[Toward<'_>],
        beside: &[&str],
    ) -> Result<Self, Error> {
        let most = options.limits.most_bytes();
        if bytes.len() > most {
            return Err(Error::in_bytes(Kind::TooLarge { limit: most }, bytes, most));
        }
        let depth = options.limits.most_depth();
        let mut itemised = Self {
            outer: Pieces::of(bytes),
            items: Vec::new(),
            depth,
            within: depth.saturating_sub(way.len()).saturating_sub(1),
        };
        itemised.take(0..bytes.len(), way, beside)?;
        Ok(itemised)
    }

    /// Writes the value at `span`, one array or object, to the outer part,
    /// as [`of`](Self::of) says. It calls itself once for each step of `way`
    /// alone, however deep the text nests.
    fn take(
        &mut self,
        span: Range<usize>,
        way: &[Toward<'_>],
        beside: &[&str],
    ) -> Result<(), Error> {
        let source = self.outer.source;
        let held = held(source, &span);
        let names = names(source, &span, &held, self.depth)?;
        let mut from = span.start;
        for (range, name) in held.into_iter().zip(&names) {
            let (start, end) = (range.start, range.end);
            self.outer.copy(from..start);
            match way.split_first() {
                None => {
                    let place = self.items.len();
                    self.outer.put(format!("[{place}]").as_bytes(), start);
                    self.items.push(Item {
                        bytes: source.get(range).unwrap_or_default(),
                        depth: self.within,
                    });
                }
                Some((step, rest)) if step.leads(name) => self.take(range, rest, &[])?,
                Some(_) if beside.contains(&name.as_str()) => self.outer.copy(range),
                Some(_) => self.outer.put(BESIDE, start),
            }
            from = end;
        }
        self.outer.copy(from..span.end);
        Ok(())
    }

    /// The outer part, each item of its lists a value that
    /// [`item`](Self::item) reads. Its spans count in its own text.
    ///
    /// # Errors
    ///
    /// As [`parse_unique`], each place counted in the whole text.
    pub fn outer(&self) -> Result<Document<'_>, Error> {
        self.outer.read(self.depth)
    }

    /// The item that `node`, one of a list of the outer part, stands for.
    /// None where it stands for none, as it is a scalar.
    #[must_use]
    pub fn item(&self, node: &Node<'_>) -> Option<Item<'t>> {
        let Value::Array(named) = node.value() else {
            return None;
        };
        let place = usize::try_from(named.get(0)?.as_u64()?).ok()?;
        self.items.get(place).copied()
    }

    /// Every item, in the order they are written.
    #[must_use]
    pub fn items(&self) -> &[Item<'t>] {
        &self.items
    }
}

/// The options a text of `bytes` bytes is read with, `depth` deep.
fn within(bytes: usize, depth: usize) -> Options {
    let limits = Limits::default().depth(depth);
    Options::new().limits(limits.bytes(bytes))
}

/// A text written of pieces of `source`, which knows where each was.
struct Pieces<'t> {
    source: &'t [u8],
    text: Vec<u8>,
    /// Where each piece starts, in the text and in `source`.
    starts: Vec<(usize, usize)>,
}

impl<'t> Pieces<'t> {
    const fn of(source: &'t [u8]) -> Self {
        Self {
            source,
            text: Vec::new(),
            starts: Vec::new(),
        }
    }

    /// Writes the bytes of the source at `range`.
    fn copy(&mut self, range: Range<usize>) {
        let start = range.start;
        self.put(self.source.get(range).unwrap_or_default(), start);
    }

    /// Writes `bytes` for what starts at `start` of the source.
    fn put(&mut self, bytes: &[u8], start: usize) {
        self.starts.push((self.text.len(), start));
        self.text.extend_from_slice(bytes);
    }

    /// The text read, each key once and `depth` deep, what is wrong placed
    /// in the source.
    fn read(&self, depth: usize) -> Result<Document<'_>, Error> {
        let text = std::str::from_utf8(&self.text)
            .map_err(|wrong| self.refused(Kind::Unexpected, wrong.valid_up_to()))?;
        parse_unique(text, &within(text.len(), depth))
            .map_err(|error| self.refused(error.reason(), error.at()))
    }

    /// The refusal of `kind` at the byte `at` of the text.
    fn refused(&self, kind: Kind, at: usize) -> Error {
        let before = self.starts.partition_point(|(start, _)| *start <= at);
        let (start, from) = self
            .starts
            .get(before.saturating_sub(1))
            .copied()
            .unwrap_or_default();
        let past = at.saturating_sub(start);
        Error::in_bytes(kind, self.source, from.saturating_add(past))
    }
}

/// Where each array and object directly in the value at `span` of `source`
/// stands. What is in them is passed over by its brackets and its strings
/// alone, so one that is no JSON inside still ends where its brackets do.
fn held(source: &[u8], span: &Range<usize>) -> Vec<Range<usize>> {
    let text = source.get(..span.end).unwrap_or_default();
    let mut held = Vec::new();
    let mut open = 0_usize;
    let mut from = 0;
    let mut at = span.start;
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

/// The name of each array and object directly in the value at `span` of
/// `source`, which stand at `held`: nothing for an item of an array. They
/// are read as JSON is, with each of those values empty, so an escape in a
/// name is read and a name written twice is refused. What does not close is
/// not at `held`, and is read as it is, `depth` deep.
fn names(
    source: &[u8],
    span: &Range<usize>,
    held: &[Range<usize>],
    depth: usize,
) -> Result<Vec<String>, Error> {
    let mut outline = Pieces::of(source);
    let mut from = span.start;
    for range in held {
        outline.copy(from..range.start);
        outline.put(b"[]", range.start);
        from = range.end;
    }
    outline.copy(from..span.end);
    let read = outline.read(depth)?;
    let names = read
        .root()
        .children()
        .filter(|child| matches!(child.value(), Value::Array(_)))
        .map(|child| child.name().to_owned())
        .collect();
    Ok(names)
}

#[cfg(test)]
mod tests;
