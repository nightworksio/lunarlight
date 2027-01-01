//! Several edits made on one text, each seeing the ones before it.
//!
//! An edit planned on a [`Document`] is planned on the text it was read
//! from, so a second edit planned on the same document knows nothing of the
//! first: a key added and then set, or an object made and then filled, has
//! to be read again between the two. A [`Session`] plans each edit on the
//! text as the edits before it left it, and makes it at once, so every one
//! is planned, styled and bounded as it would be on its own.
//!
//! It reads the text once. What it read is changed with each edit, so an
//! edit takes time for the bytes it writes and those it takes out, and for
//! how deep it is made, however long the text is: a run of edits takes time
//! about in proportion to the text and the edits together.
//!
//! What the session has done is kept as parts of the text it was given and
//! of the text the edits added, so that [`Session::edits`] answers the
//! changes as byte ranges of that first text: a caller that keeps its own
//! positions, as an editor's buffer does, replays them there. Every byte no
//! edit touched is kept as it was, and an edit that undoes one before it
//! leaves no change behind.
//!
//! The session holds copies of the text, which may hold a credential, and
//! wipes each when it is let go of. Text an edit added and a later one took
//! out is held too, until the session compacts: once it holds more than
//! [`COMPACTS_PAST`] times as many bytes as the text is, it writes the text
//! out, reads that again with where each byte of it was in the text as it
//! was given, and wipes what it held. What it holds is then bounded by the
//! text, and each byte is read again about once for each time as many
//! bytes as it is that the edits wrote. [`Options::compaction`] turns it
//! off.

use std::fmt;
use std::ops::Range;
use std::sync::OnceLock;

use zeroize::Zeroizing;

use crate::document::Step;
use crate::live::Live;
use crate::new::New;
use crate::plan::{self, Planned, Tree};
use crate::{Edits, Error, Options, parse};

/// How many times as many bytes as its text a session holds before it
/// compacts: enough that it reads its text again seldom, and few enough
/// that what it holds stays near what the text is.
pub const COMPACTS_PAST: usize = 4;

/// A text edited one edit after another, each planned on the text as the
/// ones before it left it.
///
/// Each method plans its edit as [`Document`](crate::Document)'s method of the same name
/// does, on the text as it is now, and makes it. A refused edit leaves the
/// text as it was, and the session may go on: the byte and the line a
/// refusal names are in the text as the edits before it left it.
pub struct Session {
    /// The text as the edits have left it, as a tree.
    live: Live,
    /// The text as it was given, and where each byte `live` was read from
    /// was in it, once the session has compacted.
    given: Option<Given>,
    /// What the text is read and edited with.
    options: Options,
    /// The same as text, from when it is asked for until the next edit.
    text: OnceLock<Zeroizing<String>>,
}

/// The text a session was given, kept beside a [`Live`] read from the text
/// as the edits left it.
struct Given {
    /// The text as it was given.
    text: Zeroizing<String>,
    /// Each run of the text the [`Live`] was read from, by where it starts
    /// there, and where it was in the text as it was given, or `None` for
    /// one an edit wrote. The first starts at 0, and each goes on to where
    /// the next starts.
    runs: Vec<(usize, Option<usize>)>,
}

impl Given {
    /// Hands `visit` the bytes `part`, which are at `at` in the text the
    /// [`Live`] was read from, as runs, each with where it was in the text
    /// as it was given, where it was in that.
    fn split<'p>(&self, part: &'p str, at: usize, visit: &mut impl FnMut(&'p str, Option<usize>)) {
        let end = at.saturating_add(part.len());
        let first = self.runs.partition_point(|(start, _)| *start <= at);
        let runs = self.runs.iter().skip(first.saturating_sub(1));
        let mut next = self.runs.iter().skip(first).map(|(start, _)| *start);
        for (start, was) in runs {
            if *start >= end {
                break;
            }
            let from = at.max(*start);
            let to = next.next().map_or(end, |next| next.min(end));
            let piece = part
                .get(from.saturating_sub(at)..to.saturating_sub(at))
                .unwrap_or_default();
            let was = was.map(|was| was.saturating_add(from.saturating_sub(*start)));
            visit(piece, was);
        }
    }
}

impl fmt::Debug for Session {
    /// How long the text is, and not the text: it may hold a value a caller
    /// would not see in a log.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("bytes", &self.live.size())
            .field("changed", &self.changed())
            .finish_non_exhaustive()
    }
}

impl Session {
    /// A session on `text`, read and edited with `options`: its limits, and
    /// the layout of what is added where the text shows none.
    ///
    /// # Errors
    ///
    /// As [`parse`] where `text` is not JSON within the limits.
    pub fn new(text: &str, options: &Options) -> Result<Self, Error> {
        Ok(Self {
            live: Live::new(&parse(text, options)?, options),
            given: None,
            options: *options,
            text: OnceLock::new(),
        })
    }

    /// The text as the edits have left it.
    ///
    /// It is put together when it is first asked for after an edit, which
    /// takes time for all of it: a caller that makes many edits asks for it
    /// once, after the last.
    #[must_use]
    pub fn text(&self) -> &str {
        self.text.get_or_init(|| {
            // Made at its whole length, so that no buffer it outgrew is let
            // go of unwiped.
            let mut text = Zeroizing::new(String::with_capacity(self.live.size()));
            self.live.parts(|part, _| text.push_str(part));
            text
        })
    }

    /// The text as it was given.
    #[must_use]
    pub fn original(&self) -> &str {
        self.given
            .as_ref()
            .map_or_else(|| self.live.given(), |given| given.text.as_str())
    }

    /// Each part of the text in order, as its bytes and, where it is of the
    /// text as it was given, where it is in that.
    fn parts<'s>(&'s self, mut visit: impl FnMut(&'s str, Option<usize>)) {
        match &self.given {
            None => self.live.parts(visit),
            Some(given) => self.live.parts(|part, at| match at {
                Some(at) => given.split(part, at, &mut visit),
                None => visit(part, None),
            }),
        }
    }

    /// Whether the text is other than it was given, told from its parts, so
    /// that a line of a log puts no text together.
    fn changed(&self) -> bool {
        let mut rest = Some(self.original());
        self.live
            .parts(|part, _| rest = rest.and_then(|rest| rest.strip_prefix(part)));
        rest != Some("")
    }

    /// Every change the session has made, as the bytes each replaces of the
    /// text as it was given: applied to it, they give [`text`](Self::text).
    ///
    /// Bytes no edit touched are in no change, and neither is text an edit
    /// added and a later one took out again, nor bytes a later edit wrote
    /// back as they were, so the changes are as few and as small as the
    /// edits leave them.
    #[must_use]
    pub fn edits(&self) -> Edits {
        let mut edits = Edits::new();
        let mut from = 0;
        let mut added: Vec<&str> = Vec::new();
        self.parts(|part, at| {
            if let Some(at) = at {
                self.change(&mut edits, from..at, &added);
                added.clear();
                from = at.saturating_add(part.len());
            } else {
                added.push(part);
            }
        });
        self.change(&mut edits, from..self.original().len(), &added);
        edits
    }

    /// Adds to `edits` the change of the bytes `range` of the text as it was
    /// given to the text `added` joins, where that is a change.
    ///
    /// The joined text is made at its whole length and wiped when it is let
    /// go of, so that no buffer it outgrew, and no copy the change does not
    /// keep, is let go of unwiped.
    fn change(&self, edits: &mut Edits, range: Range<usize>, added: &[&str]) {
        let text = Zeroizing::new(added.concat());
        if self.original().get(range.clone()) != Some(text.as_str()) {
            edits.replace(range, text.as_str());
        }
    }

    /// Replaces the value `path` names, as [`Document::set`](crate::Document::set) does.
    ///
    /// # Errors
    ///
    /// As [`Document::set`](crate::Document::set), on the text as it is now.
    pub fn set(&mut self, path: &[Step<'_>], value: &New<'_>) -> Result<(), Error> {
        self.edit(|live| plan::set(live, path, value))
    }

    /// Sets the value `path` names, adding the keys on the way, as
    /// [`Document::put`](crate::Document::put) does.
    ///
    /// # Errors
    ///
    /// As [`Document::put`](crate::Document::put), on the text as it is now.
    pub fn put(&mut self, path: &[Step<'_>], value: &New<'_>) -> Result<(), Error> {
        self.edit(|live| plan::put(live, path, value))
    }

    /// Adds a member to the object `path` names, as [`Document::insert`](crate::Document::insert)
    /// does.
    ///
    /// # Errors
    ///
    /// As [`Document::insert`](crate::Document::insert), on the text as it is now.
    pub fn insert(&mut self, path: &[Step<'_>], key: &str, value: &New<'_>) -> Result<(), Error> {
        self.edit(|live| plan::insert(live, path, key, value))
    }

    /// Adds a member at `index` among those of the object `path` names, as
    /// [`Document::insert_at`](crate::Document::insert_at) does.
    ///
    /// # Errors
    ///
    /// As [`Document::insert_at`](crate::Document::insert_at), on the text as it is now.
    pub fn insert_at(
        &mut self,
        path: &[Step<'_>],
        index: usize,
        key: &str,
        value: &New<'_>,
    ) -> Result<(), Error> {
        self.edit(|live| plan::insert_at(live, path, index, key, value))
    }

    /// Takes out the member or element `path` names, as
    /// [`Document::remove`](crate::Document::remove) does.
    ///
    /// # Errors
    ///
    /// As [`Document::remove`](crate::Document::remove), on the text as it is now.
    pub fn remove(&mut self, path: &[Step<'_>]) -> Result<(), Error> {
        self.edit(|live| plan::remove(live, path))
    }

    /// Gives the member `path` names the key `key`, as
    /// [`Document::rename`](crate::Document::rename) does.
    ///
    /// # Errors
    ///
    /// As [`Document::rename`](crate::Document::rename), on the text as it is now.
    pub fn rename(&mut self, path: &[Step<'_>], key: &str) -> Result<(), Error> {
        self.edit(|live| plan::rename(live, path, key))
    }

    /// Plans an edit of the text as it is now with `plan`, and makes it.
    fn edit(&mut self, plan: impl FnOnce(&Live) -> Planned<Live>) -> Result<(), Error> {
        let change = plan(&self.live)?;
        self.live.make(change)?;
        self.text = OnceLock::new();
        if self.options.compacts
            && self.live.held() > self.live.size().saturating_mul(COMPACTS_PAST)
        {
            // What was edited is, whether or not it is held anew.
            self.compact().ok();
        }
        Ok(())
    }

    /// Reads the text as the edits have left it again, with where each of
    /// its bytes was in the text as it was given, and lets go of what was
    /// held, which is wiped.
    ///
    /// # Errors
    ///
    /// As the text is read. Each edit was held to the limits, so the text is
    /// within them; were it not, the session goes on as it was, holding what
    /// it holds.
    fn compact(&mut self) -> Result<(), Error> {
        let mut text = Zeroizing::new(String::with_capacity(self.live.size()));
        let mut runs: Vec<(usize, Option<usize>)> = Vec::new();
        self.parts(|part, at| {
            let start = text.len();
            text.push_str(part);
            // A run goes on where it is the same kind, and where what was
            // given goes on there too.
            let goes_on = runs.last().is_some_and(|(begun, was)| match (was, at) {
                (None, None) => true,
                (Some(was), Some(at)) => was.saturating_add(start.saturating_sub(*begun)) == at,
                _ => false,
            });
            if !goes_on {
                runs.push((start, at));
            }
        });
        let live = Live::new(&parse(&text, &self.options)?, &self.options);
        let given = match self.given.take() {
            Some(given) => given.text,
            None => Zeroizing::new(self.live.given().to_owned()),
        };
        self.live = live;
        self.given = Some(Given { text: given, runs });
        Ok(())
    }
}

#[cfg(test)]
mod tests;
