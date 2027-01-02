//! One CBOR item read whole, in one walk over its bytes.

use std::cmp::Ordering;

use crate::error::{Error, Reason};
use crate::head::Head;
use crate::item::{Integer, Item, Node, Shape};
use crate::limits::Limits;

/// One CBOR item, read in deterministic form within [`Limits`].
///
/// Its items borrow their bytes and their text from the bytes it was read
/// from, so reading copies nothing but where each item is.
#[derive(Debug, Clone)]
pub struct Document<'a> {
    bytes: &'a [u8],
    nodes: Vec<Node<'a>>,
    length: usize,
}

/// A map or an array the walk is inside of.
struct Open {
    /// Its node.
    node: usize,
    /// How many items it holds that are still to be read, a key and its
    /// value two.
    left: usize,
    /// Whether it is a map.
    map: bool,
    /// Whether the item read next is a key.
    key_next: bool,
    /// Where its last key was written, from its first byte to the byte
    /// after its last.
    last_key: Option<(usize, usize)>,
}

impl<'a> Document<'a> {
    /// The one item `bytes` hold, with nothing after it.
    ///
    /// # Errors
    ///
    /// Why the bytes are not one item in deterministic form within `limits`,
    /// [`Reason::Trailing`] where something follows it.
    pub fn read(bytes: &'a [u8], limits: Limits) -> Result<Self, Error> {
        let document = Self::read_prefix(bytes, limits)?;
        if document.length == bytes.len() {
            Ok(document)
        } else {
            Err(Error::at(Reason::Trailing, document.length))
        }
    }

    /// The item `bytes` begin with, whatever follows it, which
    /// [`length`](Self::length) says where it begins.
    ///
    /// `limits` bounds all of `bytes`, what follows the item among them.
    ///
    /// # Errors
    ///
    /// Why the bytes do not begin with an item in deterministic form within
    /// `limits`.
    pub fn read_prefix(bytes: &'a [u8], limits: Limits) -> Result<Self, Error> {
        if bytes.len() > limits.most_bytes() {
            return Err(Error::too_long(limits.most_bytes()));
        }
        let mut nodes: Vec<Node<'a>> = Vec::new();
        let mut open: Vec<Open> = Vec::new();
        let mut at = 0;
        loop {
            let head = Head::read(bytes, at)?;
            head.check(at)?;
            let most = limits.most_items();
            if nodes.len() >= most {
                return Err(Error::at(Reason::Items { most }, at));
            }
            let (shape, end) = shape(bytes, head, at, open.len(), limits)?;
            let index = nodes.len();
            nodes.push(Node {
                shape,
                start: at,
                end,
                // No more nodes are made than there are bytes.
                next: index.saturating_add(1),
            });
            let (start, count) = (at, held(shape));
            at = end;
            if count > 0 {
                open.push(Open {
                    node: index,
                    left: count,
                    map: matches!(shape, Shape::Map(_)),
                    key_next: true,
                    last_key: None,
                });
                continue;
            }
            // The item from `start` to `at` is whole: so is each map and
            // array it was the last item of.
            let mut start = start;
            loop {
                let Some(container) = open.last_mut() else {
                    return Ok(Self {
                        bytes,
                        nodes,
                        length: at,
                    });
                };
                if container.map {
                    if container.key_next {
                        keyed(bytes, container.last_key, (start, at))?;
                        container.last_key = Some((start, at));
                    }
                    container.key_next = !container.key_next;
                }
                container.left = container.left.saturating_sub(1);
                if container.left > 0 {
                    break;
                }
                let finished = container.node;
                open.pop();
                let after = nodes.len();
                if let Some(node) = nodes.get_mut(finished) {
                    node.end = at;
                    node.next = after;
                    start = node.start;
                }
            }
        }
    }

    /// The outermost item.
    #[must_use]
    pub fn root(&self) -> Item<'_> {
        Item::at(&self.nodes, self.bytes, 0)
    }

    /// How many bytes the item is written in, from the first.
    #[must_use]
    pub const fn length(&self) -> usize {
        self.length
    }
}

/// What the item whose head is `head`, at the byte `at`, holds, and the
/// byte after it, or after its head for a map or an array, inside `depth`
/// maps and arrays.
fn shape(
    bytes: &[u8],
    head: Head,
    at: usize,
    depth: usize,
    limits: Limits,
) -> Result<(Shape<'_>, usize), Error> {
    let truncated = Error::at(Reason::Truncated, at);
    // Every item takes a byte at least, so no item holds more than the
    // bytes after its head.
    let left = bytes.len().saturating_sub(head.end);
    // A length no usize holds is past the end of any bytes. An integer's
    // number is no length, so it is not asked of one.
    let length = || usize::try_from(head.argument).map_err(|_| truncated);
    match head.major {
        0 => Ok((Shape::Integer(Integer::unsigned(head.argument)), head.end)),
        1 => Ok((Shape::Integer(Integer::negative(head.argument)), head.end)),
        2 | 3 => {
            let length = length()?;
            let content = bytes
                .get(head.end..)
                .and_then(|rest| rest.get(..length))
                .ok_or(truncated)?;
            // The content lies within the bytes, so this never saturates.
            let end = head.end.saturating_add(length);
            if head.major == 2 {
                return Ok((Shape::Bytes(content), end));
            }
            let text = std::str::from_utf8(content).map_err(|_| Error::at(Reason::Utf8, at))?;
            Ok((Shape::Text(text), end))
        }
        4 | 5 => {
            let most = limits.most_depth();
            if depth >= most {
                return Err(Error::at(Reason::Depth { most }, at));
            }
            let length = length()?;
            let map = head.major == 5;
            let items = if map {
                length.checked_mul(2).ok_or(truncated)?
            } else {
                length
            };
            if items > left {
                return Err(truncated);
            }
            let shape = if map {
                Shape::Map(length)
            } else {
                Shape::Array(length)
            };
            Ok((shape, head.end))
        }
        // `Head::check` lets through only `false`, `true` and `null` of
        // major type 7, and refuses every tag.
        _ => Ok((
            match head.info {
                20 => Shape::Bool(false),
                21 => Shape::Bool(true),
                _ => Shape::Null,
            },
            head.end,
        )),
    }
}

/// How many items a node holds, a key and its value two.
const fn held(shape: Shape<'_>) -> usize {
    match shape {
        Shape::Array(items) => items,
        // Its count was doubled once already, when it was read.
        Shape::Map(entries) => entries.saturating_mul(2),
        _ => 0,
    }
}

/// Whether the key written from `key.0` to `key.1` may follow the one
/// written at `last`: only where its bytes come after them.
fn keyed(bytes: &[u8], last: Option<(usize, usize)>, key: (usize, usize)) -> Result<(), Error> {
    let Some((from, to)) = last else {
        return Ok(());
    };
    let before = bytes.get(from..to).unwrap_or_default();
    let now = bytes.get(key.0..key.1).unwrap_or_default();
    match before.cmp(now) {
        Ordering::Less => Ok(()),
        Ordering::Equal => Err(Error::at(Reason::DuplicateKey, key.0)),
        Ordering::Greater => Err(Error::at(Reason::Unsorted, key.0)),
    }
}

#[cfg(test)]
mod tests;
