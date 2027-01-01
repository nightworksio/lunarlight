//! A scalar set at a path, with every other byte of the text as it was.
//!
//! A file of settings that a person keeps by hand says why each setting is
//! what it is in the comments around it. A writer that reads the values
//! and writes them out again loses every comment, every blank line and the
//! order the author chose, so a program that changes one setting in a file
//! someone else owns changes the bytes of that one value and no others.
//!
//! [`Yaml::set`](crate::Yaml::set) writes a new value over a scalar a
//! path names. [`Yaml::put`](crate::Yaml::put) does the same and, where
//! the path names keys a block mapping does not have yet, adds them, each
//! in a line of its own after the mapping's last member, at the mapping's
//! indentation, and [`Yaml::put_at`](crate::Yaml::put_at) adds them before
//! the member at an index. What is written is a [`Tree`]: a scalar, or a
//! sequence or a mapping of values. The text was read with [`read`] when the file was, so what
//! the reader refuses is refused there, and the text an edit writes is read
//! again, so an edit that would pass the bounds is refused too. That text
//! is taken only where it says what the old one did but for the value set
//! and the keys added: where it would say anything else, the edit is
//! refused as [`Kind::Layout`].
//!
//! [`Yaml::push`](crate::Yaml::push),
//! [`Yaml::insert_at`](crate::Yaml::insert_at) and
//! [`Yaml::remove_at`](crate::Yaml::remove_at) add an item to a sequence
//! and take one out.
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
//! A sequence or a mapping written over a scalar is a block under its key,
//! or after its `-`, indented as the text indents its own, and the comment
//! that stood beside the scalar stays beside the key. Inside brackets it is
//! written in some of its own. Nothing is written over a sequence or a
//! mapping that is there: the comments in it would go with it.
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
//! [`Scalar::Tagged`] writes a scalar with its tag.

use std::ops::Range;

use lunarlight_lines::{Ends, first_end};
use saphyr_parser::{Event, Parser, ScalarStyle};

use crate::document::Held;
use crate::read::{held, own, written_tag};
use crate::{Document, Error, Kind, Options, Quoting, read};

mod block;
mod events;
mod items;
mod layout;
mod plant;
mod spell;
mod tree;

use events::{Read, but, events, writes};
use layout::Layout;
use tree::{Piece, pieces, sound};

pub(crate) use items::{added as added_item, removed as removed_item};
pub use tree::Tree;

/// A scalar written at a path.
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
    /// Text with a tag, as `!secret db_password` is: the tag as it is
    /// written, with its `!`, and the text it is before. An edit writes one
    /// only where [`Options::tags`](crate::Options::tags) takes tags, as the
    /// text it writes is read again.
    Tagged {
        /// The tag, as it is written.
        tag: &'v str,
        /// What the scalar says.
        text: &'v str,
    },
}

impl Scalar<'_> {
    /// The kind's name: `null`, `bool`, `integer`, `string` or `tagged`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "bool",
            Self::Integer(_) => "integer",
            Self::Text(_) => "string",
            Self::Tagged { .. } => "tagged",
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

/// Which keys on the way an edit adds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Adds {
    /// None: a path that names nothing is refused.
    Nothing,
    /// Those a block mapping does not have, after its last member.
    Last,
    /// The same, before the member at an index, from 0. The number of its
    /// members is the place after the last.
    At(usize),
}

impl Adds {
    /// Whether the keys are added to a mapping of `count` members where this
    /// says: before the one at the index it answers, or after the last.
    ///
    /// # Errors
    ///
    /// [`Kind::NoPath`] where the mapping has no such place.
    fn before(self, count: usize) -> Result<Option<usize>, Kind> {
        match self {
            Self::At(index) if index > count => Err(Kind::NoPath),
            Self::At(index) if index < count => Ok(Some(index)),
            Self::At(_) | Self::Last | Self::Nothing => Ok(None),
        }
    }
}

/// `text`, which holds a document where `document` says so, with the
/// scalar `path` names written as `value`, and the keys on the way that a
/// block mapping does not have added where `adds` says; and the document
/// the text it writes reads as. A text that holds no document is given one,
/// a mapping of the keys of `path`, and so is a value written as nothing
/// that the path steps into.
///
/// # Errors
///
/// As [`Yaml::set`](crate::Yaml::set), [`Yaml::put`](crate::Yaml::put) and
/// [`Yaml::put_at`](crate::Yaml::put_at) say.
pub(crate) fn edited(
    text: &str,
    document: bool,
    path: &[&str],
    value: &Tree<'_>,
    options: &Options,
    adds: Adds,
) -> Result<(String, Document), Error> {
    let old = events(text);
    let asked = Asked {
        text,
        path,
        value,
        options,
        adds,
        layout: Layout::of(text, &old),
    };
    let made = if document {
        match walk(text, &old, path, adds) {
            Ok(Found::Scalar(target)) => asked.over(&target),
            Ok(Found::Missing(missing)) => asked.beside(&old, &missing),
            Err(refused) => Err(refused),
        }
    } else {
        asked.whole(&old)
    };
    let refused = |(kind, at): Fault| Error::new(kind, text, at);
    let made = made.map_err(refused)?;
    let now = read(&made.written, options)?;
    if kept(&old, &made, document, options.quoting) {
        Ok((made.written, now))
    } else {
        Err(refused((Kind::Layout, made.at)))
    }
}

/// Whether the text `made` writes says what `old`, the events of the old
/// one, which held a document where `document` says so, did but for what
/// `made` says it writes.
fn kept(old: &[Read<'_>], made: &Made<'_>, document: bool, quoting: Quoting) -> bool {
    but(old, &events(&made.written), &made.events, |fresh| {
        let fresh = match fresh {
            [
                Read {
                    event: Event::DocumentStart(_),
                    ..
                },
                inside @ ..,
                Read {
                    event: Event::DocumentEnd,
                    ..
                },
            ] if !document => inside,
            _ => fresh,
        };
        writes(fresh, &made.written, &made.pieces, quoting)
    })
}

/// What an edit is asked: the value to write at a path of a text, and how.
struct Asked<'a> {
    text: &'a str,
    path: &'a [&'a str],
    value: &'a Tree<'a>,
    options: &'a Options,
    adds: Adds,
    layout: Layout,
}

/// What an edit writes: the text, what it has in place of the events
/// `events` of the old one, and where it is refused, at byte `at` of the old
/// one, where it says anything else but for them.
struct Made<'a> {
    written: String,
    pieces: Vec<Piece<'a>>,
    events: Range<usize>,
    at: usize,
}

impl<'a> Asked<'a> {
    /// The value written over the scalar `target`, or as the keys on from it
    /// where it is written as nothing.
    fn over(&self, target: &Target) -> Result<Made<'a>, Fault> {
        let at = target.start;
        let rest = self.path.get(target.depth..).unwrap_or_default();
        if !rest.is_empty() {
            self.adds.before(0).map_err(|kind| (kind, at))?;
            self.within(at)?;
        }
        let pieces = pieces(rest, self.value);
        sound(&pieces, target.flow, self.options).map_err(|kind| (kind, at))?;
        let written = replaced(self.text, target, &pieces, self.layout, self.options)?;
        Ok(Made {
            written,
            pieces,
            events: target.event..target.event.saturating_add(1),
            at,
        })
    }

    /// The value written under the keys that the collection `missing` does
    /// not have, which are added to it.
    fn beside(&self, old: &[Read<'_>], missing: &Missing) -> Result<Made<'a>, Fault> {
        let place = match &missing.place {
            Some(place) if self.adds != Adds::Nothing => place,
            None if self.adds != Adds::Nothing && missing.mapping => {
                return Err((Kind::Flow, missing.at));
            }
            _ => return Err((Kind::NoPath, missing.at)),
        };
        let members = items::children(old, missing.event);
        let before = self
            .adds
            .before(members.len().div_euclid(2))
            .map_err(|kind| (kind, missing.at))?;
        let at = place.end;
        self.within(at)?;
        let rest = self.path.get(missing.depth..).unwrap_or_default();
        let pieces = pieces(rest, self.value);
        sound(&pieces, false, self.options).map_err(|kind| (kind, at))?;
        let written = match before {
            Some(index) => {
                let keys = (missing.event, &*members);
                items::with_keys(
                    self.text,
                    old,
                    keys,
                    index,
                    &pieces,
                    self.layout,
                    self.options,
                )
            }
            None => added(self.text, place, &pieces, self.layout, self.options),
        };
        // The event the keys go before: a member's own, or the mapping's end.
        let first = before
            .and_then(|index| members.get(index.saturating_mul(2)))
            .map_or(missing.close, |key| key.start);
        Ok(Made {
            written,
            pieces: inner(&pieces),
            events: first..first,
            at,
        })
    }

    /// The value written under the keys of the path, as the document of a
    /// text that holds none.
    fn whole(&self, old: &[Read<'_>]) -> Result<Made<'a>, Fault> {
        let at = self.text.len();
        let place = Place { column: 0, end: at };
        self.adds.before(0).map_err(|kind| (kind, at))?;
        self.within(at)?;
        let pieces = pieces(self.path, self.value);
        sound(&pieces, false, self.options).map_err(|kind| (kind, at))?;
        let written = added(self.text, &place, &pieces, self.layout, self.options);
        // The document goes before the end of the stream.
        let end = old.len().saturating_sub(1);
        Ok(Made {
            written,
            pieces,
            events: end..end,
            at,
        })
    }

    /// Refuses the keys of the path added at byte `at` where the text would
    /// then nest deeper than the options allow: each step of a path is a
    /// collection within the one before, the document's own value the first,
    /// so the mapping the last key is added to is as deep as the path is
    /// long.
    ///
    /// Such a text is refused once it is read back, but each key added is on
    /// a line of its own, indented a step deeper than the one before, so what
    /// is written grows with the square of their number: it is refused before
    /// it is written, where the keys would be added.
    const fn within(&self, at: usize) -> Result<(), Fault> {
        let limit = self.options.limits.most_depth();
        if self.path.len() > limit {
            return Err((Kind::TooDeep { limit }, at));
        }
        Ok(())
    }
}

/// Why an edit is refused, and the byte of the text it is refused at.
type Fault = (Kind, usize);

/// The pieces of the members of the mapping `pieces` are, without the
/// mapping itself, which is there already.
fn inner<'v>(pieces: &[Piece<'v>]) -> Vec<Piece<'v>> {
    let last = pieces.len().saturating_sub(1);
    pieces.get(1..last).unwrap_or_default().to_vec()
}

/// The most characters a key an edit writes is written in, its quotes among
/// them. A reader takes a key on one line for one only where it is no
/// longer, as YAML lets it, and reads a longer one as no YAML.
pub(crate) const LONGEST_KEY: usize = 1024;

/// How far a mapping made on the way is indented within the one it is in,
/// where the text has no block mapping within another to say.
const STEP: usize = 2;

/// What a path names in a text that was read.
enum Found {
    /// A scalar, which is replaced.
    Scalar(Target),
    /// A key or an index a collection on the path does not have.
    Missing(Missing),
}

/// A collection on a path that does not have the next step.
struct Missing {
    /// Where it starts, and the event it starts with.
    at: usize,
    event: usize,
    /// The event of its end.
    close: usize,
    /// How many steps of the path name values that are there.
    depth: usize,
    /// Whether it is a mapping, which is missing a key.
    mapping: bool,
    /// Where a key would be added, for a block mapping. A flow mapping and a
    /// sequence have none.
    place: Option<Place>,
}

/// The scalar a path names.
struct Target {
    /// How many steps of the path name it: all, but where it is written as
    /// nothing and the steps after it are keys to add under it.
    depth: usize,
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
    /// What holds it.
    around: Around,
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

/// What holds a scalar.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Around {
    /// A mapping, which a value written as nothing is written after the `:`
    /// of its key in.
    Mapping,
    /// A sequence.
    Sequence,
    /// The document, whose own value it is.
    Document,
}

/// Where a block mapping is added a key: the column its keys start at, and
/// where its last member ends.
struct Place {
    column: usize,
    end: usize,
}

/// A sequence or a mapping that is open while the path is looked for.
struct Frame {
    mapping: bool,
    flow: bool,
    /// Where it starts, and the event it starts with.
    at: usize,
    event: usize,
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
/// `events`, for an edit that adds the keys `adds` says. An error is its
/// kind and the byte it is at.
fn walk(text: &str, events: &[Read<'_>], path: &[&str], adds: Adds) -> Result<Found, Fault> {
    let mut walker = Walker {
        text,
        path,
        adds,
        open: Vec::new(),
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
    adds: Adds,
    open: Vec<Frame>,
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
    ) -> Option<Result<Found, Fault>> {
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
                // A value written as nothing holds no key, so one that is
                // added under it makes it a mapping.
                let holds = self.adds != Adds::Nothing && anchor == 0 && is_null(event);
                if depth < self.path.len() && !holds {
                    return Some(Err((Kind::Mismatch, start)));
                }
                if anchor != 0 {
                    return Some(Err((Kind::Shared, start)));
                }
                let end = scalar_end(self.text, start, end, style);
                let around = match self.open.last() {
                    Some(frame) if frame.mapping => Around::Mapping,
                    Some(_) => Around::Sequence,
                    None => Around::Document,
                };
                let holder = match self.open.last() {
                    Some(frame) if frame.mapping => frame.column,
                    Some(_) => dash(self.text, start),
                    None => None,
                };
                let text = said.to_string();
                let target = Target {
                    depth,
                    event: number,
                    start,
                    end,
                    style,
                    text,
                    flow,
                    around,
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
                self.opened(mapping, anchor, number, (start, end))
                    .err()
                    .map(Err)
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
    /// keys or deeper is the mapping's own, so the value ends there, past a
    /// `:`, on a line of the mapping: the `:` of an empty key, and that of a
    /// key after `?` on a line before it, has indentation alone before it,
    /// or nothing. What stands less deep is the line after the mapping.
    fn last(&self, start: usize, end: usize) -> usize {
        let keys = self.open.last().and_then(|frame| frame.column);
        let own = start == end && keys.is_some_and(|keys| column(self.text, end) >= keys);
        if !own {
            return unindented(self.text, end);
        }
        let colon = self
            .text
            .get(end..)
            .is_some_and(|rest| rest.starts_with(':'));
        end.saturating_add(usize::from(colon))
    }

    /// The innermost mapping has the key `name`, which starts at `start`.
    fn key(&mut self, name: String) {
        if let Some(frame) = self.open.last_mut() {
            frame.key = Some(name);
        }
    }

    /// A sequence or a mapping opens with the `number`th event, from the
    /// first to the second byte of `span`.
    fn opened(
        &mut self,
        mapping: bool,
        anchor: usize,
        number: usize,
        span: (usize, usize),
    ) -> Result<(), Fault> {
        let (start, end) = span;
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
        self.open.push(Frame {
            mapping,
            flow,
            at: start,
            event: number,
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
                end: last,
            });
            return Some(Found::Missing(Missing {
                at: closed.at,
                event: closed.event,
                close: number,
                depth,
                mapping: closed.mapping,
                place,
            }));
        }
        ended(&mut self.open, last);
        None
    }
}

/// Whether `event` is a null that says nothing of itself, by a tag: a value
/// written as nothing, or as one of the words for it.
fn is_null(event: &Event<'_>) -> bool {
    matches!(event, Event::Scalar(said, style, _, None)
        if same(said, *style, Scalar::Null, Quoting::Core))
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
    let own = text.get(line_start(text, at)..at).unwrap_or_default();
    own.trim_start_matches('\u{feff}').len()
}

/// Where the line that byte `at` is on starts.
fn line_start(text: &str, at: usize) -> usize {
    let before = text.get(..at).unwrap_or_default();
    before
        .rfind(['\n', '\r'])
        .map_or(0, |at| at.saturating_add(1))
}

/// Where the line that byte `at` is on ends: at its line end, or at the end
/// of the text.
fn line_stop(text: &str, at: usize) -> usize {
    let rest = text.get(at..).unwrap_or_default();
    at.saturating_add(rest.find(['\n', '\r']).unwrap_or(rest.len()))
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

/// `text` with the target written as `pieces`, or as it is where the
/// target already says what they do.
///
/// # Errors
///
/// [`Kind::NoPath`] for a value written as nothing that no new value has a
/// place after, as [`after_nothing`] says.
fn replaced(
    text: &str,
    target: &Target,
    pieces: &[Piece<'_>],
    layout: Layout,
    options: &Options,
) -> Result<String, Fault> {
    let quoting = options.quoting;
    let scalar = match pieces {
        [Piece::Scalar(value)] => Some(*value),
        _ => None,
    };
    if scalar.is_some_and(|value| says(text, target, value, quoting)) {
        return Ok(text.to_owned());
    }
    let (tag, new) = match scalar {
        Some(Scalar::Text(new)) => (String::new(), Some(new)),
        Some(Scalar::Tagged { tag, text: new }) => (format!("{tag} "), Some(new)),
        _ => (String::new(), None),
    };
    // A block takes a text as a block where one can hold it.
    if let Some(new) = new
        && let Some(mark) = block::Mark::of(target.style)
        && let Some((end, block)) = block::written(text, target, mark, new)
    {
        let before = text.get(..target.start).unwrap_or_default();
        let after = text.get(end..).unwrap_or_default();
        return Ok(format!("{before}{tag}{block}{after}"));
    }
    let nothing = target.text.is_empty() && target.style == ScalarStyle::Plain && !target.tagged;
    let range = if nothing {
        let place = after_nothing(text, target).ok_or((Kind::NoPath, target.start))?;
        place..place
    } else {
        target.start..target.end
    };
    let spelled = match (scalar, pieces) {
        (Some(value), _) => spell::scalar(value, Some(target.style), target.flow, quoting),
        (None, [Piece::Open { empty: false, .. }, ..]) if !target.flow => {
            return Ok(plant::planted(
                text, target, &range, pieces, layout, options,
            ));
        }
        (None, _) => layout::flow(pieces, quoting),
    };
    let before = text.get(..range.start).unwrap_or_default();
    let after = text.get(range.end..).unwrap_or_default();
    // What is written where nothing was is parted from its `:` or its `-`.
    let gap = if nothing && !before.ends_with([' ', '\t']) {
        " "
    } else {
        ""
    };
    Ok(format!("{before}{gap}{spelled}{after}"))
}

/// Where a new value goes in the place of the target, which is written as
/// nothing: after its key's `:`, or its item's `-`. None where it has no
/// place: for one whose key has no `:` after it, as `? a` and `{a}` are
/// written, whatever `:` of another mapping follows it, and for one that
/// stands at the start of a line, as the value of a document that says
/// nothing does.
///
/// The parser places a value of a mapping written as nothing at its key's
/// `:`, white space before the `:` or not. A value whose key has no `:` is
/// placed at whatever comes next, which can be a `:` that begins a plain
/// scalar, as `:a` does after `?` alone on its line: that `:` is no key's,
/// and writing after it would change the scalar. So can a `:` less deep than
/// the keys of the value's block mapping, as the one after `a:`, `  ? k` is
/// at the start of its line: it is the `:` of a key written as nothing in
/// the mapping around, and what is written after it is that key's value.
fn after_nothing(text: &str, target: &Target) -> Option<usize> {
    let place = if target.around == Around::Mapping {
        let rest = text.get(target.start..).unwrap_or_default();
        let colon = rest
            .strip_prefix(':')
            .is_some_and(|after| ends_nothing(after, target.flow));
        let own = target
            .holder
            .is_none_or(|keys| column(text, target.start) >= keys);
        (colon && own).then(|| target.start.saturating_add(1))?
    } else {
        after_dash(text, target.start)?
    };
    let before = text.get(..place).unwrap_or_default();
    (!before.ends_with(['\n', '\r'])).then_some(place)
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
    let line = line_start(text, start);
    let on_line = text.get(line..start).unwrap_or_default();
    let Some(hash) = on_line.find('#') else {
        return Some(start);
    };
    let dash = on_line.get(..hash).unwrap_or_default().rfind('-')?;
    Some(line.saturating_add(dash).saturating_add(1))
}

/// Whether the target already says what `value` says, a text to the readers
/// `quoting` names.
fn says(text: &str, target: &Target, value: Scalar<'_>, quoting: Quoting) -> bool {
    match value {
        Scalar::Tagged { tag, text: new } => {
            target.tagged && written_tag(text, target.start) == Some(tag) && target.text == new
        }
        // A tag says something of the value the new one does not.
        _ => !target.tagged && same(&target.text, target.style, value, quoting),
    }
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

/// `text` with the members of the mapping `pieces` are added after the last
/// member of the block mapping at `place`.
fn added(
    text: &str,
    place: &Place,
    pieces: &[Piece<'_>],
    layout: Layout,
    options: &Options,
) -> String {
    let end = line_end(text);
    let (range, lead) = opening(text, place.end);
    let before = text.get(..range.start).unwrap_or_default();
    let after = text.get(range.end..).unwrap_or_default();
    let room = options.limits.most_bytes().saturating_sub(before.len());
    let margin = " ".repeat(place.column);
    let lines = layout.block(pieces, place.column, room, end, options.quoting);
    format!("{before}{lead}{margin}{lines}{end}{after}")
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
