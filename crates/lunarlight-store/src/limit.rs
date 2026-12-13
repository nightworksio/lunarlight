//! Limits on requests coming in, kept in a key-value store.
//!
//! A service that answers anyone holds each caller to a rate: so many
//! requests at once and one more each interval, by its address, its
//! account or its key. Where the service runs as many isolates that share
//! no memory, the count has to be where they all read it. Each limit is a
//! token bucket of `lunarlight-backoff`'s per subject, kept at one key of a
//! [`Kv`] and changed only through its conditional write, so of the
//! isolates that take its last request at once one is let through.
//!
//! Limits are chained: a request is held to each in turn, by the subject
//! each is about, and goes only where every one of them lets it. One
//! refused gives back what the limits before it took, so a request that
//! is refused costs nothing.
//!
//! The time is the [`Clock`]'s of whoever asks. Isolates whose clocks
//! differ judge one bucket each by their own, so an isolate whose clock is
//! behind finds a bucket emptier by the difference, and one whose clock is
//! ahead finds it fuller; none lets requests through faster than the rate
//! by its own clock alone.

use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_backoff::{Bucket, Rate, Taken};
use lunarlight_clock::Clock;

use crate::kv::Kv;
use crate::records::{Attempts, Change, Record, RecordError, Records, Unfit};

/// A bucket is kept as the JSON every language keeps it as,
/// `{ "full_at_ms" }`, so an isolate in another language shares it.
impl Record for Bucket {
    fn to_bytes(&self) -> Result<Vec<u8>, Unfit> {
        serde_json::to_vec(self).map_err(|_| Unfit::new(UNKEPT))
    }

    fn from_bytes(bytes: &[u8]) -> Result<Self, Unfit> {
        // The parser's own words may quote what it read, which may be what
        // another program keeps at the key; they are not passed on.
        serde_json::from_slice(bytes).map_err(|_| Unfit::new(UNKEPT))
    }
}

/// Why bytes are not a bucket, in words that quote none of them.
const UNKEPT: &str = "not a bucket as it is kept, an object of its full_at_ms alone";

/// One limit: a [`Rate`] each subject is held to, under a name of its own.
///
/// The name is the part of each of its keys after the limiter's prefix, so
/// two limits of one limiter never share a bucket, and a limit renamed
/// starts every subject full.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_store::{Limit, Rate};
///
/// let per_address = Limit::new("per-address", Rate::every(Duration::from_millis(100)).burst(20));
/// assert_eq!(per_address.name(), "per-address");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Limit {
    name: String,
    rate: Rate,
}

impl Limit {
    /// The limit `name`, holding each subject to `rate`.
    #[must_use]
    pub fn new(name: impl Into<String>, rate: Rate) -> Self {
        Self {
            name: name.into(),
            rate,
        }
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The rate it holds each subject to.
    #[must_use]
    pub const fn rate(&self) -> Rate {
        self.rate
    }
}

/// What holding a request to a chain of limits came to.
///
/// It names the limit that decided by its place in the chain it was
/// asked of: where the request went, the one with the fewest requests left
/// after it, the first of those that tie; where it was refused, the one
/// that refused it with the longest wait, the first of those that tie, one
/// that never lets it through being the longest. A caller writes its rate
/// limit's fields and its `Retry-After` from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Verdict {
    admitted: bool,
    limit: Option<usize>,
    remaining: u32,
    wait: Option<Duration>,
    full_in: Duration,
}

impl Verdict {
    /// The verdict of no limits at all: the request goes.
    const NONE: Self = Self {
        admitted: true,
        limit: None,
        remaining: u32::MAX,
        wait: Some(Duration::ZERO),
        full_in: Duration::ZERO,
    };

    /// The verdict `taken` says, decided by the limit at `place`.
    const fn of(place: usize, taken: Taken) -> Self {
        Self {
            admitted: taken.admitted(),
            limit: Some(place),
            remaining: taken.remaining(),
            wait: taken.wait(),
            full_in: taken.full_in(),
        }
    }

    /// Whether the request may go.
    #[must_use]
    pub const fn admitted(&self) -> bool {
        self.admitted
    }

    /// The place in the chain of the limit that decided, the first being
    /// 0: none where the chain was empty.
    #[must_use]
    pub const fn limit(&self) -> Option<usize> {
        self.limit
    }

    /// How many requests of a cost of one that limit holds for its subject
    /// after this one.
    #[must_use]
    pub const fn remaining(&self) -> u32 {
        self.remaining
    }

    /// How long until the request would go, where it was refused: none
    /// where it went, and `None` where it never will, because it costs more
    /// than that limit holds when full.
    #[must_use]
    pub const fn wait(&self) -> Option<Duration> {
        self.wait
    }

    /// How long until that limit's bucket for its subject is full again.
    #[must_use]
    pub const fn full_in(&self) -> Duration {
        self.full_in
    }
}

/// Limits on requests coming in, each subject's bucket kept at a key of a
/// [`Kv`] under a prefix, and the time read from a [`Clock`].
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_store::{Limit, Limiter, Rate};
/// use lunarlight_testkit::{FakeClock, FakeKv, answered};
///
/// let (kv, clock) = (FakeKv::default(), FakeClock::default());
/// let limiter = Limiter::new(&kv, &clock, vec!["limits".to_owned()]);
/// let per_address = Limit::new("per-address", Rate::every(Duration::from_secs(1)).burst(2));
/// let everyone = Limit::new("everyone", Rate::every(Duration::from_millis(10)).burst(100));
/// let chain = [(&per_address, "192.0.2.7"), (&everyone, "")];
///
/// let first = answered(limiter.admit(&chain, 1)).unwrap().unwrap();
/// assert!(first.admitted());
/// assert_eq!(first.limit(), Some(0));
/// assert_eq!(first.remaining(), 1);
/// assert!(answered(limiter.admit(&chain, 1)).unwrap().unwrap().admitted());
/// let refused = answered(limiter.admit(&chain, 1)).unwrap().unwrap();
/// assert!(!refused.admitted());
/// assert_eq!(refused.wait(), Some(Duration::from_secs(1)));
/// ```
pub struct Limiter<K, C> {
    records: Records<K>,
    clock: C,
    prefix: Vec<String>,
}

/// Neither the store nor the clock is shown, and nor is the prefix, which
/// may name the service.
impl<K, C> fmt::Debug for Limiter<K, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Limiter").finish_non_exhaustive()
    }
}

impl<K: Kv, C: Clock> Limiter<K, C> {
    /// Limits whose buckets are kept in `kv` under `prefix`, judged by the
    /// time `clock` answers, each change tried [`Attempts::DEFAULT`] times.
    #[must_use]
    pub const fn new(kv: K, clock: C, prefix: Vec<String>) -> Self {
        Self {
            records: Records::new(kv),
            clock,
            prefix,
        }
    }

    /// The same limits, each change tried `attempts` times where another
    /// isolate changed the bucket first.
    #[must_use]
    pub fn trying(mut self, attempts: Attempts) -> Self {
        self.records = self.records.trying(attempts);
        self
    }

    /// The key of `limit`'s bucket for `subject`.
    fn key(&self, limit: &Limit, subject: &str) -> Vec<String> {
        let mut key = self.prefix.clone();
        key.push(limit.name.clone());
        key.push(subject.to_owned());
        key
    }

    /// Holds a request that costs `cost` to each limit of `chain` in turn,
    /// each by the subject beside it, and answers whether it goes.
    ///
    /// A limit that refuses it ends the chain: the limits after it are read
    /// and not taken from, so the wait is the longest of all that refuse,
    /// one the store cannot read being passed over, and what the limits
    /// before it took is given back. A giving back the store fails is left
    /// undone, so those limits count a request that did not go, which errs
    /// on the side of the limit.
    ///
    /// # Errors
    ///
    /// When the store fails, or holds at a key what is not a bucket, or a
    /// bucket kept changing under every try: what the limits before it
    /// took is given back, as for a refusal.
    pub async fn admit(&self, chain: &[(&Limit, &str)], cost: u32) -> Result<Verdict, RecordError> {
        let now = self.clock.now();
        let mut verdict = Verdict::NONE;
        for (place, (limit, subject)) in chain.iter().enumerate() {
            let taken = match self.take(limit, subject, now, cost).await {
                Ok(taken) => taken,
                Err(failed) => {
                    self.give_back(chain.get(..place).unwrap_or_default(), cost)
                        .await;
                    return Err(failed);
                }
            };
            if !taken.admitted() {
                let mut refused = Verdict::of(place, taken);
                let rest = chain.get(place.saturating_add(1)..).unwrap_or_default();
                for (after, (limit, subject)) in (place.saturating_add(1)..).zip(rest) {
                    // A limit the store cannot read now does not undo the
                    // refusal: it is passed over.
                    let Ok(peeked) = self.peek(limit, subject, now, cost).await else {
                        continue;
                    };
                    if !peeked.admitted() && longer(peeked.wait(), refused.wait) {
                        refused = Verdict::of(after, peeked);
                    }
                }
                self.give_back(chain.get(..place).unwrap_or_default(), cost)
                    .await;
                return Ok(refused);
            }
            if verdict.limit.is_none() || taken.remaining() < verdict.remaining {
                verdict = Verdict::of(place, taken);
            }
        }
        Ok(verdict)
    }

    /// Takes `cost` from `limit`'s bucket for `subject` at `now`, writing it
    /// back only where nobody wrote it in between.
    async fn take(
        &self,
        limit: &Limit,
        subject: &str,
        now: Timestamp,
        cost: u32,
    ) -> Result<Taken, RecordError> {
        // What a bucket never written answers, which each try replaces with
        // what the bucket it read answers.
        let mut answer = Bucket::FULL.peek(limit.rate, now, cost);
        self.records
            .update::<Bucket>(&self.key(limit, subject), |held| {
                let before = held.unwrap_or(Bucket::FULL);
                let mut bucket = before;
                answer = bucket.take(limit.rate, now, cost);
                if bucket == before {
                    Change::Leave
                } else {
                    Change::Keep(bucket)
                }
            })
            .await?;
        Ok(answer)
    }

    /// What taking `cost` from `limit`'s bucket for `subject` at `now`
    /// would come to.
    async fn peek(
        &self,
        limit: &Limit,
        subject: &str,
        now: Timestamp,
        cost: u32,
    ) -> Result<Taken, RecordError> {
        let held: Option<Bucket> = self.records.get(&self.key(limit, subject)).await?;
        Ok(held.unwrap_or(Bucket::FULL).peek(limit.rate, now, cost))
    }

    /// Gives `cost` back to each limit of `taken`, which let a request
    /// through that a later one refused.
    async fn give_back(&self, taken: &[(&Limit, &str)], cost: u32) {
        for (limit, subject) in taken {
            let given = self
                .records
                .update::<Bucket>(&self.key(limit, subject), |held| match held {
                    Some(mut bucket) => {
                        bucket.give_back(limit.rate, cost);
                        Change::Keep(bucket)
                    }
                    None => Change::Leave,
                })
                .await;
            // Left undone, the limit counts a request that did not go.
            drop(given);
        }
    }

    /// Removes each of `limit`'s buckets that is full by now, and answers
    /// how many it removed.
    ///
    /// A full bucket holds what no bucket holds, so it is kept for nothing:
    /// a store holds a value until it is deleted, and a subject seen once
    /// would hold a key for ever. A bucket is removed only where it is
    /// still full when it is removed, so a request let through in between
    /// keeps its count. A value under the limit that is not a bucket is
    /// left where it is.
    ///
    /// # Errors
    ///
    /// When the store fails, or a bucket kept changing under every try.
    pub async fn sweep(&self, limit: &Limit) -> Result<u64, RecordError> {
        let mut under = self.prefix.clone();
        under.push(limit.name.clone());
        let now = self.clock.now();
        let listed = self.records.all::<Bucket>(&under).await?;
        let mut removed = 0_u64;
        for (key, bucket) in listed.records {
            if bucket.full_at() > now {
                continue;
            }
            let change = self
                .records
                .update::<Bucket>(&key, |held| match held {
                    Some(bucket) if bucket.full_at() <= now => Change::Remove,
                    _ => Change::Leave,
                })
                .await?;
            if matches!(change, Change::Remove) {
                removed = removed.saturating_add(1);
            }
        }
        Ok(removed)
    }
}

/// Whether a wait of `wait` is longer than `than`, where `None` is a wait
/// that never ends.
fn longer(wait: Option<Duration>, than: Option<Duration>) -> bool {
    match (wait, than) {
        (_, None) => false,
        (None, Some(_)) => true,
        (Some(wait), Some(than)) => wait > than,
    }
}

#[cfg(test)]
mod tests;
