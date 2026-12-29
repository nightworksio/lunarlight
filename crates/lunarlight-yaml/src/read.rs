//! A text read as YAML, within the caller's bounds.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::ops::Range;

use saphyr_parser::{Event, Parser, ScalarStyle};

use crate::document::{Document, Held, Member, Stored, Style};
use crate::offsets::Offsets;
use crate::scalar::{Plain, plain};
use crate::{Error, Kind, MergeKeys, Options};

/// The one document `text` holds.
///
/// # Errors
///
/// [`Kind::TooLarge`] for a text longer than the limits allow, before anything
/// is read. [`Kind::Syntax`] for a text that is not YAML, [`Kind::Empty`] for
/// one that holds no document and [`Kind::Documents`] at the second document of
/// one that holds more. [`Kind::Tag`], [`Kind::MergeKey`] where
/// [`Options::merge_keys`] refuses one, [`Kind::Key`], [`Kind::DuplicateKey`],
/// [`Kind::Alias`] and [`Kind::Overflow`] at the first value or key the reader
/// does not take. [`Kind::TooMany`], [`Kind::TooLong`] and [`Kind::TooDeep`] at
/// the first value that passes a bound, each alias counted as the value it
/// names.
pub fn read(text: &str, options: &Options) -> Result<Document, Error> {
    let mut documents = documents(text, options, Stream::One)?;
    match documents.pop() {
        Some(document) => Ok(document),
        None => Err(Error::new(Kind::Empty, text, text.len())),
    }
}

/// Every document `text` holds, in order: none for a text that is empty,
/// or comments alone.
///
/// The bounds are those of the text, not of each document: the values of
/// all of them together are counted against the options.
///
/// # Errors
///
/// As [`read`], but for [`Kind::Empty`] and [`Kind::Documents`], which a
/// stream is never refused with.
pub fn read_all(text: &str, options: &Options) -> Result<Vec<Document>, Error> {
    documents(text, options, Stream::All)
}

/// How many documents the caller takes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stream {
    /// One, and a second is refused where it starts.
    One,
    /// Every one.
    All,
}

fn documents(text: &str, options: &Options, stream: Stream) -> Result<Vec<Document>, Error> {
    let limits = options.limits;
    if text.len() > limits.most_bytes() {
        let kind = Kind::TooLarge {
            limit: limits.most_bytes(),
        };
        return Err(Error::new(kind, text, limits.most_bytes()));
    }
    let offsets = Offsets::new(text);
    let mut reader = Reader {
        text,
        options: *options,
        spent: Spread::default(),
        document: Building::default(),
    };
    let mut documents = Vec::new();
    for event in Parser::new_from_str(text) {
        let (event, span) = event.map_err(|error| {
            let at = offsets.byte(error.marker().index());
            Error::new(Kind::Syntax, text, at)
        })?;
        let at = offsets.byte(span.start.index());
        if matches!(event, Event::DocumentStart(_))
            && stream == Stream::One
            && !documents.is_empty()
        {
            return Err(Error::new(Kind::Documents, text, at));
        }
        if matches!(event, Event::DocumentEnd) {
            documents.push(std::mem::take(&mut reader.document).finish());
        }
        reader
            .take(event, at)
            .map_err(|kind| Error::new(kind, text, at))?;
    }
    Ok(documents)
}

/// How much a value holds once its aliases are expanded: how many values,
/// how many bytes of text they say, and how many levels of sequences and
/// mappings it spans.
#[derive(Clone, Copy, Default)]
struct Spread {
    values: usize,
    bytes: usize,
    levels: usize,
}

/// A value an anchor is on: which one, and how much it holds.
#[derive(Clone, Copy)]
struct Anchored {
    node: usize,
    spread: Spread,
}

/// A sequence or a mapping that is open while the text is read.
struct Open {
    /// The value it is, whose items or members are filled in when it
    /// closes.
    node: usize,
    /// Its anchor, or 0 where it has none.
    anchor: usize,
    /// What was held before it, so that what it holds is the difference
    /// when it closes.
    before: Spread,
    /// The deepest level reached inside it, counted from the document.
    deepest: usize,
    /// What it has so far.
    holds: Holds,
}

/// What an open collection has so far.
enum Holds {
    Sequence(Vec<usize>),
    Mapping {
        members: Vec<Member>,
        /// Every key so far, with the place of its member, to find one
        /// written twice. A sorted map, so that keys chosen to collide cost
        /// no more than any others, and whose places, in its order, are the
        /// mapping's members in the order of their keys.
        names: BTreeMap<Box<str>, usize>,
        /// The key whose value is next, with where it starts. Without one,
        /// a key is next.
        key: Option<(Box<str>, usize)>,
    },
}

/// One document while it is read.
#[derive(Default)]
struct Building {
    nodes: Vec<Stored>,
    items: Vec<usize>,
    members: Vec<Member>,
    sorted: Vec<usize>,
    open: Vec<Open>,
    /// Each anchor whose value is complete, by the parser's number for it.
    /// An anchor set again has a new number, so an alias names the value
    /// its name was last on.
    anchors: BTreeMap<usize, Anchored>,
    root: usize,
}

impl Building {
    /// The document, with every value in place.
    fn finish(self) -> Document {
        Document {
            nodes: self.nodes,
            items: self.items,
            members: self.members,
            sorted: self.sorted,
            root: self.root,
        }
    }

    /// The value the anchor of number `anchor` is on.
    ///
    /// An anchor is known once its value is complete. One that is on a
    /// sequence or a mapping still open names a value the alias is inside.
    /// Any other is an anchor of an earlier document, which the parser
    /// numbers on and YAML ends with its document.
    fn anchored(&self, anchor: usize) -> Result<Anchored, Kind> {
        if let Some(anchored) = self.anchors.get(&anchor) {
            return Ok(*anchored);
        }
        if self.open.iter().any(|open| open.anchor == anchor) {
            return Err(Kind::Alias);
        }
        Err(Kind::Syntax)
    }

    /// Whether the next node is a key of the innermost mapping.
    fn awaits_key(&self) -> bool {
        matches!(
            self.open.last(),
            Some(Open {
                holds: Holds::Mapping { key: None, .. },
                ..
            })
        )
    }

    /// Whether the innermost mapping has no key `text` yet, which it has
    /// from here on.
    fn fresh(&mut self, text: &str) -> bool {
        match self.open.last_mut().map(|open| &mut open.holds) {
            // The key's member is the next one the mapping has.
            Some(Holds::Mapping { names, members, .. }) => match names.entry(text.into()) {
                Entry::Vacant(entry) => {
                    entry.insert(members.len());
                    true
                }
                Entry::Occupied(_) => false,
            },
            _ => true,
        }
    }

    /// The innermost mapping has the key `text` at `at`, and its value is
    /// next.
    fn key(&mut self, text: &str, at: usize) {
        if let Some(Holds::Mapping { key, .. }) = self.open.last_mut().map(|open| &mut open.holds) {
            *key = Some((text.into(), at));
        }
    }

    /// A new value at `at`, and its number.
    fn node(&mut self, at: usize, held: Held) -> usize {
        self.nodes.push(Stored {
            at,
            held,
            tag: None,
        });
        self.nodes.len().saturating_sub(1)
    }

    /// Puts the value `node` where the text stands: as the next item of
    /// the innermost sequence, as the value of the innermost mapping's
    /// key, or as the document's own.
    fn put(&mut self, node: usize) {
        match self.open.last_mut().map(|open| &mut open.holds) {
            Some(Holds::Sequence(items)) => items.push(node),
            Some(Holds::Mapping { members, key, .. }) => {
                if let Some((name, at)) = key.take() {
                    members.push(Member {
                        name,
                        at,
                        value: node,
                    });
                }
            }
            None => self.root = node,
        }
    }
}

/// The reader of a text: the bounds, what is spent of them over every
/// document so far, and the document being read.
struct Reader<'t> {
    /// The text, which a tag is taken from as it is written.
    text: &'t str,
    options: Options,
    spent: Spread,
    document: Building,
}

impl Reader<'_> {
    /// Takes in one event of the parser, which is written at `at`.
    fn take(&mut self, event: Event<'_>, at: usize) -> Result<(), Kind> {
        match event {
            Event::SequenceStart(_, Some(_)) | Event::MappingStart(_, Some(_)) => Err(Kind::Tag),
            Event::Scalar(_, _, _, Some(_)) if !self.options.tags => Err(Kind::Tag),
            Event::Scalar(text, style, anchor, tag) => {
                if self.document.awaits_key() {
                    self.key(&text, style, anchor, at)
                } else {
                    self.scalar(&text, style, anchor, at, tag.is_some())
                }
            }
            Event::Alias(_) | Event::SequenceStart(..) | Event::MappingStart(..)
                if self.document.awaits_key() =>
            {
                Err(Kind::Key)
            }
            Event::Alias(anchor) => {
                let anchored = self.document.anchored(anchor)?;
                self.reach(anchored.spread)?;
                self.document.put(anchored.node);
                Ok(())
            }
            Event::SequenceStart(anchor, None) => {
                self.open(anchor, at, Holds::Sequence(Vec::new()))
            }
            Event::MappingStart(anchor, None) => {
                let holds = Holds::Mapping {
                    members: Vec::new(),
                    names: BTreeMap::new(),
                    key: None,
                };
                self.open(anchor, at, holds)
            }
            Event::SequenceEnd | Event::MappingEnd => {
                self.close();
                Ok(())
            }
            Event::StreamStart
            | Event::StreamEnd
            | Event::DocumentStart(_)
            | Event::DocumentEnd
            | Event::Nothing => Ok(()),
        }
    }

    /// Counts a value of `spread` where the text stands, and refuses the
    /// first that passes a bound.
    fn reach(&mut self, spread: Spread) -> Result<(), Kind> {
        let limits = self.options.limits;
        self.spent.values = self.spent.values.saturating_add(spread.values);
        self.spent.bytes = self.spent.bytes.saturating_add(spread.bytes);
        let deepest = self.document.open.len().saturating_add(spread.levels);
        if let Some(open) = self.document.open.last_mut() {
            open.deepest = open.deepest.max(deepest);
        }
        if self.spent.values > self.options.values {
            return Err(Kind::TooMany {
                limit: self.options.values,
            });
        }
        if self.spent.bytes > limits.most_bytes() {
            return Err(Kind::TooLong {
                limit: limits.most_bytes(),
            });
        }
        if deepest > limits.most_depth() {
            return Err(Kind::TooDeep {
                limit: limits.most_depth(),
            });
        }
        Ok(())
    }

    /// A scalar that is a mapping's key: the text it says, however it is
    /// written, but for a plain `<<` that the options refuse.
    fn key(
        &mut self,
        text: &str,
        style: ScalarStyle,
        anchor: usize,
        at: usize,
    ) -> Result<(), Kind> {
        if style == ScalarStyle::Plain
            && text == "<<"
            && self.options.merge_keys == MergeKeys::Refused
        {
            return Err(Kind::MergeKey);
        }
        if !self.document.fresh(text) {
            return Err(Kind::DuplicateKey);
        }
        let spread = Spread {
            values: 1,
            bytes: text.len(),
            levels: 0,
        };
        self.reach(spread)?;
        if anchor != 0 {
            // An alias to a key names the value the key's scalar is.
            let node = self.document.node(at, held(text, style, true)?);
            let anchored = Anchored { node, spread };
            self.document.anchors.insert(anchor, anchored);
        }
        self.document.key(text, at);
        Ok(())
    }

    /// A scalar that is a value.
    fn scalar(
        &mut self,
        text: &str,
        style: ScalarStyle,
        anchor: usize,
        at: usize,
        tagged: bool,
    ) -> Result<(), Kind> {
        let spread = Spread {
            values: 1,
            bytes: text.len(),
            levels: 0,
        };
        self.reach(spread)?;
        let node = if tagged {
            // A tagged scalar is text, whatever its tag says, and its tag
            // is as it is written, which white space and comments alone
            // stand between and the other properties.
            let held = Held::String(text.into(), Style::of(style), anchor != 0);
            let node = self.document.node(at, held);
            if let Some(stored) = self.document.nodes.get_mut(node) {
                stored.tag = written_tag(self.text, at).map(Into::into);
            }
            node
        } else {
            self.document.node(at, held(text, style, anchor != 0)?)
        };
        if anchor != 0 {
            self.document
                .anchors
                .insert(anchor, Anchored { node, spread });
        }
        self.document.put(node);
        Ok(())
    }

    /// A sequence or a mapping starts.
    fn open(&mut self, anchor: usize, at: usize, holds: Holds) -> Result<(), Kind> {
        let before = self.spent;
        self.reach(Spread {
            values: 1,
            bytes: 0,
            levels: 1,
        })?;
        // Its items and members are known when it closes.
        let node = self.document.node(at, Held::Null);
        let deepest = self.document.open.len().saturating_add(1);
        self.document.open.push(Open {
            node,
            anchor,
            before,
            deepest,
            holds,
        });
        Ok(())
    }

    /// The innermost sequence or mapping ends.
    fn close(&mut self) {
        let document = &mut self.document;
        let Some(closed) = document.open.pop() else {
            return;
        };
        let held = match closed.holds {
            Holds::Sequence(items) => {
                let start = document.items.len();
                document.items.extend(items);
                Held::Sequence(start..document.items.len())
            }
            Holds::Mapping { members, names, .. } => {
                let start = document.members.len();
                document.members.extend(members);
                document.sorted.extend(names.into_values());
                Held::Mapping(start..document.members.len())
            }
        };
        if let Some(stored) = document.nodes.get_mut(closed.node) {
            stored.held = held;
        }
        if let Some(parent) = document.open.last_mut() {
            parent.deepest = parent.deepest.max(closed.deepest);
        }
        if closed.anchor != 0 {
            let spread = Spread {
                values: self.spent.values.saturating_sub(closed.before.values),
                bytes: self.spent.bytes.saturating_sub(closed.before.bytes),
                levels: closed.deepest.saturating_sub(document.open.len()),
            };
            let node = closed.node;
            document
                .anchors
                .insert(closed.anchor, Anchored { node, spread });
        }
        document.put(closed.node);
    }
}

/// The tag written among the properties that start at byte `at` of `text`:
/// an anchor and a tag, in either order, before the scalar, white space
/// and comments between them. A tag is `!` and what follows up to a space,
/// a line end or a flow indicator, or a verbatim tag, `!<` up to its `>`.
pub(crate) fn written_tag(text: &str, at: usize) -> Option<&str> {
    properties(text, at, usize::MAX)
        .0
        .and_then(|tag| text.get(tag))
}

/// The properties that start at byte `at` of `text`, an anchor and a tag in
/// either order, white space and comments between them, up to `most` of
/// them: where the tag among them is written, and where the last of them
/// ends, which is `at` where there are none.
pub(crate) fn properties(text: &str, at: usize, most: usize) -> (Option<Range<usize>>, usize) {
    let mut tag = None;
    let mut end = at;
    let mut start = at;
    for _ in 0..most {
        let rest = text.get(start..).unwrap_or_default();
        let length = if rest.starts_with("!<") {
            rest.find('>')
                .map_or(rest.len(), |close| close.saturating_add(1))
        } else {
            rest.find([' ', '\t', '\n', '\r', ',', '[', ']', '{', '}'])
                .unwrap_or(rest.len())
        };
        let past = start.saturating_add(length);
        if rest.starts_with('!') {
            tag = Some(start..past);
        } else if !rest.starts_with('&') {
            return (tag, end);
        }
        end = past;
        start = blanks(text, past);
    }
    (tag, end)
}

/// Where the scalar whose properties start at byte `at` starts itself: past
/// them, and the white space and the comments that may stand between them
/// and it. A scalar with no properties starts at `at`.
pub(crate) fn own(text: &str, at: usize) -> usize {
    let (_, end) = properties(text, at, usize::MAX);
    if end == at { at } else { blanks(text, end) }
}

/// Byte `at` of `text` moved past white space, line ends and comments.
pub(crate) fn blanks(text: &str, at: usize) -> usize {
    let mut at = at;
    loop {
        let rest = text.get(at..).unwrap_or_default();
        let past = rest.trim_start_matches([' ', '\t', '\n', '\r']);
        at = at.saturating_add(rest.len().saturating_sub(past.len()));
        let Some(comment) = past.strip_prefix('#') else {
            return at;
        };
        // Past the `#` and the comment, to the line end that closes it.
        let length = comment.find(['\n', '\r']).unwrap_or(comment.len());
        at = at.saturating_add(1).saturating_add(length);
    }
}

/// What the scalar `text` is: by the core schema where it is written
/// plainly, and text otherwise, which says whether it is `anchored`.
pub(crate) fn held(text: &str, style: ScalarStyle, anchored: bool) -> Result<Held, Kind> {
    if style != ScalarStyle::Plain {
        return Ok(Held::String(text.into(), Style::of(style), anchored));
    }
    Ok(match plain(text).map_err(|_| Kind::Overflow)? {
        Plain::Null => Held::Null,
        Plain::Bool(value) => Held::Bool(value),
        Plain::Integer(value) => Held::Integer(value),
        Plain::Float(value) => Held::Float(value),
        Plain::Text => Held::String(text.into(), Style::Plain, anchored),
    })
}

#[cfg(test)]
mod tests;
