//! Several edits made on one text, each seeing the ones before it.
//!
//! An edit planned on a [`Document`] is planned on the text it was read
//! from, so a second edit planned on the same document knows nothing of the
//! first: a key added and then set, or an object made and then filled, has
//! to be read again between the two. A [`Session`] does that reading: each
//! edit is planned on the text as the edits before it left it, and made at
//! once, so every one is planned, styled and bounded as it would be on its
//! own.
//!
//! What the session has done is kept as pieces of the text it was given
//! and of the text the edits added, so that [`Session::edits`] answers the
//! changes as byte ranges of that first text: a caller that keeps its own
//! positions, as an editor's buffer does, replays them there. Every byte no
//! edit touched is kept as it was, and an edit that undoes one before it
//! leaves no change behind.
//!
//! The session holds copies of the text, which may hold a credential, and
//! wipes each when it is replaced or let go of.

use std::fmt;
use std::ops::Range;

use zeroize::Zeroizing;

use crate::document::{Document, Step};
use crate::new::New;
use crate::{Edits, Error, Options, parse};

/// A text edited one edit after another, each planned on the text as the
/// ones before it left it.
///
/// Each method plans its edit as [`Document`]'s method of the same name
/// does, on the text as it is now, and makes it. A refused edit leaves the
/// text as it was, and the session may go on: the byte and the line a
/// refusal names are in the text as the edits before it left it.
pub struct Session {
    /// The text as it was given.
    original: Zeroizing<String>,
    /// The text as the edits have left it.
    text: Zeroizing<String>,
    /// What every edit is read and planned with.
    options: Options,
    /// The text as the edits have left it, as runs of the text as it was
    /// given and of text the edits added, in order.
    pieces: Vec<Piece>,
}

/// A run of an edited text.
enum Piece {
    /// The bytes of the text as it was given, kept as they were.
    Kept(Range<usize>),
    /// Text an edit added.
    Added(Zeroizing<String>),
}

impl Piece {
    /// How many bytes it is.
    fn len(&self) -> usize {
        match self {
            Self::Kept(range) => range.len(),
            Self::Added(text) => text.len(),
        }
    }
}

impl fmt::Debug for Session {
    /// How long the text is, and not the text: it may hold a value a caller
    /// would not see in a log.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("bytes", &self.text.len())
            .field("changed", &(*self.text != *self.original))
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
        parse(text, options)?;
        Ok(Self {
            original: Zeroizing::new(text.to_owned()),
            text: Zeroizing::new(text.to_owned()),
            options: *options,
            pieces: vec![Piece::Kept(0..text.len())],
        })
    }

    /// The text as the edits have left it.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The text as it was given.
    #[must_use]
    pub fn original(&self) -> &str {
        &self.original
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
        for piece in &self.pieces {
            match piece {
                Piece::Added(text) => added.push(text),
                Piece::Kept(range) => {
                    self.change(&mut edits, from..range.start, &added);
                    added.clear();
                    from = range.end;
                }
            }
        }
        self.change(&mut edits, from..self.original.len(), &added);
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
        if self.original.get(range.clone()) != Some(text.as_str()) {
            edits.replace(range, text.as_str());
        }
    }

    /// Replaces the value `path` names, as [`Document::set`] does.
    ///
    /// # Errors
    ///
    /// As [`Document::set`], on the text as it is now.
    pub fn set(&mut self, path: &[Step<'_>], value: &New<'_>) -> Result<(), Error> {
        self.edit(|document| document.set(path, value))
    }

    /// Sets the value `path` names, adding the keys on the way, as
    /// [`Document::put`] does.
    ///
    /// # Errors
    ///
    /// As [`Document::put`], on the text as it is now.
    pub fn put(&mut self, path: &[Step<'_>], value: &New<'_>) -> Result<(), Error> {
        self.edit(|document| document.put(path, value))
    }

    /// Adds a member to the object `path` names, as [`Document::insert`]
    /// does.
    ///
    /// # Errors
    ///
    /// As [`Document::insert`], on the text as it is now.
    pub fn insert(&mut self, path: &[Step<'_>], key: &str, value: &New<'_>) -> Result<(), Error> {
        self.edit(|document| document.insert(path, key, value))
    }

    /// Adds a member at `index` among those of the object `path` names, as
    /// [`Document::insert_at`] does.
    ///
    /// # Errors
    ///
    /// As [`Document::insert_at`], on the text as it is now.
    pub fn insert_at(
        &mut self,
        path: &[Step<'_>],
        index: usize,
        key: &str,
        value: &New<'_>,
    ) -> Result<(), Error> {
        self.edit(|document| document.insert_at(path, index, key, value))
    }

    /// Takes out the member or element `path` names, as
    /// [`Document::remove`] does.
    ///
    /// # Errors
    ///
    /// As [`Document::remove`], on the text as it is now.
    pub fn remove(&mut self, path: &[Step<'_>]) -> Result<(), Error> {
        self.edit(|document| document.remove(path))
    }

    /// Gives the member `path` names the key `key`, as
    /// [`Document::rename`] does.
    ///
    /// # Errors
    ///
    /// As [`Document::rename`], on the text as it is now.
    pub fn rename(&mut self, path: &[Step<'_>], key: &str) -> Result<(), Error> {
        self.edit(|document| document.rename(path, key))
    }

    /// Reads the text as it is now, plans an edit on it with `plan`, and
    /// makes it. The planned changes are wiped once they are made, or
    /// refused: what they add is kept in the session's own pieces.
    fn edit(
        &mut self,
        plan: impl FnOnce(&Document<'_>) -> Result<Edits, Error>,
    ) -> Result<(), Error> {
        let document = parse(&self.text, &self.options)?;
        let mut edits = plan(&document)?;
        let made = edits.apply(&self.text).map(|text| {
            self.pieces = spliced(&self.pieces, &edits);
            self.text = Zeroizing::new(text);
        });
        edits.wipe();
        made
    }
}

/// `pieces` with the changes of `edits`, which are planned on the text they
/// make, made.
fn spliced(pieces: &[Piece], edits: &Edits) -> Vec<Piece> {
    let mut spliced = Vec::new();
    let mut from = 0;
    for replacement in edits.replacements() {
        let range = replacement.range();
        within(pieces, from..range.start, &mut spliced);
        if !replacement.text().is_empty() {
            push(
                &mut spliced,
                Piece::Added(Zeroizing::new(replacement.text().to_owned())),
            );
        }
        from = range.end;
    }
    let length = pieces.iter().map(Piece::len).fold(0, usize::saturating_add);
    within(pieces, from..length, &mut spliced);
    spliced
}

/// The bytes `range` of the text `pieces` make, as pieces, onto `out`.
fn within(pieces: &[Piece], range: Range<usize>, out: &mut Vec<Piece>) {
    let mut start: usize = 0;
    for piece in pieces {
        let end = start.saturating_add(piece.len());
        let (from, to) = (range.start.max(start), range.end.min(end));
        if from < to {
            let (from, to) = (from.saturating_sub(start), to.saturating_sub(start));
            let part = match piece {
                Piece::Kept(kept) => {
                    Piece::Kept(kept.start.saturating_add(from)..kept.start.saturating_add(to))
                }
                Piece::Added(text) => Piece::Added(Zeroizing::new(
                    text.get(from..to).unwrap_or_default().to_owned(),
                )),
            };
            push(out, part);
        }
        start = end;
    }
}

/// Puts `piece` after `pieces`, joined to the last where both are kept and
/// meet, or both added.
fn push(pieces: &mut Vec<Piece>, piece: Piece) {
    match (pieces.last_mut(), piece) {
        (Some(Piece::Kept(last)), Piece::Kept(next)) if last.end == next.start => {
            last.end = next.end;
        }
        (Some(Piece::Added(last)), Piece::Added(next)) => {
            // Made at the length of both, so that no buffer the last outgrew
            // is let go of unwiped; the two it joins are wiped as they go.
            let mut joined =
                Zeroizing::new(String::with_capacity(last.len().saturating_add(next.len())));
            joined.push_str(last.as_str());
            joined.push_str(next.as_str());
            *last = joined;
        }
        (_, piece) => pieces.push(piece),
    }
}

#[cfg(test)]
mod tests;
