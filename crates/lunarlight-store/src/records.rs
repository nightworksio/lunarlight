//! Records of a type of their own, kept in a key-value store.
//!
//! A [`Kv`] holds bytes and hands a versionstamp back with them, and every
//! caller that changes a value does the same four things with the two: read,
//! decide, write at the versionstamp that was read, and start over where
//! another writer came first. [`Records`] does them once. A caller says what
//! a record becomes, as a value of its own type, and never holds a
//! versionstamp.
//!
//! A change that loses to another writer is tried again at once, and at most
//! as often as [`Attempts`] says. Nothing here waits between two tries: a
//! core crate has no timer, and waiting before trying again is what
//! `lunarlight-pace` is for. A record that many writers change at the same
//! moment therefore fails as [`RecordError::Contended`] rather than queueing,
//! and the caller that expects that wraps the call in a retry that waits.

mod error;
#[cfg(feature = "problem")]
mod problem;

use std::fmt;
use std::num::NonZeroU32;

pub use error::{RecordError, Unfit};

use crate::error::{FailedKind, StoreError};
use crate::kv::{Kv, Stamped, Versionstamp};

/// How a record of one type is written to bytes and read back.
///
/// The store keeps bytes and the application thinks in its own types. This
/// is the one place the two meet, so a format is chosen once for a type and
/// not at each place it is read.
pub trait Record: Sized {
    /// The record as the store keeps it.
    ///
    /// # Errors
    ///
    /// Where the record cannot be written in its format.
    fn to_bytes(&self) -> Result<Vec<u8>, Unfit>;

    /// The record `bytes` hold.
    ///
    /// # Errors
    ///
    /// Where `bytes` are not a record of this type: written by another
    /// program, in another format, or damaged.
    fn from_bytes(bytes: &[u8]) -> Result<Self, Unfit>;
}

/// Bytes are a record of themselves, for the value that has no format.
impl Record for Vec<u8> {
    fn to_bytes(&self) -> Result<Vec<u8>, Unfit> {
        Ok(self.clone())
    }

    fn from_bytes(bytes: &[u8]) -> Result<Self, Unfit> {
        Ok(bytes.to_vec())
    }
}

/// Text is kept as its UTF-8 bytes.
impl Record for String {
    fn to_bytes(&self) -> Result<Vec<u8>, Unfit> {
        Ok(self.as_bytes().to_vec())
    }

    fn from_bytes(bytes: &[u8]) -> Result<Self, Unfit> {
        // The error's own words name a position and never the bytes.
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(Unfit::new)
    }
}

/// How many times a change is tried before it fails as contended.
///
/// Each try is a read and a write. It is never zero: a change that is not
/// tried once is not a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Attempts(NonZeroU32);

impl Attempts {
    /// Three tries: one, and two more for the writers that came first.
    pub const DEFAULT: Self = Self(NonZeroU32::MIN.saturating_add(2));

    /// `tries` tries, unless it is zero.
    #[must_use]
    pub const fn new(tries: u32) -> Option<Self> {
        match NonZeroU32::new(tries) {
            Some(tries) => Some(Self(tries)),
            None => None,
        }
    }

    /// The number of tries.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0.get()
    }
}

impl Default for Attempts {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl fmt::Display for Attempts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// What a record becomes, as [`Records::update`] is told and as it answers.
///
/// The record is not shown by `Debug`: the application may keep a credential
/// in it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Change<R> {
    /// The record is this one, whatever it was.
    Keep(R),
    /// There is no record.
    Remove,
    /// The record stays as it was read, and nothing is written.
    Leave,
}

impl<R> fmt::Debug for Change<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Keep(_) => f.write_str("Keep(..)"),
            Self::Remove => f.write_str("Remove"),
            Self::Leave => f.write_str("Leave"),
        }
    }
}

/// The records under a prefix, as [`Records::all`] answers them.
///
/// A record that cannot be read does not hide the others: one line written
/// by an older program would otherwise empty every listing. Its key is kept
/// in [`unreadable`](Self::unreadable), for the caller to report.
#[derive(Clone, PartialEq, Eq)]
pub struct Listed<R> {
    /// Each record that was read, with its key, in no order.
    pub records: Vec<(Vec<String>, R)>,
    /// The key of each value that is not a record of the type.
    pub unreadable: Vec<Vec<String>>,
}

/// Only the counts are shown. A key is no safer to print than a record: a
/// session is kept under its own token as often as not.
impl<R> fmt::Debug for Listed<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Listed")
            .field("records", &self.records.len())
            .field("unreadable", &self.unreadable.len())
            .finish()
    }
}

/// What one try does to the key.
enum Step {
    Leave,
    Remove,
    Write(Vec<u8>),
}

/// A write the store did not answer: what the key was to hold, `None` for a
/// removal, the versionstamp it was made at, `None` where the key held
/// nothing, and how the store failed.
struct Unsettled {
    sent: Option<Vec<u8>>,
    at: Option<Versionstamp>,
    failed: StoreError,
}

/// Typed records over a [`Kv`], each change made at the versionstamp it read.
#[derive(Debug, Clone)]
pub struct Records<K> {
    kv: K,
    attempts: Attempts,
}

impl<K: Kv> Records<K> {
    /// Records kept in `kv`, each change tried [`Attempts::DEFAULT`] times.
    #[must_use]
    pub const fn new(kv: K) -> Self {
        Self {
            kv,
            attempts: Attempts::DEFAULT,
        }
    }

    /// The same records, each change tried `attempts` times.
    #[must_use]
    pub fn trying(mut self, attempts: Attempts) -> Self {
        self.attempts = attempts;
        self
    }

    /// The store the records are kept in.
    #[must_use]
    pub const fn kv(&self) -> &K {
        &self.kv
    }

    /// The record at `key`, where there is one.
    ///
    /// # Errors
    ///
    /// When the store fails, or holds there what is not a record of the
    /// type.
    pub async fn get<R: Record>(&self, key: &[String]) -> Result<Option<R>, RecordError> {
        let held = self.kv.get(key).await?;
        held.map(|held| R::from_bytes(&held.value))
            .transpose()
            .map_err(RecordError::Unreadable)
    }

    /// Every record under `prefix`, as [`Kv::list`] finds them.
    ///
    /// # Errors
    ///
    /// When the store fails. A value that is not a record of the type is
    /// not an error here: its key is in [`Listed::unreadable`].
    pub async fn all<R: Record>(&self, prefix: &[String]) -> Result<Listed<R>, RecordError> {
        let mut listed = Listed {
            records: Vec::new(),
            unreadable: Vec::new(),
        };
        for pair in self.kv.list(prefix).await? {
            match R::from_bytes(&pair.value) {
                Ok(record) => listed.records.push((pair.key, record)),
                Err(_) => listed.unreadable.push(pair.key),
            }
        }
        Ok(listed)
    }

    /// Makes `key` hold `record`, whatever it held.
    ///
    /// # Errors
    ///
    /// When the record cannot be written as bytes, the store fails, or
    /// every try lost to another writer.
    pub async fn keep<R: Record>(&self, key: &[String], record: &R) -> Result<(), RecordError> {
        let bytes = record.to_bytes().map_err(RecordError::Unwritable)?;
        self.settle(key, |_| Ok(Step::Write(bytes.clone())))
            .await
            .map(|_| ())
    }

    /// Makes `key` hold `record` where it holds nothing, and answers whether
    /// it did: a record that is there already stays as it is.
    ///
    /// # Errors
    ///
    /// When the record cannot be written as bytes, the store fails, or
    /// every try lost to another writer.
    pub async fn add<R: Record>(&self, key: &[String], record: &R) -> Result<bool, RecordError> {
        let bytes = record.to_bytes().map_err(RecordError::Unwritable)?;
        self.settle(key, |held| {
            Ok(match held {
                Some(_) => Step::Leave,
                None => Step::Write(bytes.clone()),
            })
        })
        .await
    }

    /// Removes what `key` holds, and answers whether there was anything.
    ///
    /// What is removed is not read as a record, so a value no program can
    /// read any more can still be cleared away.
    ///
    /// # Errors
    ///
    /// When the store fails, or every try lost to another writer.
    pub async fn remove(&self, key: &[String]) -> Result<bool, RecordError> {
        self.settle(key, |_| Ok(Step::Remove)).await
    }

    /// Changes the record at `key` to what `change` makes of it, and answers
    /// the change that was made.
    ///
    /// `change` is handed the record as it was read, or `None`, and what it
    /// answers is written only if nobody wrote in between. Where somebody
    /// did, the record is read again and `change` is asked again, so it may
    /// run more than once and must answer from what it is handed alone.
    ///
    /// # Errors
    ///
    /// When the store fails, what it holds is not a record of the type, the
    /// new record cannot be written as bytes, or every try lost to another
    /// writer.
    pub async fn update<R: Record>(
        &self,
        key: &[String],
        mut change: impl FnMut(Option<R>) -> Change<R>,
    ) -> Result<Change<R>, RecordError> {
        let mut made = Change::Leave;
        self.settle(key, |held| {
            let held = held
                .map(R::from_bytes)
                .transpose()
                .map_err(RecordError::Unreadable)?;
            made = change(held);
            Ok(match &made {
                Change::Keep(record) => {
                    Step::Write(record.to_bytes().map_err(RecordError::Unwritable)?)
                }
                Change::Remove => Step::Remove,
                Change::Leave => Step::Leave,
            })
        })
        .await?;
        Ok(made)
    }

    /// Reads `key`, asks `step` what to do with what it holds, and does it
    /// at the versionstamp that was read, starting over where another writer
    /// came first. Answers whether the key was written or cleared.
    ///
    /// A write the store did not answer may have been kept all the same. It
    /// is settled by reading the key back: where it holds what was sent the
    /// write is done, and `step` is not asked again, so a change that landed
    /// is never made twice. Where the key cannot be read back either, the
    /// write's own failure is the answer, because it is the one that says
    /// the value may have been kept.
    ///
    /// Where the key reads back unchanged, the write is made again, and
    /// where that one loses to another writer, the first write's failure is
    /// the answer too. The read saw no other writer, so what came first may
    /// be the first write itself, landing late or read back stale, and
    /// asking `step` again would make its change a second time.
    async fn settle(
        &self,
        key: &[String],
        mut step: impl FnMut(Option<&[u8]>) -> Result<Step, RecordError>,
    ) -> Result<bool, RecordError> {
        let mut unsettled: Option<Unsettled> = None;
        for _ in 0..self.attempts.get() {
            let before = unsettled.take();
            let (held, again) = match (self.kv.get(key).await, before) {
                (Ok(held), Some(write)) if write.landed(held.as_ref()) => return Ok(true),
                (Ok(held), before) => {
                    // This try makes the write before again where the key
                    // is as it was when that one was made.
                    let again = before.filter(|write| write.unchanged(held.as_ref()));
                    (held, again)
                }
                (Err(_), Some(write)) => return Err(write.failed.into()),
                (Err(failed), None) => return Err(failed.into()),
            };
            let (value, versionstamp) = match held {
                Some(held) => (Some(held.value), Some(held.versionstamp)),
                None => (None, None),
            };
            let at = versionstamp.clone();
            let (sent, wrote) = match (step(value.as_deref())?, versionstamp) {
                (Step::Leave, _) | (Step::Remove, None) => return Ok(false),
                (Step::Remove, Some(versionstamp)) => {
                    (None, self.kv.delete_if(key, versionstamp).await)
                }
                (Step::Write(bytes), versionstamp) => {
                    let wrote = self.kv.set_if(key, bytes.clone(), versionstamp).await;
                    (Some(bytes), wrote.map(|written| written.is_some()))
                }
            };
            match (wrote, again) {
                (Ok(true), _) => return Ok(true),
                // The write before may be what came first.
                (Ok(false), Some(before)) => return Err(before.failed.into()),
                // Another writer came first: read what it wrote.
                (Ok(false), None) => {}
                (Err(failed), _) if failed.failed() == FailedKind::Unavailable => {
                    unsettled = Some(Unsettled { sent, at, failed });
                }
                // The store answered, and will answer the same again.
                (Err(failed), _) => return Err(failed.into()),
            }
        }
        Err(unsettled.map_or(
            RecordError::Contended {
                attempts: self.attempts,
            },
            |write| write.failed.into(),
        ))
    }
}

impl Unsettled {
    /// Whether `held`, what the key holds since, is what was sent.
    fn landed(&self, held: Option<&Stamped>) -> bool {
        held.map(|held| &held.value) == self.sent.as_ref()
    }

    /// Whether `held` is what the key held when the write was made.
    fn unchanged(&self, held: Option<&Stamped>) -> bool {
        held.map(|held| &held.versionstamp) == self.at.as_ref()
    }
}
