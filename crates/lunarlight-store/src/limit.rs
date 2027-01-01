//! Limits on requests coming in, kept in a key-value store.
//!
//! A service that answers anyone holds each caller to a rate: so many
//! requests at once and one more each interval, by its address, its
//! account or its key. Where the service runs as many isolates that share
//! no memory, the count has to be where they all read it. Each limit is
//! either a token bucket of `lunarlight-backoff`'s or a fixed [`Window`] per
//! subject, kept at one key of a [`Kv`] and changed only through its
//! conditional write, so of the isolates that take its last request at once
//! one is let through.
//!
//! A store whose reads lag behind its writes lets no more through, so it does
//! not ask for a [`Current`](crate::Current) one: a request is let through by
//! a write alone, and one made at an old versionstamp is refused and tried
//! again. At worst a request is refused that the limit had room for, or is not
//! counted, as [`RecordError::Contended`] says, while every read of its count is
//! old. Whoever lets such a request go has no limit for as long.
//!
//! A window also keeps whether it refused a request yet, and marks the
//! first refusal through the same conditional write, so of the isolates
//! refused at once one is told it was the first: a caller that logs a
//! refusal logs one a window, not one a request.
//!
//! Limits are chained: a request is held to each in turn, by the subject
//! each is about, and goes only where every one of them lets it. One
//! refused gives back what the limits before it took, so a request that
//! is refused costs nothing.
//!
//! A count the store did not answer may have been kept, which nothing in the
//! store tells, so it errs on the side of the limit: a request is counted
//! again, twice at most for each limit, and one that is given back is given
//! back once or not at all.
//!
//! The time is the [`Clock`]'s of whoever asks. Isolates whose clocks
//! differ judge one bucket each by their own, so an isolate whose clock is
//! behind finds a bucket emptier by the difference, and one whose clock is
//! ahead finds it fuller; none lets requests through faster than the rate
//! by its own clock alone. A window written by an isolate whose clock is
//! ahead is judged as that isolate's window by one whose clock is behind,
//! so it too errs on the side of the limit.

use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_backoff::{Bucket, Rate};
use lunarlight_clock::Clock;
use lunarlight_json::strict::{self, Mark};

use crate::kv::Kv;
use crate::records::{Attempts, Change, Record, RecordError, Records, Unfit};

mod window;

use window::Judging;
pub use window::{Counted, Starts, Tally, Window};

/// A bucket is kept as the JSON every language keeps it as,
/// `{ "full_at_ms" }`, so an isolate in another language shares it.
impl Record for Bucket {
    fn to_bytes(&self) -> Result<Vec<u8>, Unfit> {
        serde_json::to_vec(self).map_err(|_| Unfit::new(UNKEPT))
    }

    fn from_bytes(bytes: &[u8]) -> Result<Self, Unfit> {
        // Read by `json`'s reader of a stranger's text, as another program
        // may have kept it, within as many bytes as were kept: of two
        // members with one name `serde_json` keeps the later and other
        // readers the first, and isolates in two languages would judge one
        // subject by two buckets. The parser's own words may quote what it
        // read, which may be what another program keeps at the key; they
        // are not passed on.
        let unkept = || Unfit::new(UNKEPT);
        let text = std::str::from_utf8(bytes).map_err(|_| unkept())?;
        let within = lunarlight_json::Limits::new().bytes(bytes.len());
        strict::unique(text, within, Mark::Refused).map_err(|_| unkept())
    }
}

/// Why bytes are not a bucket, in words that quote none of them.
const UNKEPT: &str = "not a bucket as it is kept, an object of its full_at_ms alone";

/// How a [`Limit`] holds each subject: to a rate, or to a window.
///
/// A [`Rate`] or a [`Window`] each converts into one, so a limit is named
/// with either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// A token bucket: so many at once, and one more each interval. A
    /// caller that was quiet may spend its share at once.
    Bucket(Rate),
    /// A fixed window: so many in each window, counted from none again at
    /// each window's start, its first refusal said.
    Window(Window),
}

impl From<Rate> for Mode {
    fn from(rate: Rate) -> Self {
        Self::Bucket(rate)
    }
}

impl From<Window> for Mode {
    fn from(window: Window) -> Self {
        Self::Window(window)
    }
}

/// One limit: a [`Rate`] or a [`Window`] each subject is held to, under a
/// name of its own.
///
/// The name is the part of each of its keys after the limiter's prefix, so
/// two limits of one limiter never share a key, and a limit renamed starts
/// every subject afresh. A limit whose mode changes under the same name
/// finds what the other mode kept there, which it cannot read: it is
/// renamed with it.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_store::{Limit, Mode, Rate, Window};
///
/// let per_address = Limit::new("per-address", Rate::every(Duration::from_millis(100)).burst(20));
/// assert_eq!(per_address.name(), "per-address");
/// let sign_in = Limit::new("sign-in", Window::of(Duration::from_secs(60)).holds(5));
/// assert!(matches!(sign_in.mode(), Mode::Window(_)));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Limit {
    name: String,
    mode: Mode,
}

impl Limit {
    /// The limit `name`, holding each subject to `mode`: a [`Rate`] or a
    /// [`Window`].
    #[must_use]
    pub fn new(name: impl Into<String>, mode: impl Into<Mode>) -> Self {
        Self {
            name: name.into(),
            mode: mode.into(),
        }
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// How it holds each subject.
    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.mode
    }
}

/// What holding a request to one limit came to, whatever its mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Judged {
    admitted: bool,
    remaining: u32,
    wait: Option<Duration>,
    full_in: Duration,
}

impl From<lunarlight_backoff::Taken> for Judged {
    fn from(taken: lunarlight_backoff::Taken) -> Self {
        Self {
            admitted: taken.admitted(),
            remaining: taken.remaining(),
            wait: taken.wait(),
            full_in: taken.full_in(),
        }
    }
}

/// What a limit took from a subject, so that it can be given back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Took {
    /// From a bucket of this rate, which gives back to whatever it holds.
    Bucket(Rate),
    /// From the window that started at this instant, in milliseconds
    /// since 1970, which gives back to that window alone.
    Window(u64),
}

/// What holding a request to a chain of limits came to.
///
/// It names the limit that decided by its place in the chain it was
/// asked of: where the request went, the one with the fewest requests left
/// after it, the first of those that tie; where it was refused, the one
/// that refused it with the longest wait, the first of those that tie, one
/// that never lets it through being the longest. A caller writes its rate
/// limit's fields and its `Retry-After` from it, and logs a refusal where
/// it is the [`first`](Self::first) of its window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Verdict {
    admitted: bool,
    limit: Option<usize>,
    remaining: u32,
    wait: Option<Duration>,
    full_in: Duration,
    first: bool,
}

impl Verdict {
    /// The verdict of no limits at all: the request goes.
    const NONE: Self = Self {
        admitted: true,
        limit: None,
        remaining: u32::MAX,
        wait: Some(Duration::ZERO),
        full_in: Duration::ZERO,
        first: false,
    };

    /// The verdict `judged` says, decided by the limit at `place`.
    const fn of(place: usize, judged: Judged) -> Self {
        Self {
            admitted: judged.admitted,
            limit: Some(place),
            remaining: judged.remaining,
            wait: judged.wait,
            full_in: judged.full_in,
            first: false,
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

    /// How long until that limit holds all it holds for its subject again:
    /// until its bucket is full, or its window, where it counted any, ends.
    #[must_use]
    pub const fn full_in(&self) -> Duration {
        self.full_in
    }

    /// Whether this is a refusal, by a [`Window`], that is the first that
    /// window refused its subject: of the isolates refused in it at once,
    /// one is told so. A caller that logs refusals logs this one and not
    /// the rest of its window.
    ///
    /// A request that went is never the first refusal, and nor is one a
    /// bucket refused, which has no window. A window whose mark the store
    /// failed is not told it was the first, and the next refusal in it is,
    /// so a window is logged once where its store answers again. Where the
    /// store did not answer the mark and may have kept it, the refusal is told
    /// so, as nobody else may be: another may be told so too.
    #[must_use]
    pub const fn first(&self) -> bool {
        self.first
    }
}

/// Limits on requests coming in, each subject's bucket or window kept at a
/// key of a [`Kv`] under a prefix, and the time read from a [`Clock`].
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_store::{Limit, Limiter, Rate};
/// use lunarlight_testkit::{FakeKv, StoppedClock, answered};
///
/// let (kv, clock) = (FakeKv::default(), StoppedClock::default());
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
///
/// A window counts from none again at each window's start, and says which
/// refusal is the first of its window:
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_store::{Limit, Limiter, Window};
/// use lunarlight_testkit::{FakeKv, StoppedClock, answered};
///
/// let (kv, clock) = (FakeKv::default(), StoppedClock::default());
/// let limiter = Limiter::new(&kv, &clock, vec!["limits".to_owned()]);
/// let sign_in = Limit::new("sign-in", Window::of(Duration::from_secs(60)).holds(2));
/// let chain = [(&sign_in, "account-7")];
///
/// assert!(answered(limiter.admit(&chain, 1)).unwrap().unwrap().admitted());
/// assert!(answered(limiter.admit(&chain, 1)).unwrap().unwrap().admitted());
/// let refused = answered(limiter.admit(&chain, 1)).unwrap().unwrap();
/// assert!(!refused.admitted() && refused.first());
/// assert_eq!(refused.wait(), Some(Duration::from_secs(60)));
/// let again = answered(limiter.admit(&chain, 1)).unwrap().unwrap();
/// assert!(!again.admitted() && !again.first());
/// clock.advance(Duration::from_secs(60));
/// assert!(answered(limiter.admit(&chain, 1)).unwrap().unwrap().admitted());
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
    /// Limits whose buckets and windows are kept in `kv` under `prefix`,
    /// judged by the time `clock` answers, each change tried
    /// [`Attempts::DEFAULT`] times.
    #[must_use]
    pub const fn new(kv: K, clock: C, prefix: Vec<String>) -> Self {
        Self {
            records: Records::new(kv),
            clock,
            prefix,
        }
    }

    /// The same limits, each change tried `attempts` times where another
    /// isolate changed the bucket or window first.
    #[must_use]
    pub fn trying(mut self, attempts: Attempts) -> Self {
        self.records = self.records.trying(attempts);
        self
    }

    /// The key of `limit`'s bucket or window for `subject`.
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
    /// on the side of the limit. Where the limit the verdict names is a
    /// window, its refusal is marked, and the verdict says whether it was
    /// the window's first.
    ///
    /// # Errors
    ///
    /// When the store fails, or holds at a key what is not that limit's
    /// bucket or window, or one kept changing under every try: what the
    /// limits before it took is given back, as for a refusal.
    pub async fn admit(&self, chain: &[(&Limit, &str)], cost: u32) -> Result<Verdict, RecordError> {
        let now = self.clock.now();
        let mut verdict = Verdict::NONE;
        let mut took = Vec::with_capacity(chain.len());
        for (place, (limit, subject)) in chain.iter().enumerate() {
            let (judged, taken) = match self.take(limit, subject, now, cost).await {
                Ok(taken) => taken,
                Err(failed) => {
                    self.give_back(chain, &took, cost).await;
                    return Err(failed);
                }
            };
            if !judged.admitted {
                // The refusal that names the verdict, with the limit and
                // the subject its mark is made at.
                let mut refused = (place, judged, *limit, *subject);
                let rest = chain.get(place.saturating_add(1)..).unwrap_or_default();
                for (after, (limit, subject)) in (place.saturating_add(1)..).zip(rest) {
                    // A limit the store cannot read now does not undo the
                    // refusal: it is passed over.
                    let Ok(peeked) = self.peek(limit, subject, now, cost).await else {
                        continue;
                    };
                    if !peeked.admitted && longer(peeked.wait, refused.1.wait) {
                        refused = (after, peeked, *limit, *subject);
                    }
                }
                self.give_back(chain, &took, cost).await;
                let (named, judged, limit, subject) = refused;
                let mut refused = Verdict::of(named, judged);
                refused.first = self.mark(limit, subject, now, cost).await;
                return Ok(refused);
            }
            took.push(taken);
            if verdict.limit.is_none() || judged.remaining < verdict.remaining {
                verdict = Verdict::of(place, judged);
            }
        }
        Ok(verdict)
    }

    /// Takes `cost` from `limit`'s bucket or window for `subject` at `now`,
    /// writing it back only where nobody wrote it in between, and says what
    /// it took from.
    ///
    /// Where the store did not answer and may have counted it, it is taken
    /// once more: counted twice, a request costs its subject one, and counted
    /// by neither, it is let through past the limit.
    async fn take(
        &self,
        limit: &Limit,
        subject: &str,
        now: Timestamp,
        cost: u32,
    ) -> Result<(Judged, Took), RecordError> {
        match self.take_once(limit, subject, now, cost).await {
            Err(RecordError::Unsettled(_)) => self.take_once(limit, subject, now, cost).await,
            taken => taken,
        }
    }

    /// As [`take`](Self::take), taken once or not at all.
    async fn take_once(
        &self,
        limit: &Limit,
        subject: &str,
        now: Timestamp,
        cost: u32,
    ) -> Result<(Judged, Took), RecordError> {
        let key = self.key(limit, subject);
        match limit.mode {
            Mode::Bucket(rate) => {
                // What a bucket never written answers, which each try
                // replaces with what the bucket it read answers.
                let mut answer = Bucket::FULL.peek(rate, now, cost);
                self.records
                    .update::<Bucket>(&key, |held| {
                        let before = held.unwrap_or(Bucket::FULL);
                        let mut bucket = before;
                        answer = bucket.take(rate, now, cost);
                        if bucket == before {
                            Change::Leave
                        } else {
                            Change::Keep(bucket)
                        }
                    })
                    .await?;
                Ok((answer.into(), Took::Bucket(rate)))
            }
            Mode::Window(window) => {
                // What a window never written answers, which each try
                // replaces with what the window it read answers.
                let mut answer = window::judge(None, window, now, cost);
                self.records
                    .update::<Tally>(&key, |held| {
                        answer = window::judge(held, window, now, cost);
                        if answer.after == answer.before {
                            Change::Leave
                        } else {
                            Change::Keep(answer.after)
                        }
                    })
                    .await?;
                Ok((answer.judged, Took::Window(answer.before.start)))
            }
        }
    }

    /// What taking `cost` from `limit`'s bucket or window for `subject` at
    /// `now` would come to.
    async fn peek(
        &self,
        limit: &Limit,
        subject: &str,
        now: Timestamp,
        cost: u32,
    ) -> Result<Judged, RecordError> {
        let key = self.key(limit, subject);
        Ok(match limit.mode {
            Mode::Bucket(rate) => {
                let held: Option<Bucket> = self.records.get(&key).await?;
                held.unwrap_or(Bucket::FULL).peek(rate, now, cost).into()
            }
            Mode::Window(window) => {
                let held: Option<Tally> = self.records.get(&key).await?;
                window::judge(held, window, now, cost).judged
            }
        })
    }

    /// Marks the refusal of a request of `cost` at `now` in `limit`'s
    /// window for `subject`, and answers whether it was the first: a
    /// window that refused none yet, and refuses it still, is marked, and
    /// the isolate whose mark is written is the one told so. A bucket
    /// marks nothing and is never told so.
    ///
    /// A mark the store fails is left undone, and the refusal is not said
    /// to be the first, so the next refusal of the window is. One it may have
    /// kept without an answer is, as the next may find it there.
    async fn mark(&self, limit: &Limit, subject: &str, now: Timestamp, cost: u32) -> bool {
        let Mode::Window(window) = limit.mode else {
            return false;
        };
        let mut first = false;
        let marked = self
            .records
            .update::<Tally>(&self.key(limit, subject), |held| {
                let Judging { judged, before, .. } = window::judge(held, window, now, cost);
                first = !judged.admitted && !before.refused;
                if first {
                    Change::Keep(Tally {
                        refused: true,
                        ..before
                    })
                } else {
                    Change::Leave
                }
            })
            .await;
        first && matches!(marked, Ok(_) | Err(RecordError::Unsettled(_)))
    }

    /// Gives `cost` back to each limit of `chain` that `took` says took
    /// from, in its order: they let a request through that a later one
    /// refused.
    async fn give_back(&self, chain: &[(&Limit, &str)], took: &[Took], cost: u32) {
        for ((limit, subject), took) in chain.iter().zip(took) {
            let key = self.key(limit, subject);
            let given = match *took {
                Took::Bucket(rate) => self
                    .records
                    .update::<Bucket>(&key, |held| match held {
                        Some(mut bucket) => {
                            bucket.give_back(rate, cost);
                            Change::Keep(bucket)
                        }
                        None => Change::Leave,
                    })
                    .await
                    .map(drop),
                Took::Window(start) => self
                    .records
                    .update::<Tally>(&key, |held| {
                        match held.and_then(|held| window::give_back(held, start, cost)) {
                            Some(tally) => Change::Keep(tally),
                            None => Change::Leave,
                        }
                    })
                    .await
                    .map(drop),
            };
            // Left undone, or not known to be done, the limit counts a
            // request that did not go.
            drop(given);
        }
    }

    /// Removes each of `limit`'s buckets that is full by now, or each of
    /// its windows that ended by now, and answers how many it removed.
    ///
    /// A full bucket, or a window that ended, holds what no new one holds,
    /// so it is kept for nothing: a store holds a value until it is
    /// deleted, and a subject seen once would hold a key for ever. One is
    /// removed only where it is still full, or still of a window that
    /// ended, when it is removed, so a request let through in between keeps
    /// its count. A value under the limit that is not its bucket or window
    /// is left where it is.
    ///
    /// # Errors
    ///
    /// When the store fails or does not answer a removal, which the next sweep
    /// finds made or makes, or a bucket or window kept changing under every
    /// try.
    pub async fn sweep(&self, limit: &Limit) -> Result<u64, RecordError> {
        let mut under = self.prefix.clone();
        under.push(limit.name.clone());
        let now = self.clock.now();
        match limit.mode {
            Mode::Bucket(_) => {
                self.sweep_where::<Bucket>(&under, |bucket| bucket.full_at() <= now)
                    .await
            }
            Mode::Window(window) => {
                self.sweep_where::<Tally>(&under, |tally| tally.ended(window, now))
                    .await
            }
        }
    }

    /// Removes `limit`'s bucket or window for `subject` where it is kept for
    /// nothing by now, as [`sweep`](Self::sweep) does, and answers whether it
    /// did: for a caller that reads the keys of its store a page at a time,
    /// where a limit has more subjects than are read at once.
    ///
    /// # Errors
    ///
    /// When the store fails or does not answer the removal, what is kept at
    /// the key is not that limit's bucket or window, or it kept changing under
    /// every try.
    pub async fn sweep_subject(&self, limit: &Limit, subject: &str) -> Result<bool, RecordError> {
        let (key, now) = (self.key(limit, subject), self.clock.now());
        match limit.mode {
            Mode::Bucket(_) => {
                self.sweep_key::<Bucket>(&key, |bucket| bucket.full_at() <= now)
                    .await
            }
            Mode::Window(window) => {
                self.sweep_key::<Tally>(&key, |tally| tally.ended(window, now))
                    .await
            }
        }
    }

    /// Removes each record of type `R` under `under` that `done` says is
    /// kept for nothing, where it still is as it is removed.
    async fn sweep_where<R: Record + Copy>(
        &self,
        under: &[String],
        done: impl Fn(R) -> bool,
    ) -> Result<u64, RecordError> {
        let listed = self.records.all::<R>(under).await?;
        let mut removed = 0_u64;
        for (key, record) in listed.records {
            if done(record) && self.sweep_key::<R>(&key, &done).await? {
                removed = removed.saturating_add(1);
            }
        }
        Ok(removed)
    }

    /// Removes the record of type `R` at `key` where `done` says it is kept
    /// for nothing, and answers whether it did.
    async fn sweep_key<R: Record + Copy>(
        &self,
        key: &[String],
        done: impl Fn(R) -> bool,
    ) -> Result<bool, RecordError> {
        let change = self
            .records
            .update::<R>(key, |held| match held {
                Some(record) if done(record) => Change::Remove,
                _ => Change::Leave,
            })
            .await?;
        Ok(matches!(change, Change::Remove))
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
