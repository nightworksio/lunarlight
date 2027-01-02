//! What is due, found by its instant in a [`Kv`], whose keys it pages in
//! their order.
//!
//! Work that waits for an instant, a queue's message or a workflow's
//! instance, is a record under its own name. To find what is due among the
//! records is to read all of them, which costs more the more of them wait.
//! So each has an entry in an index beside it: a key whose first part under
//! the index is the instant it is due, as [`digits`] writes one, and whose
//! other parts name the record. A store pages its keys in the order of
//! their parts, so a [`Reading`] goes from the first entry to the first
//! that is not due yet, and reads no record of one that waits.
//!
//! The record is what is so, and its entry only points to it. A record is
//! written first and its entry after, by [`moved`], so a writer that stops
//! between the two leaves one of two things:
//!
//! - **An entry whose record is gone, or is due at another instant.** Whoever
//!   reads it finds so, and lets go of it by [`let_go`].
//! - **A record with no entry**, which no reading finds. So whoever reads the
//!   index also looks over the next few records, a [`Stretch`] of them from
//!   where the last look stopped, and writes the entry of one that has none.
//!
//! What an entry's other parts are is its component's to choose, so that no
//! two records written at different times share one: an entry let go of late
//! is then never that of a record written since.

use std::fmt;

use lunarlight_secret::REDACTED;

use crate::error::StoreError;
use crate::kv::Kv;
use crate::page::{Cursor, PageSize};

/// The bit that turns the order of instants into that of their digits: with
/// it flipped, the earliest instant is the least number.
const SIGN: u64 = 1 << 63;

/// How many keys a stretch reads at a time.
const PAGE: usize = 100;

/// `at`, in milliseconds since the Unix epoch, as sixteen lower-case
/// hexadecimal digits, which every store orders as the instants are ordered:
/// they are of one length, and are letters and digits, which a store's name
/// of a key keeps as they are.
#[must_use]
pub fn digits(at: i64) -> String {
    let number = at.cast_unsigned() ^ SIGN;
    format!("{number:016x}")
}

/// The instant `digits` is, where [`digits`] wrote it: any other way of
/// writing it would stand elsewhere in the store's order.
#[must_use]
pub fn instant(digits: &str) -> Option<i64> {
    let is_written = digits.len() == 16
        && digits
            .bytes()
            .all(|digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f'));
    if !is_written {
        return None;
    }
    let number = u64::from_str_radix(digits, 16).ok()?;
    Some((number ^ SIGN).cast_signed())
}

/// Lets go of what `kv` keeps at `key`, where the store answers: an entry
/// left behind is let go of by the next reading that comes by it.
pub async fn let_go<K: Kv + ?Sized>(kv: &K, key: &[String]) {
    if let Ok(Some(kept)) = kv.get(key).await {
        let _ = kv.delete_if(key, kept.versionstamp).await;
    }
}

/// Moves the entry of a record from `old` to `new`, once the record was
/// written, each new entry holding `mark`: the new one first, so that the
/// record is without one only where its writer stops in between.
///
/// The record is written whatever the store answers to these. An entry left
/// behind is let go of by the reading that comes by it, and one that was not
/// made is made as its record is looked over.
pub async fn moved<K: Kv + ?Sized>(
    kv: &K,
    old: Option<&[String]>,
    new: Option<&[String]>,
    mark: &[u8],
) {
    if old == new {
        return;
    }
    if let Some(new) = new {
        let _ = kv.set_if(new, mark.to_vec(), None).await;
    }
    if let Some(old) = old {
        let_go(kv, old).await;
    }
}

/// A reading of an index, from its first entry up to the first that is not
/// due yet.
pub struct Reading<'k, K: ?Sized> {
    kv: &'k K,
    under: Vec<String>,
    now: i64,
    looks: usize,
    after: Option<Cursor>,
    keys: std::vec::IntoIter<Vec<String>>,
}

/// Neither the store nor a key is shown, which may name what is kept there.
impl<K: ?Sized> fmt::Debug for Reading<'_, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reading")
            .field("now", &self.now)
            .field("looks", &self.looks)
            .finish_non_exhaustive()
    }
}

impl<'k, K: Kv + ?Sized> Reading<'k, K> {
    /// The entries under `under` of `kv` that are due at `now`, `most` of
    /// them at most.
    #[must_use]
    pub fn new(kv: &'k K, under: Vec<String>, now: i64, most: usize) -> Self {
        Self {
            kv,
            under,
            now,
            looks: most,
            after: None,
            keys: Vec::new().into_iter(),
        }
    }

    /// The key of the next entry that is due, or `None` once there is none.
    ///
    /// A key under the index whose first part is no instant is answered as
    /// well, in its place: the index holds nothing the records do not, so
    /// whoever reads one lets go of it.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says. What was answered before
    /// was read, and the next call asks for the same page again.
    pub async fn read(&mut self) -> Result<Option<Vec<String>>, StoreError> {
        loop {
            if let Some(key) = self.keys.next() {
                let at = key.get(self.under.len()).and_then(|digits| instant(digits));
                if at.is_none_or(|at| at <= self.now) {
                    return Ok(Some(key));
                }
                // Those after it are due later still.
                self.looks = 0;
                self.keys = Vec::new().into_iter();
            }
            if self.looks == 0 {
                return Ok(None);
            }
            let asked = self.looks.min(PageSize::MOST);
            let size = PageSize::new(asked).map_err(StoreError::refused)?;
            let page = self.kv.page(&self.under, self.after.clone(), size).await?;
            // A page with no key is a look as well, so that a store that
            // answers many is not asked for ever.
            let looked = page.keys.len().max(1);
            self.looks = match page.next {
                Some(_) => self.looks.saturating_sub(looked),
                None => 0,
            };
            self.after = page.next;
            self.keys = page.keys.into_iter();
        }
    }
}

/// Some of the keys under a prefix, for one look over what is there.
#[non_exhaustive]
pub struct Stretch {
    /// Their keys.
    pub keys: Vec<Vec<String>>,
    /// Whether no other that looked at once was handed them: where it is
    /// `false`, another moved the place on first, and the stretch after it
    /// is not yet looked at.
    pub is_ours: bool,
}

/// No key is shown, as a [`Page`](crate::Page)'s are not.
impl fmt::Debug for Stretch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stretch")
            .field("keys", &format_args!("{REDACTED}"))
            .field("is_ours", &self.is_ours)
            .finish()
    }
}

impl Stretch {
    /// The next `most` keys under `under` of `kv`, from the place kept at
    /// `place`, the place moved on past them: each look takes up where the
    /// last one stopped, whichever process made it, and starts at the first
    /// key again once the last was looked at.
    ///
    /// A place that cannot be read from is let go of, and the next stretch
    /// starts at the first key. Where a place cannot be written, as in a store
    /// that takes few writes of one key, the keys are looked at all the same.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says.
    pub async fn next<K: Kv + ?Sized>(
        kv: &K,
        under: &[String],
        place: &[String],
        most: usize,
    ) -> Result<Self, StoreError> {
        let stood = kv.get(place).await?;
        let mut goes_on = stood.as_ref().and_then(|stamped| {
            let text = std::str::from_utf8(&stamped.value).ok()?;
            Cursor::read(text).ok()
        });
        let stood = stood.map(|stamped| stamped.versionstamp);
        let mut left = most;
        let mut keys = Vec::new();
        while left > 0 {
            let asked = left.min(PAGE);
            let size = PageSize::new(asked).map_err(StoreError::refused)?;
            let page = match kv.page(under, goes_on, size).await {
                Ok(page) => page,
                Err(error) => {
                    if let Some(stood) = stood {
                        kv.delete_if(place, stood).await?;
                    }
                    return Err(error);
                }
            };
            keys.extend(page.keys);
            goes_on = page.next;
            if goes_on.is_none() {
                break;
            }
            left = left.saturating_sub(asked);
        }
        let moved = match (goes_on, stood) {
            (Some(next), stood) => {
                let text = next.expose().into_bytes();
                let written = kv.set_if(place, text, stood).await;
                written.map(|written| written.is_some())
            }
            (None, Some(stood)) => kv.delete_if(place, stood).await,
            (None, None) => Ok(true),
        };
        let is_ours = moved.unwrap_or(true);
        Ok(Self { keys, is_ours })
    }
}

#[cfg(test)]
mod tests;
