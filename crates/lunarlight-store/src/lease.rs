//! A lock held for a while, kept in a key-value store.
//!
//! Some work must be done by one runner at a time: a migration, a sweep of
//! old records, a scheduled job that several copies of a program each start.
//! A lock in the store says which runner is doing it. A runner that stops
//! half way never releases its lock, so a lock is a lease: it holds until a
//! time it names, and once that time has passed another runner takes it
//! over. A runner whose work outlasts the lease renews it before it ends.
//!
//! The lease is one value at one key, written only through the store's
//! conditional write, so of the runners that ask at the same time one
//! holds it, and a lease past its time is taken over only while it is the
//! one that was found past its time: a holder that renewed it in between
//! keeps it.
//!
//! Each runner judges a lease's time by its own [`Clock`]. Runners whose
//! clocks differ by more than a little take a lease over that early or
//! late, so the lifetime is chosen well beyond both the work between two
//! renewals and the difference between the clocks.

use std::fmt;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;

use crate::error::StoreError;
use crate::kv::{Kv, Versionstamp};

/// The first line of every lease's value, which tells a lease from anything
/// else kept at its key, and its version from a later one.
const MARK: &str = "lunarlight-lease 1";

/// A lease kept at one key of a store: what takes it, renews it and
/// releases it.
pub struct Lease<K, C> {
    kv: K,
    clock: C,
    key: Vec<String>,
    lifetime: SignedDuration,
}

/// Neither the store nor the clock is shown, and nor is the key, which may
/// name what it guards.
impl<K, C> fmt::Debug for Lease<K, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lease")
            .field("lifetime", &self.lifetime)
            .finish_non_exhaustive()
    }
}

/// A lease that is held: by whom, until when, and the versionstamp it was
/// written at, which renewing and releasing it are conditional on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    holder: String,
    until: Timestamp,
    versionstamp: Versionstamp,
}

impl Held {
    /// Who holds it.
    #[must_use]
    pub fn holder(&self) -> &str {
        &self.holder
    }

    /// The instant it holds until, by the clock of whoever took it.
    #[must_use]
    pub const fn until(&self) -> Timestamp {
        self.until
    }
}

/// What asking for a lease came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Taken {
    /// It is held by the one who asked.
    Held(Held),
    /// Another holds it, until the instant it names. A runner that tries
    /// again waits that long.
    Busy {
        /// Who holds it.
        holder: String,
        /// Until when, by their clock.
        until: Timestamp,
    },
    /// Another runner took it in the moment between reading it and writing
    /// it. A runner that tries again finds it busy, or free again.
    Lost,
    /// Its key holds a value that is not a lease, which is never taken over:
    /// something other than a lease keeps its value at that key.
    Foreign,
}

/// Why a lease cannot be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoLifetime;

impl NoLifetime {
    /// The word for this refusal, `no_lifetime`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "no_lifetime"
    }
}

impl fmt::Display for NoLifetime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "a lease holds for more than no time, and for less than a lifetime a clock can count",
        )
    }
}

impl std::error::Error for NoLifetime {}

/// The value a lease is kept as: the mark, the instant it holds until and
/// who holds it, each on a line of its own.
fn written(holder: &str, until: Timestamp) -> Vec<u8> {
    format!("{MARK}\n{until}\n{holder}").into_bytes()
}

/// The holder and the instant `value` names, or `None` where it is not a
/// lease.
fn read(value: &[u8]) -> Option<(String, Timestamp)> {
    let text = std::str::from_utf8(value).ok()?;
    let rest = text.strip_prefix(MARK)?.strip_prefix('\n')?;
    let (until, holder) = rest.split_once('\n')?;
    Some((holder.to_owned(), until.parse().ok()?))
}

impl<K: Kv, C: Clock> Lease<K, C> {
    /// The lease kept at `key` of `kv`, taken for `lifetime` at a time by
    /// the instant `clock` answers.
    ///
    /// # Errors
    ///
    /// [`NoLifetime`] where `lifetime` is zero, or longer than a timestamp
    /// can be moved by.
    pub fn new(kv: K, clock: C, key: Vec<String>, lifetime: Duration) -> Result<Self, NoLifetime> {
        let lifetime = SignedDuration::try_from(lifetime).map_err(|_| NoLifetime)?;
        if lifetime.is_zero() {
            return Err(NoLifetime);
        }
        Ok(Self {
            kv,
            clock,
            key,
            lifetime,
        })
    }

    /// How long a lease holds once it is taken or renewed.
    #[must_use]
    pub fn lifetime(&self) -> Duration {
        self.lifetime.unsigned_abs()
    }

    /// The instant a lease taken now holds until.
    fn until(&self) -> Result<Timestamp, StoreError> {
        self.clock.now().checked_add(self.lifetime).map_err(|_| {
            StoreError::refused("a lease's end is past the last instant a clock counts")
        })
    }

    /// Takes the lease for `holder`: where there is none, where the one
    /// there is past its time, and where `holder` holds it already, which
    /// renews it.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says, and where the lease
    /// would end past the last instant a clock counts.
    pub async fn take(&self, holder: &str) -> Result<Taken, StoreError> {
        let found = self.kv.get(&self.key).await?;
        let expected = match found {
            None => None,
            Some(stamped) => {
                let Some((held_by, until)) = read(&stamped.value) else {
                    return Ok(Taken::Foreign);
                };
                if held_by != holder && until > self.clock.now() {
                    return Ok(Taken::Busy {
                        holder: held_by,
                        until,
                    });
                }
                Some(stamped.versionstamp)
            }
        };
        let until = self.until()?;
        let written = self
            .kv
            .set_if(&self.key, written(holder, until), expected)
            .await?;
        Ok(written.map_or(Taken::Lost, |versionstamp| {
            Taken::Held(Held {
                holder: holder.to_owned(),
                until,
                versionstamp,
            })
        }))
    }

    /// `held` renewed for another lifetime from now, or `None` where it is no
    /// longer held as it was: taken over, or released. A lease past its time
    /// that nobody took over is renewed.
    ///
    /// # Errors
    ///
    /// As [`take`](Self::take).
    pub async fn renew(&self, held: &Held) -> Result<Option<Held>, StoreError> {
        let until = self.until()?;
        let value = written(&held.holder, until);
        let expected = Some(held.versionstamp.clone());
        let written = self.kv.set_if(&self.key, value, expected).await?;
        Ok(written.map(|versionstamp| Held {
            holder: held.holder.clone(),
            until,
            versionstamp,
        }))
    }

    /// Lets `held` go, so the next runner takes it at once. Answers whether
    /// it was still held as it was: `false` where it was taken over, and
    /// then nothing is deleted.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says.
    pub async fn release(&self, held: Held) -> Result<bool, StoreError> {
        self.kv.delete_if(&self.key, held.versionstamp).await
    }
}

#[cfg(test)]
mod tests;
