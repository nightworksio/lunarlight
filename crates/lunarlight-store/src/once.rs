//! Work that is asked for twice and done once, kept in a key-value store.
//!
//! A caller that was not answered asks again, and cannot know whether the
//! first time was done. It names the attempt by a key, the same each time it
//! asks, and [`Once`] keeps what became of the key: that the work is under
//! way, or the answer it was given, which is given again.
//!
//! What is asked is one value at one key, written only through the store's
//! conditional write, so of the callers that ask at the same time one is told
//! to do the work.
//!
//! The promise is that the work is never done twice while its key is kept.
//! So a key is freed for one reason only, that whoever did the work says
//! nothing was done, and otherwise it is held until its end, whatever
//! happened: work that crashed, was dropped, or was done by a runner whose
//! last write the store never took, leaves its key [`Begun::Unsettled`], and
//! a person finds out what became of it. A key is not taken over as a
//! lease is: a runner that stopped may have done the work.
//!
//! A store whose reads lag behind its writes has no work done twice, so it
//! does not ask for a [`Current`](crate::Current) one: the work is done by
//! whoever wrote the key, and a write at an old versionstamp is refused. At
//! worst a caller is told what was so a moment ago: that work is under way, or
//! its end not known, which was answered, or that the key is another request's,
//! which was undone. And work may be left undone: a caller whose first write was
//! kept without an answer, and which reads the key as it was before, is refused,
//! and the key is held.
//!
//! A key is its caller's. Two callers that send the same key hold two, so
//! nobody is given another's answer by guessing one. And a key names one
//! request: asked with another, it is [`Begun::Other`], and what the first
//! was answered is not said.
//!
//! What is kept of the caller, the key and the request is a SHA-256 of each,
//! with the answer as it is. An answer may hold what only its caller may
//! read: a store others read too is wrapped in the store that seals.

use std::fmt;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;
use lunarlight_crypto::{Framing, Parts, encode_hex};
use lunarlight_rand::Random;
use lunarlight_secret::REDACTED;

use crate::error::StoreError;
use crate::kv::{Kv, Versionstamp};
use crate::page::{Cursor, PageSize, Swept};

/// The first line of every value kept here, which tells one from anything
/// else kept at its key, and its version from a later one.
const MARK: &str = "lunarlight-once 1";

/// What the digest of a caller and its key is taken under.
const KEY_TAG: &str = "lunarlight-once/key/1";

/// What the digest of a request is taken under.
const REQUEST_TAG: &str = "lunarlight-once/request/1";

/// How long a key is kept unless [`Once::keeping`] says otherwise: a day,
/// within which a caller that asks again does.
const KEEPING: SignedDuration = SignedDuration::from_hours(24);

/// How long work takes at most unless [`Once::working`] says otherwise.
const WORKING: SignedDuration = SignedDuration::from_secs(60);

/// The most bytes of an answer that is kept unless [`Once::most`] says
/// otherwise: with what is written before it, what the smallest of the
/// stores a caller is likely to have, one of 64 KiB, takes as one value.
const MOST: usize = 60_000;

/// How often a key is written before it is given up. A write that lost finds
/// the key held when it is read again, so more than two are for a store
/// that fails in between.
const TRIES: usize = 3;

/// What a key is held to: how long it is kept, how long its work is thought to
/// take and the most bytes of an answer that are kept. [`Once`] holds every key
/// to its own, and [`Once::begin_within`] is handed those of one.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_store::OnceBounds;
///
/// let bounds = OnceBounds::new().keeping(Duration::from_secs(3_600)).most(1_000);
/// assert_ne!(bounds, OnceBounds::new());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnceBounds {
    keeping: SignedDuration,
    working: SignedDuration,
    most: usize,
}

impl Default for OnceBounds {
    fn default() -> Self {
        Self::new()
    }
}

impl OnceBounds {
    /// A key kept for a day, its work thought to be under way for a minute, and
    /// an answer kept of at most 60,000 bytes.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            keeping: KEEPING,
            working: WORKING,
            most: MOST,
        }
    }

    /// The same, a key kept for `keeping`, as [`Once::keeping`] says.
    #[must_use]
    pub fn keeping(mut self, keeping: Duration) -> Self {
        self.keeping = signed(keeping);
        self
    }

    /// The same, the work of a key thought to be under way for `working`, as
    /// [`Once::working`] says.
    #[must_use]
    pub fn working(mut self, working: Duration) -> Self {
        self.working = signed(working);
        self
    }

    /// The same, keeping an answer of at most `most` bytes, as [`Once::most`]
    /// says.
    #[must_use]
    pub const fn most(mut self, most: usize) -> Self {
        self.most = most;
        self
    }
}

/// Work asked for by a key and done once: the store its keys are kept in,
/// under a prefix, the clock they end by, and the source each attempt is
/// told from another by.
///
/// ```
/// use std::task::Poll;
///
/// use lunarlight_port::poll_once;
/// use lunarlight_store::{Begun, Done, Once, StoreError};
/// use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock};
///
/// let prefix = vec!["once".to_owned()];
/// let once = Once::new(FakeKv::default(), StoppedClock::default(), FakeRandom::seeded(1), prefix);
/// let pay = async || -> Result<Vec<u8>, StoreError> {
///     match once.begin("account-7", "attempt-1", &[b"pay 5 EUR"]).await? {
///         Begun::First(claim) => {
///             // The payment is made here, once.
///             once.settle(claim, Done::Answered(b"paid".to_vec())).await?;
///             Ok(b"paid".to_vec())
///         }
///         Begun::Answered(answer) => Ok(answer),
///         other => Err(StoreError::refused(format!("{other:?}"))),
///     }
/// };
/// for _ in 0..2 {
///     let Poll::Ready(paid) = poll_once(pay()) else {
///         return Err("the store in memory answers at once".into());
///     };
///     assert_eq!(paid?, b"paid");
/// }
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Once<K, C, R> {
    kv: K,
    clock: C,
    random: R,
    prefix: Vec<String>,
    bounds: OnceBounds,
}

/// Its bounds alone: the store, the clock and the source show nothing, and
/// the prefix may name what is kept.
impl<K, C, R> fmt::Debug for Once<K, C, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Once")
            .field("keeping", &self.bounds.keeping)
            .field("working", &self.bounds.working)
            .field("most", &self.bounds.most)
            .finish_non_exhaustive()
    }
}

/// What asking for work by a key came to.
#[derive(Clone, PartialEq, Eq)]
pub enum Begun {
    /// Nobody asked before: the caller does the work, and then says what
    /// became of it with [`Once::settle`].
    First(Claim),
    /// It was done, and this is what it was answered.
    Answered(Vec<u8>),
    /// It was done, and its answer was not kept: it was too long, or not to
    /// be given twice.
    Unkept,
    /// It is under way, and by what [`Once::working`] says is done within
    /// `wait`.
    Busy {
        /// How long until it is no longer thought to be under way.
        wait: Duration,
    },
    /// It was begun, and what became of it is not known: whoever did it
    /// stopped, or says that it cannot tell. It is not done again.
    Unsettled,
    /// The key was used for another request.
    Other,
}

/// An answer may hold what only its caller may read, so none is shown.
impl fmt::Debug for Begun {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::First(_) => f.write_str("First"),
            Self::Answered(_) => write!(f, "Answered({REDACTED})"),
            Self::Unkept => f.write_str("Unkept"),
            Self::Busy { wait } => f.debug_struct("Busy").field("wait", wait).finish(),
            Self::Unsettled => f.write_str("Unsettled"),
            Self::Other => f.write_str("Other"),
        }
    }
}

/// That the work of a key is the holder's to do, which [`Once::settle`]
/// takes. One that is dropped leaves the key held: nobody else can tell
/// whether the work was done.
#[derive(Clone, PartialEq, Eq)]
pub struct Claim {
    at: Vec<String>,
    kept: Kept,
    versionstamp: Versionstamp,
    /// The most bytes of its answer that are kept.
    most: usize,
}

/// Nothing of it is shown: it is a caller's.
impl fmt::Debug for Claim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Claim").finish_non_exhaustive()
    }
}

/// What became of the work of a [`Claim`].
#[derive(Clone, PartialEq, Eq)]
pub enum Done {
    /// It was done and answered so, which whoever asks again is given. One
    /// longer than [`Once::most`] is kept as [`Done::Unkept`].
    Answered(Vec<u8>),
    /// It was done, and its answer is not to be given again.
    Unkept,
    /// Whether it was done cannot be told.
    Unsettled,
    /// Nothing was done, so the key is free, for this request or another.
    Undone,
}

/// As [`Begun`]'s, no answer is shown.
impl fmt::Debug for Done {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Answered(_) => write!(f, "Answered({REDACTED})"),
            Self::Unkept => f.write_str("Unkept"),
            Self::Unsettled => f.write_str("Unsettled"),
            Self::Undone => f.write_str("Undone"),
        }
    }
}

/// What is kept at a key: which attempt wrote it, the digest of what was
/// asked, when it ends and how far the work is.
#[derive(Clone, PartialEq, Eq)]
struct Kept {
    attempt: String,
    request: String,
    end: Timestamp,
    state: State,
}

/// How far the work of a key is.
#[derive(Clone, PartialEq, Eq)]
enum State {
    /// Begun, and thought to be under way until this instant.
    Working(Timestamp),
    Answered(Vec<u8>),
    Unkept,
    Unsettled,
}

impl Kept {
    /// The value it is kept as: the mark, the attempt, the request's digest,
    /// the end and the state's name, each on a line of its own, and then the
    /// answer or the instant.
    fn written(&self) -> Vec<u8> {
        let (state, rest) = match &self.state {
            State::Working(until) => ("working", until.to_string().into_bytes()),
            State::Answered(answer) => ("answered", answer.clone()),
            State::Unkept => ("unkept", Vec::new()),
            State::Unsettled => ("unsettled", Vec::new()),
        };
        let Self {
            attempt,
            request,
            end,
            ..
        } = self;
        let mut value = format!("{MARK}\n{attempt}\n{request}\n{end}\n{state}\n").into_bytes();
        value.extend(rest);
        value
    }

    /// What `value` says, or `None` where it is not one kept here.
    fn read(value: &[u8]) -> Option<Self> {
        let mut lines = value.splitn(6, |byte| *byte == b'\n');
        let mut line = || std::str::from_utf8(lines.next()?).ok();
        if line()? != MARK {
            return None;
        }
        let (attempt, request) = (line()?.to_owned(), line()?.to_owned());
        let end = line()?.parse().ok()?;
        let state = line()?.to_owned();
        let rest = lines.next()?;
        let state = match state.as_str() {
            "working" => State::Working(std::str::from_utf8(rest).ok()?.parse().ok()?),
            "answered" => State::Answered(rest.to_vec()),
            "unkept" => State::Unkept,
            "unsettled" => State::Unsettled,
            _ => return None,
        };
        Some(Self {
            attempt,
            request,
            end,
            state,
        })
    }

    /// What whoever asks at `now` for the request of the digest `request`
    /// is told, of a key another attempt holds.
    fn told(self, request: &str, now: Timestamp) -> Begun {
        if self.request != request {
            return Begun::Other;
        }
        match self.state {
            State::Working(until) if until > now => Begun::Busy {
                wait: until.duration_since(now).unsigned_abs(),
            },
            State::Working(_) | State::Unsettled => Begun::Unsettled,
            State::Answered(answer) => Begun::Answered(answer),
            State::Unkept => Begun::Unkept,
        }
    }
}

/// The instant `length` after `now`.
fn after(now: Timestamp, length: SignedDuration) -> Result<Timestamp, StoreError> {
    now.checked_add(length)
        .map_err(|_| StoreError::refused("a key's end is past the last instant a clock counts"))
}

/// `length` as a timestamp is moved by it, and the longest there is where it
/// is longer, whose end no clock counts, which asking then says.
fn signed(length: Duration) -> SignedDuration {
    SignedDuration::try_from(length).unwrap_or(SignedDuration::MAX)
}

/// The digest of `parts` under `tag`, each framed so that no two lists are
/// one.
fn digest(tag: &str, parts: &[&[u8]]) -> String {
    let mut digest = Parts::new(Framing::BigEndian, tag);
    for part in parts {
        digest.push(part);
    }
    digest.digest().hex()
}

impl<K: Kv, C: Clock, R: Random> Once<K, C, R> {
    /// The keys kept under `prefix` of `kv`, ended by the instant `clock`
    /// answers, each attempt told from another by what `random` draws. A key
    /// is kept for a day, its work is thought to be under way for a minute,
    /// and an answer is kept of at most 60,000 bytes.
    #[must_use]
    pub const fn new(kv: K, clock: C, random: R, prefix: Vec<String>) -> Self {
        Self {
            kv,
            clock,
            random,
            prefix,
            bounds: OnceBounds::new(),
        }
    }

    /// The same, each key kept for `keeping` from when it was first asked
    /// with, and never for less than its work is thought to take.
    ///
    /// Past it, a key is free and what it names may be done again, so it is
    /// longer than any caller goes on asking.
    #[must_use]
    pub fn keeping(mut self, keeping: Duration) -> Self {
        self.bounds = self.bounds.keeping(keeping);
        self
    }

    /// The same, the work of a key thought to be under way for `working`:
    /// what whoever asks again meanwhile is told to wait for. Past it the
    /// key is as held as before, and is [`Begun::Unsettled`]; work that
    /// ends later still is settled then.
    #[must_use]
    pub fn working(mut self, working: Duration) -> Self {
        self.bounds = self.bounds.working(working);
        self
    }

    /// The same, keeping an answer of at most `most` bytes: no more than the
    /// store takes as one value, less three hundred for what is written
    /// before it.
    #[must_use]
    pub const fn most(mut self, most: usize) -> Self {
        self.bounds = self.bounds.most(most);
        self
    }

    /// Asks for the work that `caller` names by `key`, a request of the parts
    /// `request`: whether it is the asker's to do, or what became of it.
    ///
    /// `caller` is whoever the application found to send it, an account or a
    /// tenant, and never what the request says of itself. `request` is
    /// everything that makes it this request and not another, in an order of
    /// its own.
    ///
    /// # Errors
    ///
    /// When the store fails or no random bytes are drawn, as [`StoreError`]
    /// says, and then the work is not done; where the key holds a value that
    /// is not one kept here; and where the key would end past the last
    /// instant a clock counts.
    pub async fn begin(
        &self,
        caller: &str,
        key: &str,
        request: &[&[u8]],
    ) -> Result<Begun, StoreError> {
        self.begin_within(caller, key, request, self.bounds).await
    }

    /// The same, the key held to `bounds` in place of the store's own: for a
    /// caller that has bounds of its own, read as it asks. They are those of the
    /// work this begins, and change nothing of a key that is held.
    ///
    /// # Errors
    ///
    /// As [`begin`](Self::begin) says.
    pub async fn begin_within(
        &self,
        caller: &str,
        key: &str,
        request: &[&[u8]],
        bounds: OnceBounds,
    ) -> Result<Begun, StoreError> {
        let OnceBounds {
            keeping,
            working,
            most,
        } = bounds;
        let mut at = self.prefix.clone();
        at.push(digest(KEY_TAG, &[caller.as_bytes(), key.as_bytes()]));
        let request = digest(REQUEST_TAG, request);
        let mut drawn = [0; 16];
        let filled = self.random.fill(&mut drawn);
        filled.map_err(StoreError::unavailable)?;
        let attempt = encode_hex(&drawn);
        let mut failed = None;
        for _ in 0..TRIES {
            let found = self.kv.get(&at).await?;
            let now = self.clock.now();
            let expected = if let Some(stamped) = found {
                let kept = Kept::read(&stamped.value).ok_or_else(|| {
                    StoreError::foreign("the value at a key of work done once is none of its own")
                })?;
                // This attempt's own write, whose answer never came.
                if kept.attempt == attempt {
                    let versionstamp = stamped.versionstamp;
                    return Ok(Begun::First(Claim {
                        at,
                        kept,
                        versionstamp,
                        most,
                    }));
                }
                if kept.end > now {
                    return Ok(kept.told(&request, now));
                }
                Some(stamped.versionstamp)
            } else {
                None
            };
            let kept = Kept {
                attempt: attempt.clone(),
                request: request.clone(),
                end: after(now, keeping.max(working))?,
                state: State::Working(after(now, working)?),
            };
            match self.kv.set_if(&at, kept.written(), expected).await {
                Ok(Some(versionstamp)) => {
                    return Ok(Begun::First(Claim {
                        at,
                        kept,
                        versionstamp,
                        most,
                    }));
                }
                Ok(None) => {}
                // The store may have kept it all the same, which reading it
                // again tells.
                Err(error) => failed = Some(error),
            }
        }
        Err(failed.unwrap_or_else(|| {
            StoreError::unavailable("every try at a key of work done once lost to another writer")
        }))
    }

    /// Says what became of the work of `claim`. Answers whether its key was
    /// still held as it was: `false` where it ended meanwhile and was taken
    /// up again or swept, and then nothing is written.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says. The key is then held,
    /// as it is where nothing is said.
    pub async fn settle(&self, claim: Claim, done: Done) -> Result<bool, StoreError> {
        let Claim {
            at,
            mut kept,
            versionstamp,
            most,
        } = claim;
        kept.state = match done {
            Done::Undone => return self.kv.delete_if(&at, versionstamp).await,
            Done::Answered(answer) if answer.len() <= most => State::Answered(answer),
            Done::Answered(_) | Done::Unkept => State::Unkept,
            Done::Unsettled => State::Unsettled,
        };
        let written = self.kv.set_if(&at, kept.written(), Some(versionstamp));
        Ok(written.await?.is_some())
    }

    /// Takes away each key past its end, of the page of at most `size` keys
    /// that `after` asks for, the first page where it is `None`: what a job
    /// of the application's does now and then, as a key that nobody asks
    /// with again is otherwise kept for ever. A value that is not one kept
    /// here is left as it is, and counted as foreign.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says.
    pub async fn sweep(&self, after: Option<Cursor>, size: PageSize) -> Result<Swept, StoreError> {
        let page = self.kv.page(&self.prefix, after, size).await?;
        let (mut removed, mut foreign) = (0_usize, 0_usize);
        for at in &page.keys {
            let Some(stamped) = self.kv.get(at).await? else {
                continue;
            };
            let Some(kept) = Kept::read(&stamped.value) else {
                foreign = foreign.saturating_add(1);
                continue;
            };
            let ended = kept.end <= self.clock.now();
            if ended && self.kv.delete_if(at, stamped.versionstamp).await? {
                removed = removed.saturating_add(1);
            }
        }
        Ok(Swept {
            removed,
            foreign,
            next: page.next,
        })
    }
}
