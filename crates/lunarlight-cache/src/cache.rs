//! The cache: a value looked for, worked out where there is none, and kept.

mod sweep;
mod turn;

use std::fmt;
use std::future::Future;

use lunarlight_clock::{Clock, Timer, later};
use lunarlight_lock::Keyed;
use lunarlight_rand::{Random, draw};
use lunarlight_store::{Attempts, Kv, Record, StoreError, Versionstamp};

use crate::entry::{Entry, Until, forgotten, read, written};
use crate::key::Key;
use crate::limits::Limits;
use crate::served::{How, Kept, Look, Refreshed, Served};
use turn::Turn;

/// The part of a cache its entries are in.
const ENTRY: &str = "entry";

/// Values kept for a time under a prefix of a store, each worked out once
/// however many ask for it.
///
/// It takes the store, the time, the waits and the draws as ports, so it
/// names no host. A process has one and lends it to every reader, since the
/// readers of one process wait for each other through it.
///
/// One that several requests of a Cloudflare Worker share is waited for inside
/// `apart` of `lunarlight-apart`: the runtime ends a request that waits for
/// another alone, and never drops what one it cut still held.
///
/// Every method that answers a value says how it came by it, and none fails
/// for the store's sake, as the [crate](crate) says.
pub struct Cache<K, C, T, R> {
    kv: K,
    clock: C,
    timer: T,
    random: R,
    prefix: Vec<String>,
    limits: Limits,
    /// What this cache takes a lease as, or nothing where the host had no
    /// randomness to tell it from another: it then waits for no other
    /// process, and none waits for it.
    holder: Option<String>,
    /// The turns of this process, by the key of the entry.
    turns: Keyed<Vec<String>>,
}

/// Shows its bounds, and neither the store nor the prefix.
impl<K, C, T, R> fmt::Debug for Cache<K, C, T, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cache")
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

/// What the store holds at the key of an entry, read as a value of its type.
struct Found<V> {
    /// The versionstamp a write in its place is conditional on, `None` where
    /// the key holds nothing, or why the store did not say.
    at: Result<Option<Versionstamp>, StoreError>,
    /// The value, where there is one that can be read.
    value: Option<(Until, V)>,
}

/// What was found, by whether it may be served now.
enum Judged<V> {
    /// It is fresh.
    Fresh(V),
    /// It is stale, and may be served while it is worked out again.
    Stale(V, Found<V>),
    /// There is none, or one that may be served only where working it out
    /// fails.
    Gone(Found<V>),
}

/// What a reader is to do.
enum Step<'a, V> {
    /// Serve this value, which is fresh.
    Fresh(V),
    /// Serve this value, which is stale and worked out by somebody else.
    Stale(V),
    /// Work the value out, holding the turn to where there is one, with what
    /// was found in its place.
    Work(Box<Found<V>>, Option<Turn<'a>>),
}

impl<K: Kv, C: Clock, T: Timer, R: Random> Cache<K, C, T, R> {
    /// The cache kept under `prefix` of `kv`, by the time `clock` tells, that
    /// waits with `timer` and draws from `random`, within its own
    /// [`Limits`].
    ///
    /// A cache has a prefix of its own, which nothing else is kept under.
    pub fn new(kv: K, clock: C, timer: T, random: R, prefix: Vec<String>) -> Self {
        let mut drawn = [0; 16];
        let named = random.fill(&mut drawn).ok();
        Self {
            holder: named.map(|()| format!("{:032x}", u128::from_be_bytes(drawn))),
            kv,
            clock,
            timer,
            random,
            prefix,
            limits: Limits::new(),
            turns: Keyed::new(),
        }
    }

    /// The same cache, within `limits`.
    #[must_use]
    pub fn within(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The bounds it keeps to.
    #[must_use]
    pub const fn limits(&self) -> Limits {
        self.limits
    }

    /// The value at `key`: the one that is kept, or the one `work` works out,
    /// which is then kept.
    ///
    /// `work` is called at most once, and not at all where a kept value may
    /// be served. Of the readers that ask at once one calls it, and the rest
    /// wait for what it answers, or are served the stale value where the
    /// [`Lifetimes`](crate::Lifetimes) say so. A wait is given up on by
    /// dropping it, and work that is dropped keeps nothing.
    ///
    /// A value is fresh from when it was worked out, and not from when that
    /// began.
    ///
    /// # Errors
    ///
    /// The error of `work`, where there is no stale value to serve in its
    /// place.
    pub async fn get<V, E, F, W>(&self, key: &Key<V>, work: F) -> Result<Served<V, E>, E>
    where
        V: Record + Clone,
        F: FnOnce() -> W,
        W: Future<Output = Result<V, E>>,
    {
        let (found, turn) = match self.step(key).await {
            Step::Fresh(value) => return Ok(Served::new(value, How::Fresh)),
            Step::Stale(value) => return Ok(Served::new(value, How::Stale)),
            Step::Work(found, turn) => (found, turn),
        };
        let answer = match work().await {
            Ok(value) => {
                let kept = self.keep(key, &value, found.at).await;
                Ok(Served::new(value, How::Worked(kept)))
            }
            Err(error) => {
                let now = self.clock.now();
                match found.value {
                    Some((until, value)) if now < until.again.max(until.error) => {
                        Ok(Served::new(value, How::InPlaceOf(error)))
                    }
                    _ => Err(error),
                }
            }
        };
        self.over(key, turn).await;
        answer
    }

    /// What is kept at `key`, with nothing worked out: for a host that
    /// answers first and works after, which serves a [`Look::Stale`] and
    /// then calls [`refresh`](Self::refresh).
    pub async fn look<V: Record + Clone>(&self, key: &Key<V>) -> Look<V> {
        match self.judged(self.find(&self.at(key)).await) {
            Judged::Fresh(value) => Look::Fresh(value),
            Judged::Stale(value, _) => Look::Stale(value),
            Judged::Gone(_) => Look::Miss,
        }
    }

    /// Works the value at `key` out again and keeps it, where it is not
    /// fresh and nobody else does. It waits for nobody: a value somebody
    /// else works out needs it from nobody here.
    ///
    /// # Errors
    ///
    /// The error of `work`. The value that is kept is left as it was.
    pub async fn refresh<V, E, F, W>(&self, key: &Key<V>, work: F) -> Result<Refreshed, E>
    where
        V: Record + Clone,
        F: FnOnce() -> W,
        W: Future<Output = Result<V, E>>,
    {
        let found = match self.judged(self.find(&self.at(key)).await) {
            Judged::Fresh(_) => return Ok(Refreshed::Fresh),
            Judged::Stale(_, found) | Judged::Gone(found) => found,
        };
        // What cannot be kept is not worth working out for nobody.
        if let Err(failed) = found.at {
            return Ok(Refreshed::Failed(failed));
        }
        let Some(turn) = self.free_turn(key).await else {
            return Ok(Refreshed::Busy);
        };
        let (answer, turn) = match self.taken(key, found, turn).await {
            Step::Fresh(_) | Step::Stale(_) => return Ok(Refreshed::Fresh),
            Step::Work(found, turn) => match work().await {
                Ok(value) => {
                    let kept = self.keep(key, &value, found.at).await;
                    (Ok(Refreshed::Worked(kept)), turn)
                }
                Err(error) => (Err(error), turn),
            },
        };
        self.over(key, turn).await;
        answer
    }

    /// Forgets the value at `key`, so the next reader works it out: for a
    /// value that is no longer right. A value that is being worked out as
    /// this is called is not kept either, as it may be of before. Over a
    /// store whose reads lag behind its writes it may be served for as long
    /// as they do.
    ///
    /// A mark is left in its place, which holds nothing and which
    /// [`sweep`](Self::sweep) removes.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says, and then the value may
    /// still be served.
    pub async fn forget<V>(&self, key: &Key<V>) -> Result<(), StoreError> {
        let at = self.at(key);
        for _ in 0..Attempts::DEFAULT.get() {
            let expected = self.kv.get(&at).await?.map(|held| held.versionstamp);
            let until = later(self.clock.now(), self.limits.longest_turn());
            let marked = self.kv.set_if(&at, forgotten(until), expected).await?;
            if marked.is_some() {
                return Ok(());
            }
        }
        Err(StoreError::unavailable(
            "the value was written again each time it was forgotten",
        ))
    }

    /// The store's key for the entry of `key`.
    fn at<V>(&self, key: &Key<V>) -> Vec<String> {
        key.within(&self.kv, &self.prefix, ENTRY)
    }

    /// What the store holds at `at`. An entry that is none, or whose value
    /// is no `V`, is no value, and is written over as one past its time is.
    async fn find<V: Record>(&self, at: &[String]) -> Found<V> {
        match self.kv.get(at).await {
            Err(failed) => Found {
                at: Err(failed),
                value: None,
            },
            Ok(None) => Found {
                at: Ok(None),
                value: None,
            },
            Ok(Some(held)) => {
                let value = match read(&held.value) {
                    Some(Entry::Value(until, bytes)) => {
                        V::from_bytes(bytes).ok().map(|value| (until, value))
                    }
                    Some(Entry::Forgotten(_)) | None => None,
                };
                Found {
                    at: Ok(Some(held.versionstamp)),
                    value,
                }
            }
        }
    }

    /// `found`, by whether it may be served now.
    fn judged<V: Clone>(&self, found: Found<V>) -> Judged<V> {
        let now = self.clock.now();
        match &found.value {
            Some((until, value)) if now < until.fresh => Judged::Fresh(value.clone()),
            Some((until, value)) if now < until.again => Judged::Stale(value.clone(), found),
            _ => Judged::Gone(found),
        }
    }

    /// Keeps `value` at `key`, where the store holds what it held at
    /// `expected`.
    async fn keep<V: Record>(
        &self,
        key: &Key<V>,
        value: &V,
        expected: Result<Option<Versionstamp>, StoreError>,
    ) -> Kept {
        let expected = match expected {
            Ok(expected) => expected,
            Err(failed) => return Kept::Failed(failed),
        };
        let bytes = match value.to_bytes() {
            Ok(bytes) => bytes,
            Err(unfit) => return Kept::Unfit(unfit),
        };
        if bytes.len() > self.limits.most_bytes() {
            return Kept::TooLarge;
        }
        let until = key.lifetimes().until(self.clock.now(), draw(&self.random));
        let entry = written(until, &bytes);
        match self.kv.set_if(&self.at(key), entry, expected).await {
            Ok(Some(_)) => Kept::Kept,
            Ok(None) => Kept::Overtaken,
            Err(failed) => Kept::Failed(failed),
        }
    }
}
