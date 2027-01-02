//! A token bucket: how fast requests may come, as a plain value a store can
//! hold.

use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use serde::de::value::MapAccessDeserializer;
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use crate::breaker::{MOST_INSTANT_MS, instant_ms};

/// How fast requests may go: `burst` at once, and one more each `every`.
///
/// A bucket and not a fixed gap between requests, because a caller that
/// has been quiet for a while has used none of its share, and may spend a
/// little of it at once without asking more over time than one request
/// each `every`.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_backoff::Rate;
///
/// // Five at once after a quiet spell, and one a second after that.
/// let rate = Rate::every(Duration::from_secs(1)).burst(5);
/// assert_eq!(rate.burst, 5);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Rate {
    /// How long the bucket takes to gain one request back. None at all
    /// paces nothing.
    pub every: Duration,
    /// How many requests the bucket holds when it is full. A burst of none
    /// is taken as one: a bucket that holds nothing would let nothing
    /// through, and a budget of no requests is how to say that.
    pub burst: u32,
}

impl Rate {
    /// No pace at all.
    pub const UNPACED: Self = Self::every(Duration::ZERO);

    /// One request each `every`, and never two at once.
    #[must_use]
    pub const fn every(every: Duration) -> Self {
        Self { every, burst: 1 }
    }

    /// The same rate, with a bucket that holds `burst` requests.
    #[must_use]
    pub const fn burst(self, burst: u32) -> Self {
        Self { burst, ..self }
    }

    /// How far ahead of its turn a request may go: the bucket's worth of
    /// requests beyond the one that goes.
    #[must_use]
    pub const fn ahead(self) -> Duration {
        self.every.saturating_mul(self.burst.saturating_sub(1))
    }

    /// How many requests the bucket holds, a burst of none being one.
    const fn held(self) -> u32 {
        if self.burst == 0 { 1 } else { self.burst }
    }

    /// The interval in whole milliseconds, rounded up, so a bucket never
    /// lets through more than the rate says: one shorter than a millisecond,
    /// but not none, is a millisecond.
    fn every_ms(self) -> u64 {
        u64::try_from(self.every.as_nanos().div_ceil(1_000_000)).unwrap_or(u64::MAX)
    }
}

/// A token bucket kept as one instant: when it is full again.
///
/// A bucket that let a request through at `now` is full again at `now`
/// plus `every`, and one that let `n` through at once is full `n` of
/// `every` later; a request is let through while that instant is no more
/// than the bucket's worth of `every` ahead of the time it comes. So the
/// whole bucket is that one instant, in whole milliseconds since 1970,
/// which needs no refilling and is the same in every language: kept as
/// `{ "full_at_ms" }`, it is shared by processes that keep their buckets
/// in one store. One that was never written is full.
///
/// It reads no clock: each call is handed the time. Processes whose clocks
/// differ judge one bucket by each of their own, so one whose clock is
/// behind finds it fuller than it is by the difference, and one whose
/// clock is ahead finds it emptier. A request is never let through at a
/// rate faster than the bucket's from one clock alone.
///
/// A bucket shared through a store is changed by reading it,
/// [`take`](Self::take)ing from it and writing it back only where the store
/// still holds what was read, so two processes that both read the last
/// request in it do not both let one through.
///
/// ```
/// use std::time::Duration;
///
/// use jiff::{SignedDuration, Timestamp};
/// use lunarlight_backoff::{Bucket, Rate};
///
/// let rate = Rate::every(Duration::from_secs(1)).burst(2);
/// let now = Timestamp::from_second(1_800_000_000).unwrap();
/// let mut bucket = Bucket::FULL;
/// assert!(bucket.take(rate, now, 1).admitted());
/// let last = bucket.take(rate, now, 1);
/// assert_eq!(last.remaining(), 0);
/// let refused = bucket.take(rate, now, 1);
/// assert_eq!(refused.wait(), Some(Duration::from_secs(1)));
/// let later = now + SignedDuration::from_secs(1);
/// assert!(bucket.take(rate, later, 1).admitted());
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "Object", into = "Kept")]
pub struct Bucket {
    /// When it is full again, in milliseconds since 1970.
    full_at: u64,
}

impl Bucket {
    /// A bucket that has let nothing through: full.
    pub const FULL: Self = Self { full_at: 0 };

    /// When it is full again, where it is not full before `now`. An
    /// instant past the latest a timestamp holds, at the end of the year
    /// 9999, is the last whole millisecond one holds;
    /// [`full_at_ms`](Self::full_at_ms) says it exactly.
    #[must_use]
    pub fn full_at(&self) -> Timestamp {
        crate::breaker::at_ms(self.full_at)
    }

    /// When it is full again, in milliseconds since 1970, as it is kept:
    /// exact up to [`MOST_INSTANT_MS`], past the
    /// latest year a timestamp holds, as every language reads it.
    #[must_use]
    pub const fn full_at_ms(&self) -> u64 {
        self.full_at
    }

    /// Takes `cost` requests from it at `now`, as `rate` says, where it
    /// holds them, and says what came of it. A bucket that does not hold
    /// them is left as it was: what it refused is not counted.
    ///
    /// A cost of more than the bucket holds when full is never let
    /// through. A rate that paces nothing lets everything through and
    /// leaves the bucket as it was.
    pub fn take(&mut self, rate: Rate, now: Timestamp, cost: u32) -> Taken {
        let taken = self.peek(rate, now, cost);
        if taken.admitted {
            self.full_at = taken.full_at;
        }
        taken
    }

    /// What [`take`](Self::take) would answer at `now`, leaving the bucket
    /// as it is.
    #[must_use]
    pub fn peek(&self, rate: Rate, now: Timestamp, cost: u32) -> Taken {
        let every = rate.every_ms();
        let held = rate.held();
        let now = instant_ms(now);
        if every == 0 {
            return Taken {
                admitted: true,
                remaining: held,
                wait: Some(Duration::ZERO),
                full_in: Duration::ZERO,
                full_at: self.full_at,
            };
        }
        // The whole bucket, as how far its full instant may be ahead of now,
        // in 128 bits: an interval near the latest instant times a burst of
        // thousands is past 64 of them, and every language counts it
        // exactly. A u64 times a u32 is short of 2^96, so nothing saturates.
        let whole = u128::from(every).saturating_mul(u128::from(held));
        let start = self.full_at.max(now);
        let next = start
            .saturating_add(every.saturating_mul(u64::from(cost)))
            .min(MOST_INSTANT_MS);
        let ahead = next.saturating_sub(now);
        if cost <= held && u128::from(ahead) <= whole {
            return Taken {
                admitted: true,
                remaining: requests(whole.saturating_sub(u128::from(ahead)), every),
                wait: Some(Duration::ZERO),
                full_in: Duration::from_millis(ahead),
                full_at: next,
            };
        }
        let behind = start.saturating_sub(now);
        let left = whole.saturating_sub(u128::from(behind));
        // A bucket past 64 bits is never short of how far ahead it would be.
        let wait = ahead.saturating_sub(u64::try_from(whole).unwrap_or(u64::MAX));
        Taken {
            admitted: false,
            remaining: requests(left, every),
            wait: (cost <= held).then(|| Duration::from_millis(wait)),
            full_in: Duration::from_millis(behind),
            full_at: self.full_at,
        }
    }

    /// Takes the next turn from it at `now`, as `rate` says, whether it
    /// holds a request or not, and says how long the request waits for that
    /// turn: none where the bucket held one, and otherwise until it does.
    ///
    /// It never refuses. A caller that sends every request it is handed,
    /// each at its turn, as `pace` does, takes them this way: each request
    /// is given the turn after the one before it when it arrives, so they
    /// go in the order they came, and the rate is never passed. A rate
    /// that paces nothing gives every request its turn at once and leaves
    /// the bucket as it was.
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use jiff::Timestamp;
    /// use lunarlight_backoff::{Bucket, Rate};
    ///
    /// let rate = Rate::every(Duration::from_secs(1)).burst(2);
    /// let now = Timestamp::from_second(1_800_000_000).unwrap();
    /// let mut bucket = Bucket::FULL;
    /// assert_eq!(bucket.turn(rate, now), Duration::ZERO);
    /// assert_eq!(bucket.turn(rate, now), Duration::ZERO);
    /// assert_eq!(bucket.turn(rate, now), Duration::from_secs(1));
    /// assert_eq!(bucket.turn(rate, now), Duration::from_secs(2));
    /// ```
    pub fn turn(&mut self, rate: Rate, now: Timestamp) -> Duration {
        let every = rate.every_ms();
        if every == 0 {
            return Duration::ZERO;
        }
        let now = instant_ms(now);
        // As in `peek`: the whole bucket in 128 bits, which nothing passes.
        let whole = u128::from(every).saturating_mul(u128::from(rate.held()));
        let next = self
            .full_at
            .max(now)
            .saturating_add(every)
            .min(MOST_INSTANT_MS);
        self.full_at = next;
        let ahead = u128::from(next.saturating_sub(now));
        // A wait is no more than `ahead`, which is a u64.
        let wait = u64::try_from(ahead.saturating_sub(whole)).unwrap_or(u64::MAX);
        Duration::from_millis(wait)
    }

    /// Gives `cost` requests back, as `rate` counts them: requests it let
    /// through that were never served, because a limit after it refused
    /// them. A bucket is never fuller than full.
    pub fn give_back(&mut self, rate: Rate, cost: u32) {
        let back = rate.every_ms().saturating_mul(u64::from(cost));
        self.full_at = self.full_at.saturating_sub(back);
    }
}

/// How many whole requests `ms` of a bucket hold, at one each `every`
/// milliseconds, which is never zero here: never more than the bucket
/// holds, so never past 32 bits.
fn requests(ms: u128, every: u64) -> u32 {
    let requests = ms.checked_div(u128::from(every)).unwrap_or(0);
    u32::try_from(requests).unwrap_or(u32::MAX)
}

/// What taking from a [`Bucket`] came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Taken {
    admitted: bool,
    remaining: u32,
    wait: Option<Duration>,
    full_in: Duration,
    /// When the bucket is full again after it.
    full_at: u64,
}

impl Taken {
    /// Whether the requests were let through.
    #[must_use]
    pub const fn admitted(&self) -> bool {
        self.admitted
    }

    /// How many requests of a cost of one the bucket still holds after it.
    #[must_use]
    pub const fn remaining(&self) -> u32 {
        self.remaining
    }

    /// How long until the bucket holds as many as were asked: none where
    /// they were let through, and `None` where it never will, because they
    /// are more than it holds when full. A caller that refused a request
    /// says this in its `Retry-After`.
    #[must_use]
    pub const fn wait(&self) -> Option<Duration> {
        self.wait
    }

    /// How long until the bucket is full again, after what was let
    /// through: what a caller says in its rate limit's reset.
    #[must_use]
    pub const fn full_in(&self) -> Duration {
        self.full_in
    }
}

/// A bucket as it is kept: the instant it is full again, in milliseconds
/// since 1970.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    full_at_ms: u64,
}

impl From<Bucket> for Kept {
    fn from(bucket: Bucket) -> Self {
        Self {
            full_at_ms: bucket.full_at,
        }
    }
}

/// A kept bucket read from an object alone, as a kept breaker is, so that
/// no language reads one from an array that another refuses.
struct Object(Kept);

impl<'de> Deserialize<'de> for Object {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(Members).map(Object)
    }
}

/// What reads a kept bucket's members, and nothing else.
struct Members;

impl<'de> Visitor<'de> for Members {
    type Value = Kept;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a bucket as it is kept, an object")
    }

    fn visit_map<A: MapAccess<'de>>(self, members: A) -> Result<Kept, A::Error> {
        Kept::deserialize(MapAccessDeserializer::new(members))
    }
}

impl TryFrom<Object> for Bucket {
    type Error = Later;

    fn try_from(Object(kept): Object) -> Result<Self, Later> {
        if kept.full_at_ms > MOST_INSTANT_MS {
            return Err(Later(kept.full_at_ms));
        }
        Ok(Self {
            full_at: kept.full_at_ms,
        })
    }
}

/// An instant later than a bucket holds, read from a kept one.
#[derive(Debug)]
struct Later(u64);

impl fmt::Display for Later {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} milliseconds since 1970 is later than a bucket holds, {MOST_INSTANT_MS}",
            self.0
        )
    }
}

#[cfg(test)]
mod tests;
