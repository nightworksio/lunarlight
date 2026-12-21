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
//! out is held until then too.

use std::fmt;
use std::ops::Range;
use std::sync::OnceLock;

use zeroize::Zeroizing;

use crate::document::Step;
use crate::live::Live;
use crate::new::New;
use crate::plan::{self, Planned, Tree};
use crate::{Edits, Error, Options, parse};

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
    /// The same as text, from when it is asked for until the next edit.
    text: OnceLock<Zeroizing<String>>,
}

impl fmt::Debug for Session {
    /// How long the text is, and not the text: it may hold a value a caller
    /// would not see in a log.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("bytes", &self.live.size())
            .field("changed", &(self.text() != self.original()))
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
        self.live.given()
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
        self.live.parts(|part, at| {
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
        Ok(())
    }
}

#[cfg(test)]
mod tests;
