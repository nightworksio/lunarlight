//! Changes to a text by the bytes they replace.

use std::fmt;
use std::ops::Range;

use zeroize::Zeroize;

use crate::{Error, Kind};

/// The changes to one text, each with the bytes it replaces.
///
/// Every byte outside them stays as it is. An edit planned on a
/// [`Document`](crate::Document) is a list of these, so a caller may apply
/// it with [`apply`](Self::apply), or replace the ranges itself, in an
/// editor's buffer or with positions of its own to move.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Edits {
    /// In the order they are made: by where they start, an insertion before
    /// a replacement at the same place, and in the order they were given
    /// where both are the same.
    replacements: Vec<Replacement>,
}

/// One change: the bytes of `range` replaced by `text`. An empty range puts
/// `text` between two bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct Replacement {
    range: Range<usize>,
    text: String,
}

impl Replacement {
    /// The bytes it replaces, of the text it was planned on.
    #[must_use]
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }

    /// What it puts in their place.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

impl fmt::Debug for Replacement {
    /// Its range and how long its text is, and not the text: it may be a
    /// value a caller would not see in a log.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.text.len() {
            1 => write!(f, "{:?} => 1 byte", self.range),
            length => write!(f, "{:?} => {length} bytes", self.range),
        }
    }
}

impl fmt::Debug for Edits {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(&self.replacements).finish()
    }
}

impl Edits {
    /// No change.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Puts `text` where `range` is. An empty range puts it between two
    /// bytes, after what was put in the same place before.
    pub fn replace(&mut self, range: Range<usize>, text: impl Into<String>) {
        let key = (range.start, range.end);
        let at = self
            .replacements
            .partition_point(|replacement| (replacement.range.start, replacement.range.end) <= key);
        self.replacements.insert(
            at,
            Replacement {
                range,
                text: text.into(),
            },
        );
    }

    /// Adds every change of `other`, after those of this one at the same
    /// place.
    pub fn extend(&mut self, other: Self) {
        for replacement in other.replacements {
            self.replace(replacement.range, replacement.text);
        }
    }

    /// The changes, in the order they are made.
    #[must_use]
    pub fn replacements(&self) -> &[Replacement] {
        &self.replacements
    }

    /// Whether there is no change: the text stays as it is.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.replacements.is_empty()
    }

    /// Wipes the text of each change, before the changes are let go of: an
    /// edit a session plans and makes at once may set a credential.
    pub(crate) fn wipe(&mut self) {
        for replacement in &mut self.replacements {
            replacement.text.zeroize();
        }
    }

    /// How long a text of `length` bytes is with the changes made.
    pub(crate) fn length_after(&self, length: usize) -> usize {
        self.replacements
            .iter()
            .fold(length, |length, replacement| {
                length
                    .saturating_add(replacement.text.len())
                    .saturating_sub(replacement.range.len())
            })
    }

    /// `text` with the changes made.
    ///
    /// # Errors
    ///
    /// [`Kind::Range`] at the first change that is not within `text`, does
    /// not start and end on a character's boundary, or overlaps one before
    /// it. Changes planned on a document never do, on the text it was
    /// read from.
    pub fn apply(&self, text: &str) -> Result<String, Error> {
        let mut changed = String::with_capacity(self.length_after(text.len()));
        let mut from = 0;
        for Replacement { range, text: new } in &self.replacements {
            let fits = from <= range.start
                && range.start <= range.end
                && text.is_char_boundary(range.start)
                && text.is_char_boundary(range.end);
            if !fits {
                return Err(Error::new(Kind::Range, text, range.start));
            }
            changed.push_str(text.get(from..range.start).unwrap_or_default());
            changed.push_str(new);
            from = range.end;
        }
        changed.push_str(text.get(from..).unwrap_or_default());
        Ok(changed)
    }
}

#[cfg(test)]
mod tests;
