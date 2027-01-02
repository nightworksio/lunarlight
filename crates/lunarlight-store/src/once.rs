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
//! lease is: a runner that stopped may have done the work. A caller whose work
//! that broke off may be done again says so, with [`OnceBounds::freeing`].
//!
//! Work that still runs keeps its key past its end, so that none is done beside it:
//! in the process that does it for as long as its [`Claim`] is held, and over every
//! process where whoever does it [renews](Once::renew) the claim meanwhile.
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

mod running;

use std::fmt;
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;
use lunarlight_crypto::{Framing, Parts};
use lunarlight_encoding::encode_hex;
use lunarlight_rand::Random;
use lunarlight_secret::REDACTED;

use self::running::{Run, Runs};
use crate::error::StoreError;
use crate::kv::{Kv, Versionstamp};
use crate::page::{Cursor, PageSize, Swept};

/// The first line of every value kept here, which tells one from anything
/// else kept at its key, and its version from a later one.
const MARK: &str = "lunarlight-once 2";

/// What the digest of a caller and its key is taken under.
const KEY_TAG: &str = "lunarlight-once/key/1";

/// What the digest of a caller is taken under, which its keys are kept beneath.
const CALLER_TAG: &str = "lunarlight-once/caller/1";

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
const MOST_ANSWER_BYTES: usize = 60_000;

/// How long a key whose work broke off is still there for whoever waits for it.
const BROKE: SignedDuration = SignedDuration::from_secs(60);

/// The shortest time between two renewals of a claim, and the longest: a timer of
/// JavaScript's counts some twenty-four days, and is over at once past them.
const RENEWED: [Duration; 2] = [Duration::from_secs(1), Duration::from_hours(24)];

/// What a value writes where no attempt broke off before its own.
const NONE: &str = "-";

/// How often a key is written before it is given up. A write that lost finds
/// the key held when it is read again, so more than two are for a store
/// that fails in between.
const MOST_TRIES: usize = 3;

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
    attempts: Option<NonZeroUsize>,
    freeing: bool,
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
            most: MOST_ANSWER_BYTES,
            attempts: None,
            freeing: false,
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

    /// The same, its caller holding at most `attempts` keys: as many as it asks with
    /// unless this says so.
    ///
    /// One more takes the place of one that ended, or else of the one that was
    /// answered longest ago: that one is forgotten before its end, and what it names
    /// may be done again. None is taken that is under way or whose end is not known,
    /// and none of another caller's ever. Where each of the caller's is such a one,
    /// what is asked is [`Begun::Full`] and not done.
    ///
    /// The keys are counted as the work begins, by reading each the caller holds, so
    /// those that begin at one moment may pass the bound by as many.
    #[must_use]
    pub const fn attempts(mut self, attempts: NonZeroUsize) -> Self {
        self.attempts = Some(attempts);
        self
    }

    /// The same, work that broke off freeing its key, as [`Done::Broke`] and a
    /// [`Claim`] that is dropped do: whoever waits for it is told that it broke off,
    /// and the next that asks does it.
    ///
    /// It gives up the promise that no work is done twice for work that broke off
    /// part way. A claim dropped by another process, or by one that ended, is not
    /// known to be: its key is held until its end, as without this.
    #[must_use]
    pub const fn freeing(mut self) -> Self {
        self.freeing = true;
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
    /// What this process does itself.
    runs: Runs,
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
        /// The work it is, for [`Once::begin_after`].
        first: Waited,
    },
    /// The work that was waited for broke off, and the next that asks does it. This is
    /// what [`Done::Broke`] said of it, empty where nobody said anything.
    Broke(Vec<u8>),
    /// It was begun, and what became of it is not known: whoever did it
    /// stopped, or says that it cannot tell. It is not done again.
    Unsettled,
    /// The key was used for another request.
    Other,
    /// The caller holds as many keys as [`OnceBounds::attempts`] lets it, and none that
    /// may be forgotten.
    Full,
}

/// Work under way that somebody waits for: what [`Begun::Busy`] tells and
/// [`Once::begin_after`] takes, so that it is told where that work broke off.
#[derive(Clone, PartialEq, Eq)]
pub struct Waited(String);

/// Nothing of it is shown, as nothing is to be read of it.
impl fmt::Debug for Waited {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Waited").finish_non_exhaustive()
    }
}

/// An answer may hold what only its caller may read, so none is shown.
impl fmt::Debug for Begun {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::First(_) => f.write_str("First"),
            Self::Answered(_) => write!(f, "Answered({REDACTED})"),
            Self::Unkept => f.write_str("Unkept"),
            Self::Busy { wait, .. } => f
                .debug_struct("Busy")
                .field("wait", wait)
                .finish_non_exhaustive(),
            Self::Broke(_) => write!(f, "Broke({REDACTED})"),
            Self::Unsettled => f.write_str("Unsettled"),
            Self::Other => f.write_str("Other"),
            Self::Full => f.write_str("Full"),
        }
    }
}

/// That the work of a key is the holder's to do, which [`Once::settle`]
/// takes. One that is dropped leaves the key held: nobody else can tell
/// whether the work was done. One that is held keeps its key from being taken up
/// again by this process, whatever its end.
#[derive(Clone, PartialEq, Eq)]
pub struct Claim {
    at: Vec<String>,
    kept: Kept,
    versionstamp: Versionstamp,
    /// The most bytes of its answer that are kept.
    most: usize,
    /// How long its key is held for as it is renewed.
    held: SignedDuration,
    run: Arc<Run>,
}

impl Claim {
    /// How long after its key was held it is to be [renewed](Once::renew) while its work
    /// runs: a third of the time it is held for, a second at least and a day at most.
    #[must_use]
    pub fn renewed_within(&self) -> Duration {
        let [least, most] = RENEWED;
        let third = self.held.unsigned_abs().checked_div(3);
        third.unwrap_or(most).clamp(least, most)
    }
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
    /// It broke off and may be done again: whoever waits for it is given this, and
    /// the next that asks does it. One longer than [`Once::most`] is kept empty.
    Broke(Vec<u8>),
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
            Self::Broke(_) => write!(f, "Broke({REDACTED})"),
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
    begun: Timestamp,
    end: Timestamp,
    /// The attempt whose place it took, where that broke off.
    broke: Option<String>,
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
    Broke(Vec<u8>),
}

impl Kept {
    /// The value it is kept as: the mark, the attempt, the request's digest,
    /// when it began, the end, the attempt that broke off before it and the state's
    /// name, each on a line of its own, and then the answer or the instant.
    fn written(&self) -> Vec<u8> {
        let (state, rest) = match &self.state {
            State::Working(until) => ("working", until.to_string().into_bytes()),
            State::Answered(answer) => ("answered", answer.clone()),
            State::Unkept => ("unkept", Vec::new()),
            State::Unsettled => ("unsettled", Vec::new()),
            State::Broke(said) => ("broke", said.clone()),
        };
        let Self {
            attempt,
            request,
            begun,
            end,
            broke,
            ..
        } = self;
        let broke = broke.as_deref().unwrap_or(NONE);
        let head = [
            MARK,
            attempt,
            request,
            &begun.to_string(),
            &end.to_string(),
            broke,
            state,
        ];
        let mut value = head.join("\n").into_bytes();
        value.push(b'\n');
        value.extend(rest);
        value
    }

    /// What `value` says, or `None` where it is not one kept here.
    fn read(value: &[u8]) -> Option<Self> {
        let mut lines = value.splitn(8, |byte| *byte == b'\n');
        let mut line = || std::str::from_utf8(lines.next()?).ok();
        if line()? != MARK {
            return None;
        }
        let (attempt, request) = (line()?.to_owned(), line()?.to_owned());
        let (begun, end) = (line()?.parse().ok()?, line()?.parse().ok()?);
        let broke = Some(line()?.to_owned()).filter(|broke| broke != NONE);
        let state = line()?.to_owned();
        let rest = lines.next()?;
        let state = match state.as_str() {
            "working" => State::Working(std::str::from_utf8(rest).ok()?.parse().ok()?),
            "answered" => State::Answered(rest.to_vec()),
            "unkept" => State::Unkept,
            "unsettled" => State::Unsettled,
            "broke" => State::Broke(rest.to_vec()),
            _ => return None,
        };
        Some(Self {
            attempt,
            request,
            begun,
            end,
            broke,
            state,
        })
    }

    /// What was said of the work `waited` names, where it broke off: `said`, where it is
    /// this, which did; or nothing, where this took its place.
    fn broke_off(&self, waited: &Waited, said: Option<&[u8]>) -> Option<Vec<u8>> {
        if self.attempt == waited.0 {
            said.map(<[u8]>::to_vec)
        } else {
            let replaced = self.broke.as_ref() == Some(&waited.0);
            replaced.then(Vec::new)
        }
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
                first: Waited(self.attempt),
            },
            // One that broke off is free, and told before this is asked.
            State::Working(_) | State::Unsettled | State::Broke(_) => Begun::Unsettled,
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
    pub fn new(kv: K, clock: C, random: R, prefix: Vec<String>) -> Self {
        Self {
            kv,
            clock,
            random,
            prefix,
            bounds: OnceBounds::new(),
            runs: Runs::default(),
        }
    }

    /// The bounds it holds each key to.
    #[must_use]
    pub const fn bounds(&self) -> OnceBounds {
        self.bounds
    }

    /// The same, each key held to `bounds`, in place of those it has.
    #[must_use]
    pub const fn within(mut self, bounds: OnceBounds) -> Self {
        self.bounds = bounds;
        self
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
        self.begun(caller, key, request, bounds, None).await
    }

    /// The same, asked again by one that waited for `first`, as [`Begun::Busy`] named
    /// it: it is [`Begun::Broke`] where that work broke off, whoever took it up since.
    ///
    /// # Errors
    ///
    /// As [`begin`](Self::begin) says.
    pub async fn begin_after(
        &self,
        first: &Waited,
        caller: &str,
        key: &str,
        request: &[&[u8]],
        bounds: OnceBounds,
    ) -> Result<Begun, StoreError> {
        self.begun(caller, key, request, bounds, Some(first)).await
    }

    /// What [`begin_within`](Self::begin_within) and
    /// [`begin_after`](Self::begin_after) say.
    async fn begun(
        &self,
        caller: &str,
        key: &str,
        request: &[&[u8]],
        bounds: OnceBounds,
        waited: Option<&Waited>,
    ) -> Result<Begun, StoreError> {
        let held = bounds.keeping.max(bounds.working);
        let mut of = self.prefix.clone();
        of.push(digest(CALLER_TAG, &[caller.as_bytes()]));
        let mut at = of.clone();
        at.push(digest(KEY_TAG, &[caller.as_bytes(), key.as_bytes()]));
        let request = digest(REQUEST_TAG, request);
        let mut drawn = [0; 16];
        let filled = self.random.fill(&mut drawn);
        filled.map_err(StoreError::unavailable)?;
        let attempt = encode_hex(&drawn);
        // It runs from before it is written, so that one that is dropped as it is
        // written is known to have broken off.
        let run = self.runs.begun(&attempt);
        let told = |begun| {
            run.over();
            Ok(begun)
        };
        let first = |at, kept, versionstamp, run| {
            let run = Arc::new(run);
            Begun::First(Claim {
                at,
                kept,
                versionstamp,
                most: bounds.most,
                held,
                run,
            })
        };
        let mut failed = None;
        for _ in 0..MOST_TRIES {
            let found = self.kv.get(&at).await?;
            let now = self.clock.now();
            let (mut expected, mut broke) = (None, None);
            if let Some(stamped) = found {
                let kept = Kept::read(&stamped.value).ok_or_else(|| {
                    StoreError::foreign("the value at a key of work done once is none of its own")
                })?;
                let versionstamp = stamped.versionstamp;
                // This attempt's own write, whose answer never came.
                if kept.attempt == attempt {
                    return Ok(first(at, kept, versionstamp, run));
                }
                let said = self.broke(&kept, bounds.freeing);
                if let Some(said) =
                    waited.and_then(|waited| kept.broke_off(waited, said.as_deref()))
                {
                    return told(Begun::Broke(said));
                }
                if said.is_none() && !self.is_over(&kept, now) {
                    return told(kept.told(&request, now));
                }
                broke = said.map(|_| kept.attempt);
                expected = Some(versionstamp);
            }
            if let Some(attempts) = bounds.attempts
                && !self.room(&of, &at, attempts, now).await?
            {
                return told(Begun::Full);
            }
            let kept = Kept {
                attempt: attempt.clone(),
                request: request.clone(),
                begun: now,
                end: after(now, held)?,
                broke,
                state: State::Working(after(now, bounds.working)?),
            };
            match self.kv.set_if(&at, kept.written(), expected).await {
                Ok(Some(versionstamp)) => return Ok(first(at, kept, versionstamp, run)),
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

    /// What was said of the work of `kept` where it broke off and its key is free:
    /// where it says so itself, or, where such work is `freeing`, where this process
    /// did it and nobody is left to settle it.
    fn broke(&self, kept: &Kept, freeing: bool) -> Option<Vec<u8>> {
        match &kept.state {
            State::Broke(said) => Some(said.clone()),
            State::Working(_) if freeing && self.runs.broke(&kept.attempt) => Some(Vec::new()),
            _ => None,
        }
    }

    /// Whether `kept` is past its end at `now`, and its work does not run in this
    /// process still.
    fn is_over(&self, kept: &Kept, now: Timestamp) -> bool {
        kept.end <= now && !self.runs.runs(&kept.attempt)
    }

    /// Whether the caller whose keys are kept beneath `of` may hold `at` too, of at
    /// most `attempts`: once as many others were forgotten as stood in its way, those
    /// that ended first and then those answered longest ago. Nothing is forgotten
    /// where that is not enough.
    async fn room(
        &self,
        of: &[String],
        at: &[String],
        attempts: NonZeroUsize,
        now: Timestamp,
    ) -> Result<bool, StoreError> {
        let mut others = self.kv.list(of).await?;
        others.retain(|other| other.key != at);
        let past = others
            .len()
            .saturating_add(1)
            .saturating_sub(attempts.get());
        // A value that is none of its own is another's to let go of.
        let mut forgotten: Vec<(Option<Timestamp>, Vec<String>)> = others
            .into_iter()
            .filter_map(|other| {
                let kept = Kept::read(&other.value)?;
                let answered = matches!(kept.state, State::Answered(_) | State::Unkept);
                let ended = self.is_over(&kept, now) || matches!(kept.state, State::Broke(_));
                let since = (!ended).then_some(kept.begun);
                (ended || answered).then_some((since, other.key))
            })
            .collect();
        if forgotten.len() < past {
            return Ok(false);
        }
        forgotten.sort_unstable();
        for (_, key) in forgotten.iter().take(past) {
            // One that another changed meanwhile was let go of by it, or is its own.
            if let Some(stamped) = self.kv.get(key).await? {
                self.kv.delete_if(key, stamped.versionstamp).await?;
            }
        }
        Ok(true)
    }

    /// Holds the key of `claim`, whose work still runs, as long again from now as it was
    /// held for when it began. Answers whether it was the claim's still.
    ///
    /// What does the work calls it each [`Claim::renewed_within`] until it is settled,
    /// so that no other process takes it up, however long it runs. It is under way no
    /// longer for that than it was thought to be: whoever asks again meanwhile is told
    /// [`Begun::Unsettled`] once it is past that.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says. The key is then held as long as
    /// before.
    pub async fn renew(&self, claim: &Claim) -> Result<bool, StoreError> {
        let Some((mut kept, versionstamp)) = self.own(claim).await? else {
            return Ok(false);
        };
        kept.end = after(self.clock.now(), claim.held)?;
        let written = self
            .kv
            .set_if(&claim.at, kept.written(), Some(versionstamp));
        Ok(written.await?.is_some())
    }

    /// What is kept at the key of `claim` and its versionstamp, where it is the claim's
    /// still.
    async fn own(&self, claim: &Claim) -> Result<Option<(Kept, Versionstamp)>, StoreError> {
        let found = self.kv.get(&claim.at).await?;
        Ok(found.and_then(|stamped| {
            let kept = Kept::read(&stamped.value)?;
            (kept.attempt == claim.kept.attempt).then_some((kept, stamped.versionstamp))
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
        // What is said of it from here on is the store's to lose.
        claim.run.over();
        let (kept, versionstamp) = (claim.kept.clone(), claim.versionstamp.clone());
        if self.said(&claim, kept, versionstamp, &done).await? {
            return Ok(true);
        }
        // It was renewed since, or its write was kept and not answered.
        match self.own(&claim).await? {
            Some((kept, versionstamp)) => self.said(&claim, kept, versionstamp, &done).await,
            None => Ok(false),
        }
    }

    /// Writes `done` into `kept`, at the key of `claim` where its versionstamp is
    /// `versionstamp` still, and answers whether it was. What took longer than its key is
    /// held for is held as long again, so that its answer is there to be given.
    async fn said(
        &self,
        claim: &Claim,
        mut kept: Kept,
        versionstamp: Versionstamp,
        done: &Done,
    ) -> Result<bool, StoreError> {
        let now = self.clock.now();
        if kept.end <= now {
            kept.end = after(now, claim.held)?;
        }
        kept.state = match done {
            Done::Undone => return self.kv.delete_if(&claim.at, versionstamp).await,
            Done::Answered(answer) if answer.len() <= claim.most => State::Answered(answer.clone()),
            Done::Answered(_) | Done::Unkept => State::Unkept,
            Done::Unsettled => State::Unsettled,
            Done::Broke(said) => {
                kept.end = after(now, BROKE)?;
                let fits = said.len() <= claim.most;
                State::Broke(if fits { said.clone() } else { Vec::new() })
            }
        };
        let written = self
            .kv
            .set_if(&claim.at, kept.written(), Some(versionstamp));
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
            if self.is_over(&kept, self.clock.now())
                && self.kv.delete_if(at, stamped.versionstamp).await?
            {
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
