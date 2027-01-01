//! A circuit breaker: a plain value a store can hold, which stops asking a
//! service that keeps failing.

use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use serde::de::value::MapAccessDeserializer;
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use crate::draw::millis;
use crate::target::Target;
use crate::trip::Trip;

/// The latest instant a breaker holds, in milliseconds since 1970: 2^53 − 1,
/// some 285,000 years, the most a TypeScript number holds exactly, so that
/// every language keeps the same breaker. A later one is held to it.
pub const MOST_INSTANT_MS: u64 = (1 << 53) - 1;

/// Whether to ask a service that has been failing, and what its answers
/// say of it: a circuit breaker.
///
/// A client that keeps asking a service that is down waits out a failure
/// each time, and adds its load to a service that is trying to come back.
/// A breaker stops it: after [`Trip::failures`] failures in a row it
/// *opens*, and refuses every request for a pause, without asking. Once
/// the pause is over it is *half-open*: it lets one request through as a
/// trial, and refuses the rest until that is answered. A trial that is
/// answered *closes* it, and every request goes again; one that fails
/// opens it for twice the pause, up to the longest.
///
/// # A value, and no clock
///
/// It holds numbers and nothing else, so it is kept wherever the caller
/// keeps state: in memory for one process, or in a store that every
/// process reads, where the processes share no memory. It serialises to
/// the same JSON in every language,
/// `{ "failures", "trips", "open_until_ms", "trial_until_ms", "target" }`,
/// so a breaker one language wrote another reads. It reads no clock: each
/// call is handed the time, so a test drives it without waiting, and
/// processes that keep one breaker judge it by their own clocks.
///
/// A breaker shared through a store is changed by reading it, calling
/// [`admit`](Self::admit) or [`settle`](Self::settle), and writing it back
/// only where the store still holds what was read: two processes that both
/// read a half-open breaker then let one trial through between them, not
/// two.
///
/// # What counts
///
/// - Every answer that is not a failure or a rate limit closes it, a late
///   one included: a service that answers is up, whatever it answered.
/// - A failure about the [`Target`] the last counted failure was about is
///   not counted again: one site that makes a service fail says something
///   about that site, and a single broken site does not pause a service.
///   A trial that fails that way proves nothing, and the next request is
///   the trial.
/// - A refusal for a rate limit opens it at once, for as long as the
///   service asked, held to the longest pause, or for the next pause
///   where it named no wait: it said to stop. A wait it names of no time,
///   less than a millisecond, says to ask again at once, and leaves the
///   breaker as it is, handing on the trial it was.
/// - A failure that comes in while it is open, from a request let through
///   before it opened, is passed over, since the breaker already acts on
///   what it says. A late refusal for a rate limit extends the pause where
///   the wait it names ends later, and says nothing more: requests that
///   went together and are refused together open it once, so the next
///   pause is the second and not the longest.
/// - A request that was never sent says nothing of the service, and gives
///   back the trial it held.
///
/// ```
/// use std::time::Duration;
///
/// use jiff::{SignedDuration, Timestamp};
/// use lunarlight_backoff::{Backoff, Breaker, Outcome, Trip};
///
/// let trip = Trip {
///     failures: 2,
///     pause: Backoff::new(Duration::from_secs(30), Duration::from_mins(30)),
///     ..Trip::STANDARD
/// };
/// let mut breaker = Breaker::CLOSED;
/// let now = Timestamp::from_second(1_800_000_000).unwrap();
/// for site in ["a.example", "b.example"] {
///     let admitted = breaker.admit(&trip, now);
///     breaker.settle(&trip, admitted, Outcome::failed_about(site), now, None);
/// }
/// assert!(!breaker.admit(&trip, now).admitted());
///
/// let later = now + SignedDuration::from_secs(30);
/// let trial = breaker.admit(&trip, later);
/// assert!(trial.admitted());
/// assert!(!breaker.admit(&trip, later).admitted());
/// breaker.settle(&trip, trial, Outcome::Answered, later, None);
/// assert_eq!(breaker, Breaker::CLOSED);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "Object", into = "Kept")]
pub struct Breaker {
    /// How many failures were counted in a row.
    failures: u32,
    /// How many times it opened in a row, with no success in between.
    trips: u32,
    /// Where it opened, when the pause ends, in milliseconds since 1970.
    open_until: Option<u64>,
    /// Where a trial is out, when it stops holding the breaker.
    trial_until: Option<u64>,
    /// What the last counted failure was about, where it was about anything.
    target: Option<Target>,
}

impl Breaker {
    /// A breaker that has seen nothing: closed.
    pub const CLOSED: Self = Self {
        failures: 0,
        trips: 0,
        open_until: None,
        trial_until: None,
        target: None,
    };

    /// Whether a request may go `now`, as `trip` says, and where it is the
    /// trial of a half-open breaker, the breaker held for it.
    ///
    /// The answer is handed back to [`settle`](Self::settle) with the
    /// request's outcome, which is how a late answer is told from the
    /// trial's.
    pub fn admit(&mut self, trip: &Trip, now: Timestamp) -> Admission {
        let now = instant_ms(now);
        let Some(open_until) = self.open_until else {
            return Admission::of(AdmissionKind::Closed, now);
        };
        if now < open_until {
            return Admission::of(AdmissionKind::Open, open_until);
        }
        if let Some(trial_until) = self.trial_until
            && now < trial_until
        {
            return Admission::of(AdmissionKind::Trying, trial_until);
        }
        let lease = millis(trip.trial).max(1);
        let until = now.saturating_add(lease).min(MOST_INSTANT_MS);
        self.trial_until = Some(until);
        Admission::of(AdmissionKind::Trial, until)
    }

    /// What the request `admission` let through came to, `now`, as `trip`
    /// says. `draw` moves the pause where the breaker opens and the trip's
    /// pause is jittered, as [`Backoff::wait`](crate::Backoff::wait) takes
    /// it. An admission that refused the request changes nothing: that
    /// request was never sent.
    pub fn settle(
        &mut self,
        trip: &Trip,
        admission: Admission,
        outcome: Outcome,
        now: Timestamp,
        draw: Option<u16>,
    ) {
        if !admission.admitted() {
            return;
        }
        let now = instant_ms(now);
        let trial = self.is_trial(admission);
        match outcome {
            Outcome::Answered => *self = Self::CLOSED,
            Outcome::Untold => self.give_back(trial),
            // A wait of no time asks for none: the service may be asked
            // again at once, so nothing is paused, and the trial it was is
            // handed on.
            Outcome::Throttled(Some(named)) if millis(named) == 0 => self.give_back(trial),
            Outcome::Throttled(named) => {
                let named = named.map(|named| named.min(trip.longest()));
                if trial || self.open_until.is_none() {
                    let pause = named.unwrap_or_else(|| trip.pause.wait(self.trips, draw));
                    self.open(now, pause);
                } else if let Some(named) = named {
                    self.extend(now, named);
                }
            }
            Outcome::Failed(target) => {
                // A breaker that is open acts on what a late failure says
                // already.
                if self.open_until.is_some() && !trial {
                    return;
                }
                if target.is_some() && target == self.target {
                    self.give_back(trial);
                    return;
                }
                self.failures = self.failures.saturating_add(1);
                self.target = target;
                if trial || self.failures >= trip.failures.max(1) {
                    self.open(now, trip.pause.wait(self.trips, draw));
                }
            }
        }
    }

    /// How many failures were counted in a row.
    #[must_use]
    pub const fn failures(&self) -> u32 {
        self.failures
    }

    /// How many times it opened in a row, with no success in between: the
    /// next pause is the pause's wait after this many.
    #[must_use]
    pub const fn trips(&self) -> u32 {
        self.trips
    }

    /// When its pause ends, where it opened: nothing where it is closed.
    /// Past it, it is half-open. An instant past the latest a timestamp
    /// holds, at the end of the year 9999, is the last whole millisecond
    /// one holds; [`open_until_ms`](Self::open_until_ms) says it exactly.
    #[must_use]
    pub fn open_until(&self) -> Option<Timestamp> {
        self.open_until.map(at_ms)
    }

    /// When its pause ends, in milliseconds since 1970, as it is kept:
    /// exact up to [`MOST_INSTANT_MS`], past the latest year a timestamp
    /// holds, as every language reads it.
    #[must_use]
    pub const fn open_until_ms(&self) -> Option<u64> {
        self.open_until
    }

    /// When the trial that holds it stops holding it, where one was let
    /// through, held to the latest instant a timestamp holds, as
    /// [`open_until`](Self::open_until) is.
    #[must_use]
    pub fn trial_until(&self) -> Option<Timestamp> {
        self.trial_until.map(at_ms)
    }

    /// When the trial that holds it stops holding it, in milliseconds since
    /// 1970, as it is kept, exact as
    /// [`open_until_ms`](Self::open_until_ms) is.
    #[must_use]
    pub const fn trial_until_ms(&self) -> Option<u64> {
        self.trial_until
    }

    /// What the last counted failure was about, where it was about anything.
    #[must_use]
    pub const fn target(&self) -> Option<Target> {
        self.target
    }

    /// Whether `admission` let through the trial that holds the breaker:
    /// one whose hold has not been taken over, or given up by the breaker
    /// closing. Every trial holds it until a later instant than the one
    /// before, so the instant tells them apart.
    fn is_trial(&self, admission: Admission) -> bool {
        admission.kind == AdmissionKind::Trial && self.trial_until == Some(admission.until)
    }

    /// Lets the next request go as the trial, where `trial` held it.
    const fn give_back(&mut self, trial: bool) {
        if trial {
            self.trial_until = None;
        }
    }

    /// Opens it for `pause` from `now`, where it was closed or its trial
    /// came to this: a trial that did holds it no longer, and a closed
    /// breaker holds none.
    fn open(&mut self, now: u64, pause: Duration) {
        self.trial_until = None;
        self.extend(now, pause);
        self.trips = self.trips.saturating_add(1);
    }

    /// Keeps it open for `pause` from `now`, or for the pause it is in
    /// where that ends later: a pause is never cut short. A trial that is
    /// out keeps holding it, so that no second goes while its answer may
    /// still come.
    fn extend(&mut self, now: u64, pause: Duration) {
        let until = now.saturating_add(millis(pause)).min(MOST_INSTANT_MS);
        self.open_until = Some(self.open_until.map_or(until, |was| was.max(until)));
    }
}

/// `now` in whole milliseconds since 1970, held to the instants a breaker
/// and a bucket hold: one before 1970 is 1970. The latest timestamp, at the
/// end of the year 9999, is long before the latest instant.
///
/// Public so that a crate that keeps an instant of its own beside a
/// bucket, a window's start say, keeps it as the bucket does.
#[must_use]
pub fn instant_ms(now: Timestamp) -> u64 {
    u64::try_from(now.as_millisecond()).unwrap_or(0)
}

/// The last whole millisecond a timestamp holds, at the end of the year
/// 9999: the latest instant a breaker's and a bucket's times are written
/// as, alike in every language, since a date in JavaScript holds no finer.
const LATEST: Timestamp = Timestamp::constant(253_402_207_200, 999_000_000);

/// The instant `ms` milliseconds after 1970, or the last whole
/// millisecond a timestamp holds, at the end of the year 9999, where it is
/// later: an instant [`instant_ms`] keeps, read back.
#[must_use]
pub fn at_ms(ms: u64) -> Timestamp {
    i64::try_from(ms)
        .ok()
        .and_then(|ms| Timestamp::from_millisecond(ms).ok())
        .unwrap_or(LATEST)
}

/// Whether a breaker lets a request go, and until when it does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Admission {
    kind: AdmissionKind,
    /// When the trial's hold or the pause ends; the time it was asked
    /// where the breaker is closed.
    until: u64,
}

impl Admission {
    const fn of(kind: AdmissionKind, until: u64) -> Self {
        Self { kind, until }
    }

    /// Which way it went.
    #[must_use]
    pub const fn kind(self) -> AdmissionKind {
        self.kind
    }

    /// Whether the request may go.
    #[must_use]
    pub const fn admitted(self) -> bool {
        matches!(self.kind, AdmissionKind::Closed | AdmissionKind::Trial)
    }

    /// When a trial stops holding the breaker, where it let one through,
    /// and where it refused, when to ask again: when the pause or the
    /// trial's hold ends. Nothing where the breaker is closed. An instant
    /// past the latest a timestamp holds, at the end of the year 9999, is
    /// the last whole millisecond one holds; [`until_ms`](Self::until_ms)
    /// says it exactly.
    #[must_use]
    pub fn until(self) -> Option<Timestamp> {
        self.until_ms().map(at_ms)
    }

    /// The same instant in milliseconds since 1970, exact up to
    /// [`MOST_INSTANT_MS`], as the breaker keeps it and every language
    /// reads it: a pause held to the latest instant ends long after the
    /// latest year a timestamp holds.
    #[must_use]
    pub const fn until_ms(self) -> Option<u64> {
        match self.kind {
            AdmissionKind::Closed => None,
            _ => Some(self.until),
        }
    }
}

/// Which way an [`Admission`] went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AdmissionKind {
    /// Let through: the breaker is closed.
    Closed,
    /// Let through as the one trial of a half-open breaker.
    Trial,
    /// Refused: the breaker is open, and its pause not over.
    Open,
    /// Refused: the breaker is half-open, and another request is its trial.
    Trying,
}

impl AdmissionKind {
    /// Every kind, letting through first.
    pub const ALL: [Self; 4] = [Self::Closed, Self::Trial, Self::Open, Self::Trying];

    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Closed => "closed",
            Self::Trial => "trial",
            Self::Open => "open",
            Self::Trying => "trying",
        }
    }
}

/// What a request a breaker let through came to, as the breaker counts it.
///
/// Which answers are which is the caller's to say, who knows the service:
/// `lunarlight-pace` reads an HTTP answer this way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Outcome {
    /// The service answered, whatever it answered, short of a failure or a
    /// rate limit.
    Answered,
    /// The service failed, about the target where there was one.
    Failed(Option<Target>),
    /// The service refused it for its rate limit, naming how long to wait
    /// where it did.
    Throttled(Option<Duration>),
    /// The request was never sent, or was given up before it was answered:
    /// it says nothing of the service.
    Untold,
}

impl Outcome {
    /// A failure about the target `name` stands for.
    #[must_use]
    pub fn failed_about(name: &str) -> Self {
        Self::Failed(Some(Target::of(name)))
    }

    /// The outcome's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Answered => "answered",
            Self::Failed(_) => "failed",
            Self::Throttled(_) => "throttled",
            Self::Untold => "untold",
        }
    }
}

/// A breaker as it is kept: every instant a number of milliseconds since
/// 1970, and what is not there `null`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    failures: u32,
    trips: u32,
    open_until_ms: Option<u64>,
    trial_until_ms: Option<u64>,
    target: Option<u32>,
}

impl From<Breaker> for Kept {
    fn from(breaker: Breaker) -> Self {
        Self {
            failures: breaker.failures,
            trips: breaker.trips,
            open_until_ms: breaker.open_until,
            trial_until_ms: breaker.trial_until,
            target: breaker.target.map(Target::get),
        }
    }
}

/// A kept breaker read from an object alone. A struct that derives
/// `Deserialize` takes one from an array as well, its items read as the
/// fields in order, where the TypeScript package asks for an object; a kept
/// breaker holds nothing but numbers, so an object at its top is all that is
/// asked of it.
struct Object(Kept);

impl<'de> Deserialize<'de> for Object {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(Members).map(Object)
    }
}

/// What reads a kept breaker's members, and nothing else.
struct Members;

impl<'de> Visitor<'de> for Members {
    type Value = Kept;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a breaker as it is kept, an object")
    }

    fn visit_map<A: MapAccess<'de>>(self, members: A) -> Result<Kept, A::Error> {
        Kept::deserialize(MapAccessDeserializer::new(members))
    }
}

impl TryFrom<Object> for Breaker {
    type Error = Later;

    fn try_from(Object(kept): Object) -> Result<Self, Later> {
        let held = |ms: Option<u64>| match ms {
            Some(ms) if ms > MOST_INSTANT_MS => Err(Later(ms)),
            ms => Ok(ms),
        };
        Ok(Self {
            failures: kept.failures,
            trips: kept.trips,
            open_until: held(kept.open_until_ms)?,
            trial_until: held(kept.trial_until_ms)?,
            target: kept.target.map(Target::hashed),
        })
    }
}

/// An instant later than a breaker holds, read from a kept one.
#[derive(Debug)]
struct Later(u64);

impl fmt::Display for Later {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} milliseconds since 1970 is later than a breaker holds, {MOST_INSTANT_MS}",
            self.0
        )
    }
}

#[cfg(test)]
mod tests;
