//! The rows of values that no cell names, cleared on the application's
//! schedule.
//!
//! A write puts its value in a row of its own and then swaps the cell, so
//! between the two a row is named by no cell and is still to be. A row that
//! no cell named at the sweep before is one no write is still making, and
//! is deleted. The names a sweep found are kept in a row of their own for
//! the next, as Spin starts a component for each request and keeps nothing
//! between them.

use std::collections::BTreeSet;

use lunarlight_rand::Random;
use lunarlight_store::{StoreError, names};

use super::SpinKv;
use crate::bucket::Bucket;
use crate::cell;

/// The row that holds the names of the rows the last sweep found no cell
/// named. A key's name ends with `~` and a value's row is a key's name, `=`
/// and a versionstamp, so it is neither.
pub(crate) const UNNAMED: &str = "=unnamed";

/// What a sweep did: how many rows it deleted, and how many it found no cell
/// names that the next deletes where none names them then.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Swept {
    deleted: usize,
    waiting: usize,
}

impl Swept {
    /// How many rows of values it deleted.
    #[must_use]
    pub const fn deleted(self) -> usize {
        self.deleted
    }

    /// How many rows no cell names that the next sweep deletes where none
    /// names them then.
    #[must_use]
    pub const fn waiting(self) -> usize {
        self.waiting
    }
}

/// The name of the cell whose value `name` would be the row of, where it is
/// the name of such a row: a key's name, `=`, and sixteen hexadecimal
/// digits.
fn cell_of(name: &str) -> Option<&str> {
    let (cell, stamp) = name.rsplit_once('=')?;
    let drawn = stamp.len() == 16
        && stamp
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    (drawn && names::read(cell).is_some()).then_some(cell)
}

impl<B: Bucket, R: Random> SpinKv<B, R> {
    /// Deletes the rows of values that no cell named at the last sweep and
    /// names none now, and keeps the names of those it finds no cell names
    /// for the next.
    ///
    /// A write that is stopped between its value's row and its cell leaves a
    /// row nothing reads, and so does a value replaced or deleted where the
    /// delete of its row failed. This clears them. Run it on the
    /// application's schedule, no more often than a write may take: a row
    /// that a write began before the last sweep and has not named by now is
    /// deleted. A deleted key's cell stays, as the host has no delete that
    /// names what it deletes.
    ///
    /// It reads every name of the store and the cell of each row of a value.
    ///
    /// # Errors
    ///
    /// When the store could not be reached. What a sweep that failed found
    /// is found again by the next.
    pub fn sweep(&self) -> Result<Swept, StoreError> {
        let kept = self.bucket.get(UNNAMED)?.unwrap_or_default();
        // A row another program wrote there names nothing to delete.
        let earlier: BTreeSet<&str> = std::str::from_utf8(&kept)
            .unwrap_or_default()
            .lines()
            .collect();
        let mut swept = Swept::default();
        let mut waiting = Vec::new();
        for name in self.bucket.names()? {
            let Some(cell) = cell_of(&name) else {
                continue;
            };
            if self.names_it(cell, &name)? {
                continue;
            }
            if earlier.contains(name.as_str()) {
                self.bucket.delete(&name)?;
                swept.deleted = swept.deleted.saturating_add(1);
            } else {
                waiting.push(name);
            }
        }
        swept.waiting = waiting.len();
        if waiting.is_empty() {
            self.bucket.delete(UNNAMED)?;
        } else {
            self.bucket.set(UNNAMED, waiting.join("\n").as_bytes())?;
        }
        Ok(swept)
    }

    /// Whether `cell` names the row `name`, or is not one this store wrote,
    /// so the row is left as it is.
    fn names_it(&self, cell: &str, name: &str) -> Result<bool, StoreError> {
        let Some(there) = self.bucket.get(cell)? else {
            return Ok(false);
        };
        Ok(match cell::read(&there) {
            Ok(Some(stamp)) => cell::value(cell, stamp) == name,
            Ok(None) => false,
            Err(_) => true,
        })
    }
}
