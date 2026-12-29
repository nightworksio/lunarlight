//! A scalar set at a path, with every other byte of the text as it was.
//!
//! A file of settings that a person keeps by hand says why each setting is
//! what it is in the comments around it. A writer that reads the values
//! and writes them out again loses every comment, every blank line and the
//! order the author chose, so a program that changes one setting in a file
//! someone else owns changes the bytes of that one value and no others.
//!
//! [`set`] writes a new value over a scalar a path names. [`put`] does the
//! same and, where the path names keys a block mapping does not have yet,
//! adds them, each in a line of its own after the mapping's last member,
//! at the mapping's indentation. Either reads the text with [`read`] first,
//! so what the reader refuses is refused here, and reads the text it
//! writes again, so an edit that would pass the bounds is refused too.
//! That text is handed back only where it says what the old one did but
//! for the value set and the keys added: where it would say anything else,
//! the edit is refused as [`Kind::Layout`].
//!
//! [`push`], [`insert_at`] and [`remove_at`] add an item to a sequence and
//! take one out.
//!
//! A path is a list of steps. A step names a key of a mapping, or, where
//! the value is a sequence, the item at an index written in decimal digits,
//! from 0, without a leading zero. The empty path names the document's own
//! value.
//!
//! What is written follows the text: a new value takes the style of the
//! one it replaces where that style can hold it, a new key the indentation
//! of the keys beside it and, for a mapping made on the way, the step the
//! text indents by, and a new line the line end the text's first line
//! ends with. A value that already says what the new one says, however it
//! is written, is left as it is.
//!
//! A text written over a block, a `|` or a `>` and its lines, is a block of
//! the same mark where one can hold it there: its lines at the column the
//! old ones stood at, the comment after its mark kept, and the chomping
//! indicator the one that says how the text ends. Where none can, it is
//! written as a text over any other scalar is, in double quotes where it
//! holds a line end.
//!
//! A folded block, after `>`, joins its lines with spaces, so a line end of
//! the text is written as an empty line more, but for one beside a line
//! that starts with white space, which such a block keeps as it is. Each
//! line of the text is one line of the block, however long: where the
//! author would break it is not guessed at.
//!
//! A text is quoted where the core schema of YAML 1.2 would read it as
//! anything else, and, with [`Quoting::Yaml11`], where YAML 1.1 would. A
//! plain `no` does not say the text `no` to a reader of YAML 1.1, so with
//! that quoting it is quoted when it is set to `no`.
//!
//! Where [`Options::tags`](crate::Options::tags) takes tags, a tagged
//! scalar is read, and a value set over it takes the place of its tag too:
//! the new value is what the caller wrote, and a tag such as `!secret`
//! would make it say something else, the name of a value kept elsewhere.

use std::ops::Range;

use lunarlight_lines::{Ends, first_end};
use saphyr_parser::{Event, Parser, ScalarStyle};

use crate::document::Held;
use crate::read::{held, own};
use crate::{Document, Error, Kind, Options, Quoting, Yaml, read};

mod block;
mod events;
mod items;
mod spell;

use events::{Read, but, events, holds, keyed};

pub(crate) use items::{added as added_item, removed as removed_item};
pub use items::{insert_at, push, remove_at};

/// A value written at a path.
///
/// Text is written so that it reads back as that text: plainly where
/// nothing would read it as anything else, quoted where something would.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scalar<'v> {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// An integer, written in decimal.
    Integer(i64),
    /// Text.
    Text(&'v str),
}

impl Scalar<'_> {
    /// The kind's name: `null`, `bool`, `integer` or `string`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "bool",
            Self::Integer(_) => "integer",
            Self::Text(_) => "string",
        }
    }
}

impl std::fmt::Debug for Scalar<'_> {
    /// The kind alone, and not what the value says: it may be a credential
    /// on its way into a file.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.kind())
    }
}

/// `text` with the scalar `path` names written as `value`.
///
/// # Errors
///
/// Whatever [`read`] refuses the text for. [`Kind::NoPath`] where a key or
/// an index on the path is not there, [`Kind::Mismatch`] where the path
/// steps into a scalar, or names a sequence's item by what is no index,
/// [`Kind::NotScalar`] where the path names a sequence or a mapping, and
/// [`Kind::Shared`] where it reaches its value through an alias or an
/// anchor, which would change other values with it. The bounds of
/// `options` over the text that would be written, as [`read`] refuses it.
/// [`Kind::Layout`] where the text that would be written says anything else
/// but the new value, at the old value.
pub fn set(
    text: &str,
    path: &[&str],
    value: Scalar<'_>,
    options: &Options,
) -> Result<String, Error> {
    let mut yaml = Yaml::read(text, options)?;
    yaml.set(path, value)?;
    Ok(yaml.text().to_owned())
}

/// `text` with the scalar `path` names written as `value`, as [`set`]
/// writes it, and with the keys on the way that a block mapping does not
/// have added, each as a mapping within the one before. A text that holds
/// no document, such as one of comments alone, is an empty mapping.
///
/// # Errors
///
/// As [`set`], but for a key that is not there, which is added.
/// [`Kind::Flow`] where the key would be added to a flow mapping, such as
/// `{a: 1}`, and [`Kind::NoPath`] where an index is not there: no item is
/// added to a sequence. [`Kind::TooDeep`] where the path has more steps
/// than the depth of `options`, before anything is written, at the end of
/// the mapping the keys would be added to. [`Kind::Layout`] there where the
/// text that would be written says anything else but the keys added.
pub fn put(
    text: &str,
    path: &[&str],
    value: Scalar<'_>,
    options: &Options,
) -> Result<String, Error> {
    let mut yaml = Yaml::read(text, options)?;
    yaml.put(path, value)?;
    Ok(yaml.text().to_owned())
}

/// `text`, which holds a document where `document` says so, with the
/// scalar `path` names written as `value`, and, where it `adds`, the keys
/// on the way that a block mapping does not have added; and the document
/// the text it writes reads as. A text that holds no document is given
/// one, a mapping of the keys of `path`.
///
/// # Errors
///
/// As [`Yaml::set`] and [`Yaml::put`] say.
pub(crate) fn edited(
    text: &str,
    document: bool,
    path: &[&str],
    value: Scalar<'_>,
    options: &Options,
    adds: bool,
) -> Result<(String, Document), Error> {
    let old = events(text);
    let (written, change) = if document {
        match walk(text, &old, path).map_err(|(kind, at)| Error::new(kind, text, at))? {
            Found::Scalar(scalar) => {
                let written = replaced(text, &scalar, value, options.quoting)?;
                let change = Change::Scalar {
                    event: scalar.event,
                    at: scalar.start,
                };
                (written, change)
            }
            Found::Missing {
                depth,
                close,
                place: Some(place),
                ..
            } if adds => {
                within(text, path, &place, options)?;
                let rest = path.get(depth..).unwrap_or_default();
                let change = Change::Keys {
                    before: close,
                    depth,
                    at: place.end,
                };
                (added(text, &place, rest, value, options), change)
            }
            Found::Missing {
                place: None,
                mapping: true,
                at,
                ..
            } if adds => return Err(Error::new(Kind::Flow, text, at)),
            Found::Missing { at, .. } => return Err(Error::new(Kind::NoPath, text, at)),
        }
    } else {
        let place = Place {
            column: 0,
            step: STEP,
            end: text.len(),
        };
        within(text, path, &place, options)?;
        (added(text, &place, path, value, options), Change::Document)
    };
    let document = read(&written, options)?;
    let written = checked(text, &old, written, &change, path, value, options.quoting)?;
    Ok((written, document))
}

/// What an edit writes in place of the events of a text.
enum Change {
    /// A scalar, at the event `event`, which starts at byte `at`.
    Scalar { event: usize, at: usize },
    /// The keys of the path from step `depth` on, added before the event
    /// `before`, the end of the mapping they go in, after byte `at`.
    Keys {
        before: usize,
        depth: usize,
        at: usize,
    },
    /// The keys of the path, as the mapping of a text that holds no
    /// document.
    Document,
}

/// `written`, where its events say what `old`, the events of `text`, did
/// but for what `change` writes of `path` and `value`.
///
/// # Errors
///
/// [`Kind::Layout`] where they say anything else, at the value set, after
/// the mapping keys are added to, or at the end of a text that holds no
/// document.
fn checked(
    text: &str,
    old: &[Read<'_>],
    written: String,
    change: &Change,
    path: &[&str],
    value: Scalar<'_>,
    quoting: Quoting,
) -> Result<String, Error> {
    let (kept, at) = {
        let new = events(&written);
        match *change {
            Change::Scalar { event, at } => {
                let range = event..event.saturating_add(1);
                let kept = but(old, &new, &range, |fresh| holds(fresh, value, quoting));
                (kept, at)
            }
            Change::Keys { before, depth, at } => {
                let rest = path.get(depth..).unwrap_or_default();
                let kept = but(old, &new, &(before..before), |fresh| {
                    keyed(fresh, rest, value, quoting)
                });
                (kept, at)
            }
            Change::Document => {
                // The document goes before the end of the stream.
                let end = old.len().saturating_sub(1);
                let kept = but(old, &new, &(end..end), |fresh| {
                    matches!(
                        fresh,
                        [
                            Read { event: Event::DocumentStart(_), .. },
                            Read { event: Event::MappingStart(0, None), .. },
                            keys @ ..,
                            Read { event: Event::MappingEnd, .. },
                            Read { event: Event::DocumentEnd, .. },
                        ] if keyed(keys, path, value, quoting)
                    )
                });
                (kept, text.len())
            }
        }
    };
    if kept {
        Ok(written)
    } else {
        Err(Error::new(Kind::Layout, text, at))
    }
}

/// Refuses the keys of `path` added at `place` where the text would then
/// nest deeper than `options` allow: each step of a path is a collection
/// within the one before, the document's own value the first, so the
/// mapping the last key is added to is as deep as the path is long.
///
/// Such a text is refused once it is read back, but each key added is on
/// a line of its own, indented a step deeper than the one before, so what
/// is written grows with the square of their number: it is refused before
/// it is written, where the keys would be added.
fn within(text: &str, path: &[&str], place: &Place, options: &Options) -> Result<(), Error> {
    let limit = options.limits.most_depth();
    if path.len() > limit {
        return Err(Error::new(Kind::TooDeep { limit }, text, place.end));
    }
    Ok(())
}

/// How far a mapping made on the way is indented within the one it is in,
/// where the text has no block mapping within another to say.
const STEP: usize = 2;

/// What a path names in a text that was read.
enum Found {
    /// A scalar, which is replaced.
    Scalar(Target),
    /// A key or an index a collection on the path does not have.
    Missing {
        /// Where the collection starts.
        at: usize,
        /// The event of its end.
        close: usize,
        /// How many steps of the path name values that are there.
        depth: usize,
        /// Whether the collection is a mapping, which is missing a key.
        mapping: bool,
        /// Where a key would be added, for a block mapping. A flow mapping
        /// and a sequence have none.
        place: Option<Place>,
    },
}

/// The scalar a path names.
struct Target {
    /// Its event.
    event: usize,
    /// Where its bytes start and end. A block scalar ends with its last
    /// line that holds anything, so the blank lines after it stay.
    start: usize,
    end: usize,
    style: ScalarStyle,
    /// What it says.
    text: String,
    /// Whether it stands inside a flow collection.
    flow: bool,
    /// Whether it is a mapping's value, which a value written as nothing
    /// is written after the `:` of.
    member: bool,
    /// Whether it is written with a tag, which its bytes start with and a
    /// new value takes the place of.
    tagged: bool,
    /// The column of what holds it, which a block's indentation indicator
    /// counts from: a block mapping's keys, or the `-` of a block
    /// sequence's item where the `-` is on the scalar's line. None where
    /// neither is. A block reads it, which no flow collection holds, and
    /// so does a mapping's value written as nothing, which a flow
    /// mapping's is with none: what a flow sequence's item says is never
    /// read.
    holder: Option<usize>,
}

/// Where a block mapping is added a key: the column its keys start at,
/// the step a mapping within it is indented by, and where its last member
/// ends.
struct Place {
    column: usize,
    step: usize,
    end: usize,
}

/// A sequence or a mapping that is open while the path is looked for.
struct Frame {
    mapping: bool,
    flow: bool,
    /// Where it starts.
    at: usize,
    /// How many steps of the path name it, where it is on the path.
    depth: Option<usize>,
    /// For a mapping, the key whose value is next.
    key: Option<String>,
    /// For a sequence, the index of the next item.
    index: usize,
    /// The column its keys start at, for a block mapping.
    column: Option<usize>,
    /// Where its last value ends.
    end: usize,
}

/// What a path names in `text`, which [`read`] reads and whose events are
/// `events`. An error is its kind and the byte it is at.
fn walk(text: &str, events: &[Read<'_>], path: &[&str]) -> Result<Found, (Kind, usize)> {
    let mut walker = Walker {
        text,
        path,
        open: Vec::new(),
        step: None,
    };
    // The document's own value is on the path, so the walk ends at the
    // value the path names, or at a collection on the path that closes
    // without the next step: a text that reads has one or the other.
    events
        .iter()
        .enumerate()
        .find_map(|(number, read)| walker.take(&read.event, number, read.start, read.end))
        .unwrap_or(Err((Kind::NoPath, 0)))
}

/// The walk of a text's events, looking for what a path names.
struct Walker<'t, 'p> {
    text: &'t str,
    path: &'p [&'p str],
    open: Vec<Frame>,
    /// How far the text indents a block mapping within another, once a
    /// mapping has shown it.
    step: Option<usize>,
}

impl Walker<'_, '_> {
    /// Takes in one event, the `number`th, from `start` to `end`: what the
    /// path names, once it is found.
    fn take(
        &mut self,
        event: &Event<'_>,
        number: usize,
        start: usize,
        end: usize,
    ) -> Option<Result<Found, (Kind, usize)>> {
        match event {
            Event::Scalar(name, ..) if awaits_key(&self.open) => {
                self.key(name.to_string());
                None
            }
            &Event::Scalar(ref said, style, anchor, ref tag) => {
                let (depth, flow) = slot(&mut self.open, self.path);
                let Some(depth) = depth else {
                    let last = self.last(start, end);
                    ended(&mut self.open, last);
                    return None;
                };
                if depth < self.path.len() {
                    return Some(Err((Kind::Mismatch, start)));
                }
                if anchor != 0 {
                    return Some(Err((Kind::Shared, start)));
                }
                let end = scalar_end(self.text, start, end, style);
                let member = self.open.last().is_some_and(|frame| frame.mapping);
                let holder = match self.open.last() {
                    Some(frame) if frame.mapping => frame.column,
                    Some(_) => dash(self.text, start),
                    None => None,
                };
                let text = said.to_string();
                let target = Target {
                    event: number,
                    start,
                    end,
                    style,
                    text,
                    flow,
                    member,
                    tagged: tag.is_some(),
                    holder,
                };
                Some(Ok(Found::Scalar(target)))
            }
            Event::Alias(_) => {
                if slot(&mut self.open, self.path).0.is_some() {
                    return Some(Err((Kind::Shared, start)));
                }
                ended(&mut self.open, end);
                None
            }
            &(Event::SequenceStart(anchor, _) | Event::MappingStart(anchor, _)) => {
                let mapping = matches!(event, Event::MappingStart(..));
                self.opened(mapping, anchor, start, end).err().map(Err)
            }
            Event::SequenceEnd | Event::MappingEnd => self.closed(number, end).map(Ok),
            Event::StreamStart
            | Event::StreamEnd
            | Event::DocumentStart(_)
            | Event::DocumentEnd
            | Event::Nothing => None,
        }
    }

    /// Where a value off the path, from `start` to `end`, ends in the
    /// collection that holds it.
    ///
    /// A block scalar ends past the blank lines after it, which stay with
    /// it where a key is added after it: a block that keeps its last line
    /// breaks reads them as its own. The parser's goes on over the
    /// indentation of the line after them too, which is that line's.
    ///
    /// A value written as nothing has no bytes, and the parser places it
    /// at what is written next: its key's `:`, or, for a key without one,
    /// whatever follows the key. What stands at the column of the mapping's
    /// keys or deeper is the mapping's own, so the value ends there, on a
    /// line of the mapping: the `:` of an empty key, and that of a key
    /// after `?` on a line before it, has indentation alone before it.
    /// What stands less deep is the line after the mapping.
    fn last(&self, start: usize, end: usize) -> usize {
        let keys = self.open.last().and_then(|frame| frame.column);
        let own = start == end && keys.is_some_and(|keys| column(self.text, end) >= keys);
        if own { end } else { unindented(self.text, end) }
    }

    /// The innermost mapping has the key `name`, which starts at `start`.
    fn key(&mut self, name: String) {
        if let Some(frame) = self.open.last_mut() {
            frame.key = Some(name);
        }
    }

    /// A sequence or a mapping opens, from `start` to `end`.
    fn opened(
        &mut self,
        mapping: bool,
        anchor: usize,
        start: usize,
        end: usize,
    ) -> Result<(), (Kind, usize)> {
        let (depth, _) = slot(&mut self.open, self.path);
        if let Some(depth) = depth {
            if depth == self.path.len() {
                return Err((Kind::NotScalar, start));
            }
            if anchor != 0 {
                return Err((Kind::Shared, start));
            }
            let step = self.path.get(depth).copied().unwrap_or_default();
            if !mapping && index(step).is_none() {
                return Err((Kind::Mismatch, start));
            }
        }
        // A mapping of one pair inside a flow sequence, `[a: 1]`, has no
        // bracket of its own, and is flow as all it stands in is.
        let inside = self.open.last().is_some_and(|frame| frame.flow);
        let flow = inside || opens_flow(self.text, start, end);
        // A block mapping's event ends where its first entry starts, at its
        // key or at the `?` before it, past any anchor: the column its keys
        // are written at.
        let column = (mapping && !flow).then(|| column(self.text, end));
        let parent = self.open.last().and_then(|frame| frame.column);
        // A block mapping within another stands deeper than it.
        if let (None, Some(parent), Some(column)) = (self.step, parent, column) {
            self.step = column.checked_sub(parent);
        }
        self.open.push(Frame {
            mapping,
            flow,
            at: start,
            depth,
            key: None,
            index: 0,
            column,
            end,
        });
        Ok(())
    }

    /// The innermost collection closes, its event the `number`th and ending
    /// at `end`: what the path names, where it is a collection on the path
    /// that does not have the next step.
    fn closed(&mut self, number: usize, end: usize) -> Option<Found> {
        let closed = self.open.pop()?;
        let last = if closed.flow { end } else { closed.end };
        // A collection on the path that has the next step never closes:
        // the walk ends at the value that step names, or deeper. One that
        // closes does not have it.
        if let Some(depth) = closed.depth {
            let place = (closed.mapping && !closed.flow).then(|| Place {
                column: closed.column.unwrap_or_default(),
                step: self.step.unwrap_or(STEP),
                end: last,
            });
            return Some(Found::Missing {
                at: closed.at,
                close: number,
                depth,
                mapping: closed.mapping,
                place,
            });
        }
        ended(&mut self.open, last);
        None
    }
}

/// Whether the next scalar is a key of the innermost mapping.
fn awaits_key(open: &[Frame]) -> bool {
    open.last()
        .is_some_and(|frame| frame.mapping && frame.key.is_none())
}

/// Where the value the text stands at is on the path: how many steps of it
/// name the value, where they all do, and whether it stands in a flow
/// collection. The innermost collection moves on to its next key or item.
fn slot(open: &mut [Frame], path: &[&str]) -> (Option<usize>, bool) {
    let Some(frame) = open.last_mut() else {
        return (Some(0), false);
    };
    let key = frame.key.take();
    let next = frame.index;
    frame.index = frame.index.saturating_add(1);
    // A collection off the path names nothing, and so would one past its
    // end, which `opened` never lets open.
    let Some((depth, &step)) = frame
        .depth
        .and_then(|depth| Some((depth, path.get(depth)?)))
    else {
        return (None, frame.flow);
    };
    let names = if frame.mapping {
        key.as_deref() == Some(step)
    } else {
        index(step) == Some(next)
    };
    (names.then(|| depth.saturating_add(1)), frame.flow)
}

/// The innermost collection's last value ends at `end`.
fn ended(open: &mut [Frame], end: usize) {
    if let Some(frame) = open.last_mut() {
        frame.end = frame.end.max(end);
    }
}

/// The index `step` names: decimal digits without a leading zero. A number too
/// large to be held is the largest there is, as no sequence has an item at
/// either.
pub(crate) fn index(step: &str) -> Option<usize> {
    let first = step.bytes().next()?;
    let digits = step.bytes().all(|byte| byte.is_ascii_digit());
    let leading = first == b'0' && step.len() > 1;
    (digits && !leading).then(|| step.parse().unwrap_or(usize::MAX))
}

/// Whether the event of a collection from `start` to `end` opens one in
/// brackets. Such an event goes on past its bracket, and past the white
/// space and the comment after it. A block collection's is empty, or ends
/// at its first entry after an anchor, which may start with a bracket of
/// its own, as the item of `- [a]` does.
fn opens_flow(text: &str, start: usize, end: usize) -> bool {
    let at = own(text, start);
    end > at
        && text
            .get(at..)
            .is_some_and(|rest| rest.starts_with(['[', '{']))
}

/// Where the scalar of `style` whose event is from `start` to `end` ends
/// itself: a block with its last line that holds anything, and a quoted one
/// past its closing quote, where the parser's goes on over the comment after
/// it.
fn scalar_end(text: &str, start: usize, end: usize, style: ScalarStyle) -> usize {
    match style {
        ScalarStyle::Literal | ScalarStyle::Folded => trimmed(text, end),
        ScalarStyle::SingleQuoted | ScalarStyle::DoubleQuoted => {
            closing(text, start).unwrap_or(end)
        }
        ScalarStyle::Plain => end,
    }
}

/// Where the quoted scalar whose properties start at byte `start` ends:
/// past its closing quote. A `'` is written twice inside single quotes, and
/// `\` escapes the character after it inside double quotes.
fn closing(text: &str, start: usize) -> Option<usize> {
    let at = own(text, start);
    let own = text.get(at..)?;
    let quote = own.chars().next()?;
    let mut characters = own.char_indices().skip(1);
    while let Some((offset, character)) = characters.next() {
        match (quote, character) {
            ('\'', '\'') if own.get(offset.saturating_add(1)..)?.starts_with('\'') => {
                characters.next();
            }
            ('"', '\\') => {
                characters.next();
            }
            (_, closing) if closing == quote => {
                return Some(at.saturating_add(offset).saturating_add(1));
            }
            _ => {}
        }
    }
    None
}

/// The column of byte `at`: how many bytes stand before it on its line,
/// past a byte order mark that starts the line, which is no part of it to
/// the parser.
fn column(text: &str, at: usize) -> usize {
    let before = text.get(..at).unwrap_or_default();
    let line = before
        .rfind(['\n', '\r'])
        .map_or(0, |at| at.saturating_add(1));
    let own = before.get(line..).unwrap_or_default();
    own.trim_start_matches('\u{feff}').len()
}

/// The column of the `-` that the line of byte `start` holds just before
/// it, past white space alone: that of the item a scalar at `start` is.
fn dash(text: &str, start: usize) -> Option<usize> {
    let before = text.get(..start)?.trim_end_matches([' ', '\t']);
    before
        .ends_with('-')
        .then(|| column(text, before.len().saturating_sub(1)))
}

/// `end` moved back over the white space and the line breaks before it.
fn trimmed(text: &str, end: usize) -> usize {
    let before = text.get(..end).unwrap_or_default();
    before.trim_end_matches([' ', '\t', '\n', '\r']).len()
}

/// A scalar's `end` moved back over the indentation of its line, where
/// something is written after it on that line: to the start of the line.
///
/// Spaces before a scalar's end are always the indentation of a line: a
/// block scalar's span runs on past its last character, over line breaks and
/// onto the next line's indentation, which is spaces alone, and a value
/// written as nothing stands where the next thing is written, which the
/// walker tells from a line of the value's own mapping before it asks.
/// Every other scalar ends on a character of its own, and stays where it is.
fn unindented(text: &str, end: usize) -> usize {
    let written = text
        .get(end..)
        .and_then(|rest| rest.chars().next())
        .is_some_and(|next| !matches!(next, ' ' | '\t' | '\n' | '\r'));
    if written {
        text.get(..end)
            .unwrap_or_default()
            .trim_end_matches(' ')
            .len()
    } else {
        end
    }
}

/// The line end of the text's first line, or `\n` for a text of one line.
fn line_end(text: &str) -> &'static str {
    // YAML reads a lone `\r` as a line break, so it is one a text may be
    // written with.
    first_end(text, Ends::All).unwrap_or_default().text()
}

/// Where the line `end` is on ends, past its line end, or `end` itself
/// where a line starts there.
fn after_line(text: &str, end: usize) -> usize {
    let before = text.get(..end).unwrap_or_default();
    if end == 0 || before.ends_with(['\n', '\r']) {
        return end;
    }
    let rest = text.get(end..).unwrap_or_default();
    match rest.find(['\n', '\r']) {
        Some(at) if rest.get(at..).is_some_and(|rest| rest.starts_with("\r\n")) => {
            end.saturating_add(at).saturating_add(2)
        }
        Some(at) => end.saturating_add(at).saturating_add(1),
        None => text.len(),
    }
}

/// `text` with the target written as `value`, or as it is where the
/// target already says what `value` does.
///
/// # Errors
///
/// [`Kind::NoPath`] for a value written as nothing that no new value has a
/// place after: one whose key has no `:` after it, as `? a` and `{a}` are
/// written, whatever `:` of another mapping follows it, or one that stands
/// at the start of a line, as the value of a document that says nothing
/// does.
fn replaced(
    text: &str,
    target: &Target,
    value: Scalar<'_>,
    quoting: Quoting,
) -> Result<String, Error> {
    if says(target, value, quoting) {
        return Ok(text.to_owned());
    }
    // A block takes a text as a block where one can hold it.
    if let Scalar::Text(new) = value
        && let Some(mark) = block::Mark::of(target.style)
        && let Some((end, block)) = block::written(text, target, mark, new)
    {
        let before = text.get(..target.start).unwrap_or_default();
        let after = text.get(end..).unwrap_or_default();
        return Ok(format!("{before}{block}{after}"));
    }
    let spelled = spell::scalar(value, Some(target.style), target.flow, quoting);
    let nothing = target.text.is_empty() && target.style == ScalarStyle::Plain && !target.tagged;
    let (start, end, spelled) = if nothing {
        // The parser places a value of a mapping written as nothing at its
        // key's `:`, white space before the `:` or not, so it is written
        // after the `:`, a space before it. A value whose key has no `:`
        // is placed at whatever comes next, which can be a `:` that begins
        // a plain scalar, as `:a` does after `?` alone on its line: that
        // `:` is no key's, and writing after it would change the scalar.
        // So can a `:` less deep than the keys of the value's block
        // mapping, as the one after `a:`, `  ? k` is at the start of its
        // line: it is the `:` of a key written as nothing in the mapping
        // around, and what is written after it is that key's value.
        let rest = text.get(target.start..).unwrap_or_default();
        let colon = rest
            .strip_prefix(':')
            .is_some_and(|after| ends_nothing(after, target.flow));
        let own = target
            .holder
            .is_none_or(|keys| column(text, target.start) >= keys);
        let start = match (target.member, colon && own) {
            (true, true) => target.start.saturating_add(1),
            (false, _) => after_dash(text, target.start)
                .ok_or_else(|| Error::new(Kind::NoPath, text, target.start))?,
            (true, false) => return Err(Error::new(Kind::NoPath, text, target.start)),
        };
        let before = text.get(..start).unwrap_or_default();
        if before.ends_with(['\n', '\r']) {
            return Err(Error::new(Kind::NoPath, text, target.start));
        }
        let spaced = before.ends_with([' ', '\t']);
        let spelled = if spaced {
            spelled
        } else {
            format!(" {spelled}")
        };
        (start, start, spelled)
    } else {
        (target.start, target.end, spelled)
    };
    let before = text.get(..start).unwrap_or_default();
    let after = text.get(end..).unwrap_or_default();
    Ok(format!("{before}{spelled}{after}"))
}

/// Whether a value written as nothing ends where `after` begins: at white
/// space, a line end or the end of the text, or, in a flow collection, at
/// `,`, `]` or `}`. A `:` before anything else begins a plain scalar.
fn ends_nothing(after: &str, flow: bool) -> bool {
    match after.chars().next() {
        None | Some(' ' | '\t' | '\r' | '\n') => true,
        Some(',' | ']' | '}') => flow,
        Some(_) => false,
    }
}

/// Where an item written as nothing at `start` is written: there, or, where
/// a comment stands before `start` on its line, as the parser puts a value
/// written as nothing past its comment, straight after the item's `-`. A
/// value with a comment before it and no `-`, such as that of a document of
/// a comment alone, has no place.
fn after_dash(text: &str, start: usize) -> Option<usize> {
    let before = text.get(..start).unwrap_or_default();
    let line = before
        .rfind(['\n', '\r'])
        .map_or(0, |at| at.saturating_add(1));
    let on_line = before.get(line..).unwrap_or_default();
    let Some(hash) = on_line.find('#') else {
        return Some(start);
    };
    let dash = on_line.get(..hash).unwrap_or_default().rfind('-')?;
    Some(line.saturating_add(dash).saturating_add(1))
}

/// Whether the target already says what `value` says, a text to the readers
/// `quoting` names.
fn says(target: &Target, value: Scalar<'_>, quoting: Quoting) -> bool {
    // A tag says something of the value the new one does not.
    !target.tagged && same(&target.text, target.style, value, quoting)
}

/// Whether the scalar `text` of `style` says what `value` does, a text to
/// the readers `quoting` names.
fn same(text: &str, style: ScalarStyle, value: Scalar<'_>, quoting: Quoting) -> bool {
    // Whether it has an anchor says nothing of what it says.
    match (held(text, style, false), value) {
        (Ok(Held::Null), Scalar::Null) => true,
        (Ok(Held::Bool(old)), Scalar::Bool(new)) => old == new,
        (Ok(Held::Integer(old)), Scalar::Integer(new)) => old == new,
        (Ok(Held::String(old, ..)), Scalar::Text(new)) => {
            &*old == new && (style != ScalarStyle::Plain || spell::is_text(new, quoting))
        }
        _ => false,
    }
}

/// `text` with the keys of `path` added after the last member of the block
/// mapping at `place`, each a mapping within the one before but the last,
/// which holds `value`.
fn added(text: &str, place: &Place, path: &[&str], value: Scalar<'_>, options: &Options) -> String {
    let quoting = options.quoting;
    let end = line_end(text);
    let (range, lead) = opening(text, place.end);
    let before = text.get(..range.start).unwrap_or_default();
    let after = text.get(range.end..).unwrap_or_default();
    // Each line is indented a step deeper than the one before, by as much
    // as the text indents, so the lines stop once the text passes its
    // bytes: it is refused for them once it is read back, at the same
    // byte, as what comes before that byte is written all the same.
    let room = options.limits.most_bytes().saturating_sub(before.len());
    let mut lines = String::from(lead);
    let mut indent = place.column;
    for (number, name) in path.iter().enumerate() {
        if lines.len() > room {
            break;
        }
        lines.push_str(&" ".repeat(indent));
        lines.push_str(&spell::key(name, quoting));
        lines.push(':');
        if number.saturating_add(1) == path.len() {
            lines.push(' ');
            lines.push_str(&spell::scalar(value, None, false, quoting));
        }
        lines.push_str(end);
        indent = indent.saturating_add(place.step);
    }
    format!("{before}{lines}{after}")
}

/// Where a line is added after the one that byte `end` of `text` is on: the
/// bytes it takes the place of, and the line end it is given before it.
///
/// A text that does not end in a line end is given one before the line,
/// but for one whose last line is spaces alone: a block that keeps its
/// line ends reads such a line as one of them where a line end follows it,
/// and at the end of the text only where it is as deep as the block's
/// lines, or where the block has no other line. Where ending the line would
/// make it one more, it holds nothing the text says, and what is added
/// takes its place. A tab may be a block's text, and is never taken away.
fn opening(text: &str, end: usize) -> (Range<usize>, &'static str) {
    let at = after_line(text, end);
    if at < text.len() || text.is_empty() || text.ends_with(['\n', '\r']) {
        return (at..at, "");
    }
    let last = text
        .rfind(['\n', '\r'])
        .map_or(0, |at| at.saturating_add(1));
    let blank = text
        .get(last..)
        .is_some_and(|line| line.trim_start_matches(' ').is_empty());
    let end = line_end(text);
    if blank && !alike(text, &format!("{text}{end}")) {
        (last..at, "")
    } else {
        (at..at, end)
    }
}

/// Whether `one` and `other` read as the same events, wherever each is.
fn alike(one: &str, other: &str) -> bool {
    let events = |text| {
        Parser::new_from_str(text)
            .map_while(Result::ok)
            .map(|(event, _)| event)
    };
    events(one).eq(events(other))
}

#[cfg(test)]
mod tests;
