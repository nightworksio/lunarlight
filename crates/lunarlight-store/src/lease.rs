//! A lease for work that outlives a process, kept in a key-value store.
//!
//! Some work must be done by one runner at a time: a migration, a sweep of
//! old records, a scheduled job that several copies of a program each start,
//! the steps of a piece of work that survives a restart. A lock in the store
//! says which runner is doing it. A runner that stops half way never releases
//! its lock, so a lock is a lease: it holds until a time it names, and once
//! that time has passed another runner takes it over. A runner whose work
//! outlasts the lease renews it before it ends.
//!
//! The lease is one value at one key, written only through the store's
//! conditional write, so of the runners that ask at the same time one
//! holds it, and a lease past its time is taken over only while it is the
//! one that was found past its time: a holder that renewed it in between
//! keeps it.
//!
//! The rules for a holder:
//!
//! - It renews its lease while its work goes on, each time while more of
//!   the lifetime is left than a renewal may take to be answered, and keeps
//!   the [`Held`] each renewal answers.
//! - It stops where a renewal is answered `None`, and where it reaches the
//!   lease's [`until`](Held::until) by its own clock without a renewal: the
//!   work may be another's by then. So a step it keeps is kept while its
//!   lease still holds by its clock, after a renewal that was answered.
//! - It releases the lease once the work is done, or handed back.
//!
//! A store whose reads lag behind its writes does it no harm, so it does not
//! ask for a [`Current`](crate::Current) one: a runner that read an old value
//! writes at an old versionstamp, and the store refuses that. At worst it is
//! told that a lease is busy or lost which is free. What the lease guards is
//! another matter: a holder that takes up another's work reads what that one
//! wrote, and over a store that lags may not find it. Keep that in a store that
//! is.
//!
//! And for the runner that takes up work whose lease lapsed: a lease taken
//! over counts the lapse, so [`Held::lapses`] says how many holders in a row
//! stopped without releasing it, none where the work starts afresh. Work
//! taken up after a lapse goes on from what it kept, and not from its start;
//! work that has lapsed as often as it may is set aside by the runner that
//! holds it, which records so and releases the lease, so that work that
//! stops every runner that takes it does not stop them all for ever.
//! [`Leases`] keeps the leases of one kind of work under one prefix, and
//! finds those that lapsed for a runner that looks for work to take up.
//!
//! Each runner judges a lease's time by its own [`Clock`]. Runners whose
//! clocks differ by more than a little take a lease over that early or
//! late, so the lifetime is chosen well beyond both the work between two
//! renewals and the difference between the clocks.

use std::fmt;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;
use lunarlight_secret::REDACTED;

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

/// A lease that is held: by whom, until when, after how many lapses, and
/// the versionstamp it was written at, which renewing and releasing it are
/// conditional on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    holder: String,
    until: Timestamp,
    lapses: u32,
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

    /// How many holders in a row let the lease lapse before it was held as
    /// it is: none where it was free when it was taken, and one more each
    /// time a lease past its time is taken over. A renewal keeps it, and a
    /// release ends the count.
    #[must_use]
    pub const fn lapses(&self) -> u32 {
        self.lapses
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

/// What a lease's value says: who holds it, until when, and after how many
/// lapses.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Kept {
    holder: String,
    until: Timestamp,
    lapses: u32,
}

/// The value a lease is kept as: the mark, the instant it holds until, how
/// many lapses came before it and who holds it, each on a line of its own.
/// The holder is last, so a holder whose name holds a line feed is read
/// back whole.
fn written(kept: &Kept) -> Vec<u8> {
    let Kept {
        holder,
        until,
        lapses,
    } = kept;
    format!("{MARK}\n{until}\n{lapses}\n{holder}").into_bytes()
}

/// What `value` says, or `None` where it is not a lease.
fn read(value: &[u8]) -> Option<Kept> {
    let text = std::str::from_utf8(value).ok()?;
    let rest = text.strip_prefix(MARK)?.strip_prefix('\n')?;
    let (until, rest) = rest.split_once('\n')?;
    let (lapses, holder) = rest.split_once('\n')?;
    Some(Kept {
        holder: holder.to_owned(),
        until: until.parse().ok()?,
        lapses: lapses.parse().ok()?,
    })
}

/// `lifetime` as a timestamp is moved by it.
fn lifetime(lifetime: Duration) -> Result<SignedDuration, NoLifetime> {
    let lifetime = SignedDuration::try_from(lifetime).map_err(|_| NoLifetime)?;
    if lifetime.is_zero() {
        return Err(NoLifetime);
    }
    Ok(lifetime)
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
        Ok(Self {
            kv,
            clock,
            key,
            lifetime: self::lifetime(lifetime)?,
        })
    }

    /// How long a lease holds once it is taken or renewed.
    #[must_use]
    pub fn lifetime(&self) -> Duration {
        self.lifetime.unsigned_abs()
    }

    /// The instant a lease taken at `now` holds until.
    fn until(&self, now: Timestamp) -> Result<Timestamp, StoreError> {
        now.checked_add(self.lifetime).map_err(|_| {
            StoreError::refused("a lease's end is past the last instant a clock counts")
        })
    }

    /// Takes the lease for `holder`: where there is none, where the one
    /// there is past its time, and where `holder` holds it already, which
    /// renews it. A lease past its time is taken up with its lapse counted,
    /// whoever held it.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says, and where the lease
    /// would end past the last instant a clock counts.
    pub async fn take(&self, holder: &str) -> Result<Taken, StoreError> {
        let found = self.kv.get(&self.key).await?;
        let now = self.clock.now();
        let (expected, lapses) = match found {
            None => (None, 0),
            Some(stamped) => {
                let Some(kept) = read(&stamped.value) else {
                    return Ok(Taken::Foreign);
                };
                let lapses = if kept.until > now {
                    if kept.holder != holder {
                        return Ok(Taken::Busy {
                            holder: kept.holder,
                            until: kept.until,
                        });
                    }
                    kept.lapses
                } else {
                    kept.lapses.saturating_add(1)
                };
                (Some(stamped.versionstamp), lapses)
            }
        };
        let kept = Kept {
            holder: holder.to_owned(),
            until: self.until(now)?,
            lapses,
        };
        let written = self.kv.set_if(&self.key, written(&kept), expected).await?;
        Ok(written.map_or(Taken::Lost, |versionstamp| {
            Taken::Held(Held {
                holder: kept.holder,
                until: kept.until,
                lapses: kept.lapses,
                versionstamp,
            })
        }))
    }

    /// `held` renewed for another lifetime from now, or `None` where it is
    /// not held as it was: taken over, or released. A lease past its time
    /// that nobody took over is renewed, and keeps its count of lapses.
    ///
    /// # Errors
    ///
    /// As [`take`](Self::take).
    pub async fn renew(&self, held: &Held) -> Result<Option<Held>, StoreError> {
        let kept = Kept {
            holder: held.holder.clone(),
            until: self.until(self.clock.now())?,
            lapses: held.lapses,
        };
        let expected = Some(held.versionstamp.clone());
        let written = self.kv.set_if(&self.key, written(&kept), expected).await?;
        Ok(written.map(|versionstamp| Held {
            holder: kept.holder,
            until: kept.until,
            lapses: kept.lapses,
            versionstamp,
        }))
    }

    /// Lets `held` go, so the next runner takes it at once, and ends its
    /// count of lapses. Answers whether it was still held as it was: `false`
    /// where it was taken over, and then nothing is deleted.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says.
    pub async fn release(&self, held: Held) -> Result<bool, StoreError> {
        self.kv.delete_if(&self.key, held.versionstamp).await
    }
}

/// The leases of one kind of work, each at a key of the prefix and the
/// work's name: what gives each piece of work its [`Lease`], and finds those
/// whose lease lapsed.
///
/// It clones where its store and its clock do: each clone gives the same
/// leases, as they are kept in the store and read by the clock.
#[derive(Clone)]
pub struct Leases<K, C> {
    kv: K,
    clock: C,
    prefix: Vec<String>,
    lifetime: SignedDuration,
}

/// Neither the store nor the clock is shown, and nor is the prefix, which
/// may name the work.
impl<K, C> fmt::Debug for Leases<K, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Leases")
            .field("lifetime", &self.lifetime)
            .finish_non_exhaustive()
    }
}

/// A lease past its time that nobody took over: the work it guards, whose
/// runner stopped.
#[derive(Clone, PartialEq, Eq)]
pub struct Lapsed {
    work: String,
    holder: String,
    until: Timestamp,
    lapses: u32,
}

/// The work is not shown, as a lease's key is not: its name may say what
/// it guards.
impl fmt::Debug for Lapsed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lapsed")
            .field("work", &format_args!("{REDACTED}"))
            .field("holder", &self.holder)
            .field("until", &self.until)
            .field("lapses", &self.lapses)
            .finish()
    }
}

impl Lapsed {
    /// The name of the work, which [`Leases::lease`] takes.
    #[must_use]
    pub fn work(&self) -> &str {
        &self.work
    }

    /// Who held it last.
    #[must_use]
    pub fn holder(&self) -> &str {
        &self.holder
    }

    /// The instant it held until, by the clock of whoever took it.
    #[must_use]
    pub const fn until(&self) -> Timestamp {
        self.until
    }

    /// How many holders in a row let it lapse, this last one among them:
    /// what [`Held::lapses`] says of it once it is taken up.
    #[must_use]
    pub const fn lapses(&self) -> u32 {
        self.lapses
    }
}

impl<K: Kv, C: Clock> Leases<K, C> {
    /// The leases kept under `prefix` of `kv`, each taken for `lifetime` at
    /// a time by the instant `clock` answers.
    ///
    /// # Errors
    ///
    /// [`NoLifetime`] where `lifetime` is zero, or longer than a timestamp
    /// can be moved by.
    pub fn new(
        kv: K,
        clock: C,
        prefix: Vec<String>,
        lifetime: Duration,
    ) -> Result<Self, NoLifetime> {
        Ok(Self {
            kv,
            clock,
            prefix,
            lifetime: self::lifetime(lifetime)?,
        })
    }

    /// The lease of the work `work`, at the prefix and `work`.
    #[must_use]
    pub fn lease(&self, work: &str) -> Lease<&K, &C> {
        let mut key = self.prefix.clone();
        key.push(work.to_owned());
        Lease {
            kv: &self.kv,
            clock: &self.clock,
            key,
            lifetime: self.lifetime,
        }
    }

    /// Every lease of this work that is past its time, in no order. A value
    /// under the prefix that is not a lease, or not at a key of the prefix
    /// and one name, is not this work's, and is passed over.
    ///
    /// A runner that takes one up asks for its [`lease`](Self::lease) as any
    /// runner does, and may find it taken by another in the meantime.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says.
    pub async fn lapsed(&self) -> Result<Vec<Lapsed>, StoreError> {
        let listed = self.kv.list(&self.prefix).await?;
        let now = self.clock.now();
        Ok(listed
            .into_iter()
            .filter_map(|pair| {
                let [work] = pair.key.get(self.prefix.len()..)? else {
                    return None;
                };
                let kept = read(&pair.value)?;
                (kept.until <= now).then(|| Lapsed {
                    work: work.clone(),
                    holder: kept.holder,
                    until: kept.until,
                    lapses: kept.lapses.saturating_add(1),
                })
            })
            .collect())
    }
}

#[cfg(test)]
mod tests;
