//! A client that stops asking a service that keeps failing.

use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use jiff::Timestamp;
use lunarlight_backoff::{Admission, AdmissionKind, Breaker, Outcome, Target, Trip};
use lunarlight_clock::Clock;
use lunarlight_http::{Http, HttpError, Request, Response, UnansweredKind};
use lunarlight_rand::{Random, draw};
use lunarlight_said::Message;

use crate::hint::Hint;
use crate::kept::{Kept, KeptError};
use crate::messages;
use crate::said::{Said, heard};

/// How many times a change to a breaker is tried where another process
/// changed it first. A change that keeps losing is to a breaker that many
/// change at once, and the store is taken as unable to keep it.
pub(crate) const MOST_TRIES: usize = 8;

/// Any [`Http`], asking a service through a [`Breaker`]: after the
/// [`Trip`]'s failures in a row it refuses every request for a pause,
/// without asking, and once a pause is over it lets one request at a time
/// through as a trial.
///
/// What an answer says of the service is [`outcome`]'s: a failure of the
/// server's own other than `501`, a `408`, a request that timed out, found
/// no connection or broke off are failures; a refusal for the rate limit,
/// as `http` or a [`Hint`] reads one, opens the breaker at once; a request
/// that was not sent because it was refused or no client sends it says
/// nothing; and every other answer closes it. A
/// failure is counted against the [`Target`] the request is about, where
/// [`targeted`](Self::targeted) says which.
///
/// A request given up as it goes, its future dropped before its answer
/// was kept, says nothing either. One that was the trial is settled so by
/// the next admission, in the one change it makes to the breaker, so the
/// next request is the trial, where it would otherwise hold the breaker
/// half-open, and refuse every request, until its hold ran out.
///
/// A refused request is an [`HttpError`] of kind
/// [`Refused`](UnansweredKind::Refused) whose reason is a [`BreakingError`],
/// which says nothing of the request; [`admit`](Self::admit) answers the
/// `BreakingError` itself, for a caller that asks before it builds a request. A
/// request no client sends, as [`Request::unsendable`] names it, is refused
/// as every client refuses it before the breaker is read, so it takes no
/// trial.
///
/// # Kept where the caller keeps it
///
/// The breaker is read from a [`Kept`] before each request and written back
/// after it, only where the store still holds what was read, so isolates
/// that share no memory share one breaker and let one trial through
/// between them. [`Held`](crate::Held) keeps one in memory, for one process.
///
/// A store that cannot be read or written refuses every request, as a
/// [`BreakingError::Unkept`]: without the breaker there is no telling whether the
/// service may be asked, and a trial let through blind may be the second.
/// A store outage is then an outage of every call through it. Where the
/// store fails after a request went, the answer is the answer; a trial it
/// was is held no longer than the trip's lease.
///
/// # In which order
///
/// Inside [`Retrying`](crate::Retrying), so that each sending is let
/// through or refused and counted, and outside [`AtOnce`](crate::AtOnce)
/// and [`Pace`](crate::Pace), so that a refused request takes no place and
/// spends no budget: `Retrying::new(Breaking::new(AtOnce::new(Pace::new(
/// client, …), most), clock, kept, trip), …)`. A request it refuses is not
/// sent again.
///
/// # Example
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_backoff::{Backoff, Trip};
/// use lunarlight_http::{Headers, Http, Method, Request, Response, UnansweredKind};
/// use lunarlight_pace::{Breaking, Held};
/// use lunarlight_testkit::{ScriptedHttp, StoppedClock};
///
/// # lunarlight_testkit::StoppedTimer::default().ran(async {
/// let notes = "https://api.example/notes";
/// let http = ScriptedHttp::default()
///     .answering(Method::Get, notes, Response::new(503, Headers::new(), ""))
///     .answering(Method::Get, notes, Response::new(503, Headers::new(), ""));
/// let clock = StoppedClock::default();
/// let trip = Trip { failures: 2, ..Trip::STANDARD };
/// let breaking = Breaking::new(&http, &clock, Held::default(), trip);
///
/// let get = || Request::new(Method::Get, notes.into());
/// assert!(breaking.send(get()).await.is_ok());
/// assert!(breaking.send(get()).await.is_ok());
/// // Two failures in a row: the third is refused, and never sent.
/// let refused = breaking.send(get()).await.unwrap_err();
/// assert_eq!(refused.unanswered(), UnansweredKind::Refused);
/// assert!(http.finish().is_ok());
/// # }).unwrap();
/// ```
pub struct Breaking<H, C, K> {
    client: H,
    clock: C,
    kept: K,
    trip: Trip,
    hints: Vec<Hint>,
    reset: bool,
    targeting: Option<Targeting>,
    random: Option<Box<dyn Random + Send>>,
    /// The trial given up as it went, where there is one, which the next
    /// admission settles as saying nothing. One is enough: the breaker is
    /// held by the last trial alone, and a request let through a closed
    /// breaker, given up, leaves nothing to settle.
    unsettled: Mutex<Option<Admission>>,
}

/// What reads the target a request is about.
type Targeting = Box<dyn Fn(&Request) -> Option<Target> + Send + Sync>;

/// The target and the source are shown as there being one, and nothing
/// more.
impl<H: fmt::Debug, C: fmt::Debug, K: fmt::Debug> fmt::Debug for Breaking<H, C, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Breaking")
            .field("client", &self.client)
            .field("clock", &self.clock)
            .field("kept", &self.kept)
            .field("trip", &self.trip)
            .field("hints", &self.hints)
            .field("reset", &self.reset)
            .field("targeted", &self.targeting.is_some())
            .field("drawing", &self.random.is_some())
            .field("unsettled", &held(&self.unsettled).is_some())
            .finish()
    }
}

impl<H, C, K> Breaking<H, C, K> {
    /// `client`, asked through the breaker `kept` keeps, as `trip` says,
    /// reading the time from `clock`.
    #[must_use]
    pub fn new(client: H, clock: C, kept: K, trip: Trip) -> Self {
        Self {
            client,
            clock,
            kept,
            trip,
            hints: Vec::new(),
            reset: true,
            targeting: None,
            random: None,
            unsettled: Mutex::new(None),
        }
    }

    /// The same, reading a refusal for the rate limit, or the wait it names,
    /// from an answer's body where `hint` says, after any hints it already
    /// reads.
    #[must_use]
    pub fn hinted(mut self, hint: Hint) -> Self {
        self.hints.push(hint);
        self
    }

    /// The same, reading when a refusal for the rate limit that names no
    /// wait in its `Retry-After` or through a [`Hint`] resets from its
    /// rate-limit fields where `reset`, as it does unless told otherwise,
    /// and pausing for no wait it names where not: as a
    /// [`Retry`](crate::Retry)'s [`reset`](crate::Retry::reset) says, which
    /// one inside it is given the same.
    #[must_use]
    pub const fn reset(mut self, reset: bool) -> Self {
        self.reset = reset;
        self
    }

    /// The same, counting a failure against the target `target` reads from
    /// its request: the site a request asks a service about, say. A failure
    /// about the target the last counted one was about is not counted
    /// again, so one broken site does not pause a service. Without it,
    /// every failure is counted.
    #[must_use]
    pub fn targeted(
        mut self,
        target: impl Fn(&Request) -> Option<Target> + Send + Sync + 'static,
    ) -> Self {
        self.targeting = Some(Box::new(target));
        self
    }

    /// The same, moving each pause by two bytes drawn from `random`, where
    /// the trip's pause is jittered. A draw the source cannot make, or no
    /// source, leaves the pause whole.
    #[must_use]
    pub fn drawing(mut self, random: impl Random + Send + 'static) -> Self {
        self.random = Some(Box::new(random));
        self
    }
}

impl<H, C: Clock, K: Kept> Breaking<H, C, K> {
    /// Whether a request may go now, with the breaker kept holding it where
    /// it is the trial; the admission is handed to [`settle`](Self::settle)
    /// once the request is answered. A [`BreakingError`] where it may not. A
    /// trial given up as it went is settled first, as saying nothing, in the
    /// same change to the breaker.
    ///
    /// # Errors
    ///
    /// Where the breaker is open, its trial is out, or the store cannot
    /// keep it.
    pub async fn admit(&self) -> Result<Admission, BreakingError> {
        // Where the store cannot keep this change, or this admission is
        // given up too, the trial is left for the admission after it.
        let given_up = Trial {
            unsettled: &self.unsettled,
            admission: held(&self.unsettled).take(),
        };
        let now = self.clock.now();
        let admission = self
            .change(|breaker| {
                if let Some(trial) = given_up.admission {
                    breaker.settle(&self.trip, trial, Outcome::Untold, now, None);
                }
                breaker.admit(&self.trip, now)
            })
            .await
            .map_err(BreakingError::Unkept)?;
        given_up.settled();
        let until = admission.until().unwrap_or(now);
        match admission.kind() {
            AdmissionKind::Open => Err(BreakingError::Open { until }),
            AdmissionKind::Trying => Err(BreakingError::Trying { until }),
            _ => Ok(admission),
        }
    }

    /// Keeps what the request `admission` let through came to.
    ///
    /// # Errors
    ///
    /// Where the store cannot keep it.
    pub async fn settle(&self, admission: Admission, outcome: Outcome) -> Result<(), KeptError> {
        let now = self.clock.now();
        let drawn = self.random.as_deref().and_then(draw);
        self.change(|breaker| breaker.settle(&self.trip, admission, outcome, now, drawn))
            .await
    }

    /// Reads the breaker, changes it as `change` says, and writes it back
    /// where it changed and the store still holds what was read; read again
    /// where another changed it first.
    async fn change<T>(&self, change: impl Fn(&mut Breaker) -> T) -> Result<T, KeptError> {
        for _ in 0..MOST_TRIES {
            let read = self.kept.read().await?;
            let mut breaker = read;
            let answer = change(&mut breaker);
            if breaker == read || self.kept.swap(read, breaker).await? {
                return Ok(answer);
            }
        }
        Err(KeptError::new(format!(
            "the breaker was changed by another each of the {MOST_TRIES} times it was read"
        )))
    }
}

impl<H: Http, C: Clock, K: Kept> Http for Breaking<H, C, K> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        if let Some(refused) = request.unsendable() {
            return Err(refused);
        }
        let target = self.targeting.as_ref().and_then(|target| target(&request));
        let admission = self
            .admit()
            .await
            .map_err(|tripped| HttpError::new(UnansweredKind::Refused, &request.url, tripped))?;
        let trial = Trial {
            unsettled: &self.unsettled,
            admission: Some(admission).filter(|going| going.kind() == AdmissionKind::Trial),
        };
        let answer = self.client.send(request).await;
        let outcome = match outcome(&answer, &self.hints, self.reset) {
            Outcome::Failed(_) => Outcome::Failed(target),
            outcome => outcome,
        };
        // The request went, and its answer is the answer: a breaker the
        // store cannot keep now refuses the next request instead.
        let _ = self.settle(admission, outcome).await;
        trial.settled();
        answer
    }
}

/// The trial a breaker may be held by until it is settled, where there is
/// one.
///
/// Let go of before that, as a request given up as it goes is, it is left
/// for the next admission to settle as saying nothing: it cannot be settled
/// as it is let go of, since the store is written by waiting.
struct Trial<'b> {
    /// Where a trial let go of is left.
    unsettled: &'b Mutex<Option<Admission>>,
    admission: Option<Admission>,
}

impl Trial<'_> {
    /// It is settled: nothing is left of it.
    fn settled(mut self) {
        self.admission = None;
    }
}

impl Drop for Trial<'_> {
    fn drop(&mut self) {
        // Each trial holds the breaker until a later instant than the one
        // before, so of two given up the later may hold it still.
        let mut unsettled = held(self.unsettled);
        *unsettled = (*unsettled)
            .into_iter()
            .chain(self.admission)
            .max_by_key(|trial| trial.until_ms());
    }
}

/// Nothing panics while it holds the trial given up, and one that was held
/// by a thread that panicked elsewhere is still right.
fn held(unsettled: &Mutex<Option<Admission>>) -> MutexGuard<'_, Option<Admission>> {
    unsettled.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What `answer` says of the service, as a [`Breaker`] counts it, reading a
/// refusal for the rate limit and the wait it names from its body through
/// `hints`, and when its rate limit resets where `reset` says to, as a
/// [`Retry`](crate::Retry) with the same `reset` reads it.
///
/// - A failure of the server's own other than `501`, which says the server
///   does not do what was asked, a `408`, and a request that timed out,
///   found no connection or broke off are failures, about no target.
/// - A refusal for the rate limit is one: a `429`, a `403` that `http`
///   reads as one or whose wait a hint reads, and any answer a hint reads
///   as refused for it. It names the wait the first hint reads, or else
///   its `Retry-After`, or, where `reset`, when its limit resets.
/// - A request that was not sent, which the egress policy or a budget
///   refused, or which no client sends as it is written, says nothing.
/// - Every other answer, a `404` or a `400` among them, says the service
///   answered.
#[must_use]
pub fn outcome(answer: &Result<Response, HttpError>, hints: &[Hint], reset: bool) -> Outcome {
    let response = match answer {
        Ok(response) => response,
        Err(error) if error.unanswered().refused_before_sending() => return Outcome::Untold,
        Err(_) => return Outcome::Failed(None),
    };
    match heard(response, hints, reset) {
        Said::Limited { wait, .. } => Outcome::Throttled(wait),
        Said::Failing(_) => Outcome::Failed(None),
        Said::Forbidden | Said::Answered => Outcome::Answered,
    }
}

/// Why a [`Breaking`] refused a request. It says nothing of the request, so
/// it can be shown and logged as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BreakingError {
    /// The breaker is open, until `until`.
    Open {
        /// When its pause ends.
        until: Timestamp,
    },
    /// The breaker is half-open, and another request is its trial.
    Trying {
        /// When that trial stops holding it, at the latest.
        until: Timestamp,
    },
    /// The store the breaker is kept in could not read or write it.
    Unkept(KeptError),
}

impl BreakingError {
    /// The kind's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Open { .. } => "open",
            Self::Trying { .. } => "trying",
            Self::Unkept(_) => "unkept",
        }
    }
}

impl BreakingError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Open { until } => messages::breaker_open(&until.to_string()).into_owned(),
            Self::Trying { until } => messages::breaker_trying(&until.to_string()).into_owned(),
            Self::Unkept(error) => messages::breaker_unkept(error),
        }
    }
}

lunarlight_said::says!(BreakingError);

impl std::error::Error for BreakingError {}

#[cfg(test)]
mod tests;
