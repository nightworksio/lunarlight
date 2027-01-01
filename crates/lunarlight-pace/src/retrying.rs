//! A client that sends a request again where it failed in a way that may
//! pass.

use std::fmt;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use lunarlight_backoff::Jitter;
use lunarlight_clock::{Clock, Timer};
use lunarlight_http::{Http, HttpError, Request, Response};
use lunarlight_rand::{Random, draw};

use crate::hint::Hint;
use crate::retry::{Decision, Retry, Wait};

/// Any [`Http`], sending a request again where it failed in a way that may
/// pass, as a [`Retry`] says.
///
/// Only a request that [`repeats`](Request::repeats) is sent again: a
/// `GET` or a `HEAD`, or one the caller said is
/// [`repeatable`](Request::repeatable).
/// Any other is sent once, because sending it twice may do twice what it
/// asks. One built with [`once`](Self::once) sends every request once, and
/// needs no timer to.
///
/// A wait is waited through a [`Timer`], and a deadline, where one is set
/// with [`until`](Self::until), or read again before each wait from a
/// source the caller shares with [`until_read`](Self::until_read), is
/// read on a [`Clock`]: no wait is taken that would end at or past it,
/// and the answer the request had is the answer, so the run is told why
/// the request failed rather than that it ran out of time.
///
/// One built with [`without_clock`](Self::without_clock) or
/// [`deciding_without_clock`](Self::deciding_without_clock) holds
/// [`NoClock`] in place of a clock, for a host that sets no deadline: it
/// waits through its timer as any other does, and has no `until` or
/// `until_read`, so a deadline cannot be set on it.
///
/// The deadline bounds the waits, not the sending. A request is sent for
/// as long as the client takes to answer it, the first one and one sent
/// again after a wait that ended in time alike, so a run ends past its
/// deadline by up to as long as one request takes. The client's own
/// timeout is what bounds that, and a run that must end by a time is
/// given a client whose timeout fits in what is left of it.
///
/// A caller with a rule of its own makes one with
/// [`deciding`](Self::deciding), and its [`Decision`] is asked in place of
/// a `Retry`'s, of every sending, with all else as it is.
///
/// A wait it chose itself, where the answer named none, is moved at random
/// where it is [`jittered`](Self::jittered), so that clients that failed
/// together do not all ask again together. Without it, each wait is the
/// one [`Retry`] answers, the same every time.
///
/// Where nothing answered the last time, the [`HttpError`] says how many
/// times the request was sent, through
/// [`attempts`](HttpError::attempts): one that did not answer once may have
/// been busy, and one that did not answer three times is down.
///
/// # With a pace
///
/// Put this outside a [`Pace`](crate::Pace) and an [`AtOnce`](crate::AtOnce),
/// as `Retrying::new(AtOnce::new(Pace::new(client, …), most), …)`: then
/// each sending waits its turn, takes a place and counts against the
/// budget, as every request on the wire does, and a request waiting to be
/// sent again holds no place. A request the budget refuses is not sent
/// again.
///
/// A run under way that shares a client with others keeps a `Retrying` of
/// its own around a borrowed client, with its own deadline. Where the runs
/// share one `Retrying` instead, it reads the earliest deadline of those
/// under way through [`until_read`](Self::until_read).
///
/// # Example
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_http::{Headers, Http, Method, Request, Response, UnansweredKind};
/// use lunarlight_pace::{Retry, Retrying};
/// use lunarlight_testkit::{ScriptedHttp, StoppedClock, StoppedTimer};
///
/// # lunarlight_testkit::StoppedTimer::default().ran(async {
/// let notes = "https://api.example/notes";
/// let http = ScriptedHttp::default()
///     .failing(Method::Get, notes, UnansweredKind::Unconnected)
///     .answering(Method::Get, notes, Response::new(503, Headers::new(), ""))
///     .answering(Method::Get, notes, Response::new(200, Headers::new(), "[]"));
/// let clock = StoppedClock::default();
/// let timer = StoppedTimer::new(&clock);
/// let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD);
///
/// let get = Request::new(Method::Get, notes.into());
/// let answer = timer.run(retrying.send(get)).await;
/// assert_eq!(answer.map(|response| response.status), Ok(200));
/// // A second, then two, before each time it was sent again.
/// assert_eq!(timer.waits(), [Duration::from_secs(1), Duration::from_secs(2)]);
/// assert!(http.finish().is_ok());
/// # }).unwrap();
/// ```
#[derive(Debug)]
pub struct Retrying<H, C, T> {
    client: H,
    time: Option<Time<C, T>>,
    decision: Deciding,
    hints: Vec<Hint>,
    deadline: Deadline,
    jitter: Option<Jittering>,
}

/// What a [`Retrying`] holds in place of a clock where its host sets no
/// deadline, as [`Retrying::without_clock`] makes one.
///
/// A clock is read only to hold a wait to a deadline, so a host that sets
/// none has no clock to give. This is no [`Clock`], so a `Retrying` that
/// holds it has no [`until`](Retrying::until) or
/// [`until_read`](Retrying::until_read): a deadline it could not read is
/// refused where the code is built, not passed over while it runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoClock;

/// The most times a [`Retrying`] sends one request, the first included,
/// whatever its decision answers: the last answer is then the answer.
///
/// A [`Retry`] keeps its own count, which is far below it. A rule of the
/// caller's own need not, and one that never answers that a request is not
/// sent again, under no deadline, would send it without end. A hundred is
/// more than any rule that waits between sendings asks for.
pub const MOST_SENDINGS: u32 = 100;

/// What a wait is read and waited on: the clock a deadline is read on and
/// the timer that waits.
#[derive(Debug)]
struct Time<C, T> {
    clock: C,
    timer: T,
}

/// What decides whether a request is sent again: a `Retry`, held as it is
/// so that one is made in a `const fn`, or the caller's own rule.
enum Deciding {
    /// A `Retry`.
    Retry(Retry),
    /// The caller's rule.
    Own(Box<dyn Decision + Send + Sync>),
}

impl Deciding {
    /// What the decision answers for the sending numbered `sent`.
    fn decide(
        &self,
        sent: u32,
        answer: &Result<Response, HttpError>,
        hints: &[Hint],
    ) -> Option<Wait> {
        match self {
            Self::Retry(retry) => retry.decide(sent, answer, hints),
            Self::Own(decision) => decision.decide(sent, answer, hints),
        }
    }
}

/// A `Retry` is shown as it is, and a rule of the caller's as one and
/// nothing more.
impl fmt::Debug for Deciding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Retry(retry) => retry.fmt(f),
            Self::Own(_) => f.debug_struct("Decision").finish_non_exhaustive(),
        }
    }
}

/// When the run must end, where it must.
enum Deadline {
    /// It need not.
    None,
    /// At this moment.
    At(Timestamp),
    /// When the caller's source says, read again before each wait.
    Read(Box<dyn Fn() -> Option<Timestamp> + Send + Sync>),
}

impl Deadline {
    /// The moment the run must end by, as it stands now.
    fn now(&self) -> Option<Timestamp> {
        match self {
            Self::None => None,
            Self::At(deadline) => Some(*deadline),
            Self::Read(source) => source(),
        }
    }
}

/// A source is shown as a source and nothing more.
impl fmt::Debug for Deadline {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("None"),
            Self::At(deadline) => f.debug_tuple("At").field(deadline).finish(),
            Self::Read(_) => f.debug_tuple("Read").finish_non_exhaustive(),
        }
    }
}

/// A share to move waits by, and the source that draws each move.
struct Jittering {
    jitter: Jitter,
    random: Box<dyn Random + Send>,
}

/// The source is shown as a source and nothing more.
impl fmt::Debug for Jittering {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Jittering")
            .field("jitter", &self.jitter)
            .finish_non_exhaustive()
    }
}

impl<H, C, T> Retrying<H, C, T> {
    /// `client`, sending again as `retry` says, reading the time from
    /// `clock` and waiting through `timer`.
    #[must_use]
    pub const fn new(client: H, clock: C, timer: T, retry: Retry) -> Self {
        Self {
            client,
            time: Some(Time { clock, timer }),
            decision: Deciding::Retry(retry),
            hints: Vec::new(),
            deadline: Deadline::None,
            jitter: None,
        }
    }

    /// `client`, sending again as `decision` says in place of a [`Retry`],
    /// reading the time from `clock` and waiting through `timer`: for a
    /// caller with a rule of its own, which it runs over every sending.
    ///
    /// All else is as for [`new`](Self::new): only a request that repeats
    /// is sent again, no wait is taken past the deadline, a wait the
    /// decision chose is moved where it is [`jittered`](Self::jittered),
    /// and no request is sent more than [`MOST_SENDINGS`] times.
    /// Where nothing answered the last time, the [`HttpError`] says how
    /// many times the request was sent.
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use lunarlight_http::{Headers, Http, HttpError, Method, Request, Response};
    /// use lunarlight_pace::{Decision, Hint, Retry, Retrying, Wait};
    /// use lunarlight_testkit::{ScriptedHttp, StoppedClock, StoppedTimer};
    ///
    /// /// `Retry`'s rule, but for an answer too long to read.
    /// struct ReadAnswers(Retry);
    ///
    /// impl Decision for ReadAnswers {
    ///     fn decide(
    ///         &self,
    ///         sent: u32,
    ///         answer: &Result<Response, HttpError>,
    ///         hints: &[Hint],
    ///     ) -> Option<Wait> {
    ///         match answer {
    ///             Ok(response) if response.body.is_none() => None,
    ///             _ => self.0.decide(sent, answer, hints),
    ///         }
    ///     }
    /// }
    ///
    /// # lunarlight_testkit::StoppedTimer::default().ran(async {
    /// let notes = "https://api.example/notes";
    /// let busy = Response::new(503, Headers::new(), "a page of apology");
    /// let http = ScriptedHttp::default()
    ///     .answering(Method::Get, notes, busy.clone())
    ///     .answering(Method::Get, notes, busy.within(4));
    /// let clock = StoppedClock::default();
    /// let timer = StoppedTimer::new(&clock);
    /// let retrying = Retrying::deciding(&http, &clock, &timer, ReadAnswers(Retry::STANDARD));
    ///
    /// // A `503` it read is asked again, and one too long to read is not.
    /// let answer = timer.run(retrying.send(Request::new(Method::Get, notes.into()))).await;
    /// assert_eq!(answer.map(|response| response.body), Ok(None));
    /// assert_eq!(timer.waits(), [Duration::from_secs(1)]);
    /// assert!(http.finish().is_ok());
    /// # }).unwrap();
    /// ```
    #[must_use]
    pub fn deciding(
        client: H,
        clock: C,
        timer: T,
        decision: impl Decision + Send + Sync + 'static,
    ) -> Self {
        Self {
            client,
            time: Some(Time { clock, timer }),
            decision: Deciding::Own(Box::new(decision)),
            hints: Vec::new(),
            deadline: Deadline::None,
            jitter: None,
        }
    }

    /// `client`, sending each request once, with nothing to wait with: it
    /// needs neither a clock nor a timer, and [`Retry::NEVER`] is its
    /// retry.
    ///
    /// It is what a caller builds where its host gives it no timer, of the
    /// type it builds where the host gives one, so that the two are told
    /// apart where the host is read and nowhere else. It takes no wait, so
    /// it reads no hint, deadline or draw it is given. Where nothing else
    /// names its clock and timer, a caller names them: any will do, as
    /// neither is asked.
    ///
    /// ```
    /// use lunarlight_clock::DynTimer;
    /// use lunarlight_http::{Headers, Http, Method, Request, Response};
    /// use lunarlight_pace::{Retry, Retrying};
    /// use lunarlight_testkit::{ScriptedHttp, StoppedClock};
    ///
    /// # lunarlight_testkit::StoppedTimer::default().ran(async {
    /// let notes = "https://api.example/notes";
    /// let http = ScriptedHttp::default()
    ///     .answering(Method::Get, notes, Response::new(503, Headers::new(), ""));
    /// let clock = StoppedClock::default();
    /// // The host gives no timer.
    /// let timer: Option<&dyn DynTimer> = None;
    /// let retrying = match timer {
    ///     Some(timer) => Retrying::new(&http, &clock, timer, Retry::STANDARD),
    ///     None => Retrying::once(&http),
    /// };
    /// let answer = retrying.send(Request::new(Method::Get, notes.into())).await;
    /// assert_eq!(answer.map(|response| response.status), Ok(503));
    /// assert!(http.finish().is_ok());
    /// # }).unwrap();
    /// ```
    #[must_use]
    pub const fn once(client: H) -> Self {
        Self {
            client,
            time: None,
            decision: Deciding::Retry(Retry::NEVER),
            hints: Vec::new(),
            deadline: Deadline::None,
            jitter: None,
        }
    }

    /// The same, reading a wait an answer's body names where `hint` says,
    /// after any hints it already reads.
    #[must_use]
    pub fn hinted(mut self, hint: Hint) -> Self {
        self.hints.push(hint);
        self
    }

    /// The same, moving each wait it chose itself as `jitter` says, by two
    /// bytes drawn from `random` for each.
    ///
    /// The moved wait is still never longer than the
    /// [`longest`](Retry::longest), or the longest a [`Wait::Chosen`] of the
    /// caller's decision names, and is held to the deadline as any wait
    /// is. A draw the source cannot make leaves the wait as it was: a
    /// request is not given up for want of randomness.
    #[must_use]
    pub fn jittered(mut self, jitter: Jitter, random: impl Random + Send + 'static) -> Self {
        self.jitter = Some(Jittering {
            jitter,
            random: Box::new(random),
        });
        self
    }

    /// How long `wait` is waited: moved where it is jittered and the sender
    /// chose it, and then held to its longest.
    fn moved(&self, wait: Wait) -> Duration {
        let Wait::Chosen { after, longest } = wait else {
            return wait.after();
        };
        let drawn = self.jitter.as_ref().and_then(|jittering| {
            let drawn = draw(&*jittering.random)?;
            Some(jittering.jitter.spread(after, drawn))
        });
        drawn.unwrap_or(after).min(longest)
    }
}

impl<H, T> Retrying<H, NoClock, T> {
    /// `client`, sending again as `retry` says and waiting through
    /// `timer`, with no clock: for a host that sets no deadline.
    ///
    /// It sends and waits as one [`new`](Retrying::new) makes does, and
    /// takes every wait its retry answers, as one with no deadline set
    /// does. It has no [`until`](Retrying::until) or
    /// [`until_read`](Retrying::until_read), so the host is not asked for
    /// a clock that would never be read.
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use lunarlight_http::{Headers, Http, Method, Request, Response};
    /// use lunarlight_pace::{Retry, Retrying};
    /// use lunarlight_testkit::{ScriptedHttp, StoppedClock, StoppedTimer};
    ///
    /// # lunarlight_testkit::StoppedTimer::default().ran(async {
    /// let notes = "https://api.example/notes";
    /// let http = ScriptedHttp::default()
    ///     .answering(Method::Get, notes, Response::new(503, Headers::new(), ""))
    ///     .answering(Method::Get, notes, Response::new(200, Headers::new(), "[]"));
    /// // The fake timer moves fake time; the `Retrying` reads none of it.
    /// let timer = StoppedTimer::new(&StoppedClock::default());
    /// let retrying = Retrying::without_clock(&http, &timer, Retry::STANDARD);
    ///
    /// let answer = timer.run(retrying.send(Request::new(Method::Get, notes.into()))).await;
    /// assert_eq!(answer.map(|response| response.status), Ok(200));
    /// assert_eq!(timer.waits(), [Duration::from_secs(1)]);
    /// assert!(http.finish().is_ok());
    /// # }).unwrap();
    /// ```
    ///
    /// A deadline is refused where the code is built:
    ///
    /// ```compile_fail,E0599
    /// use jiff::Timestamp;
    /// use lunarlight_pace::{Retry, Retrying};
    /// use lunarlight_testkit::{ScriptedHttp, StoppedClock, StoppedTimer};
    ///
    /// let http = ScriptedHttp::default();
    /// let timer = StoppedTimer::new(&StoppedClock::default());
    /// let retrying =
    ///     Retrying::without_clock(&http, &timer, Retry::STANDARD).until(Timestamp::UNIX_EPOCH);
    /// ```
    #[must_use]
    pub const fn without_clock(client: H, timer: T, retry: Retry) -> Self {
        Self::new(client, NoClock, timer, retry)
    }

    /// `client`, sending again as `decision` says in place of a [`Retry`]
    /// and waiting through `timer`, with no clock: for a caller with a rule
    /// of its own whose host sets no deadline.
    ///
    /// It is to [`deciding`](Retrying::deciding) what
    /// [`without_clock`](Self::without_clock) is to [`new`](Retrying::new):
    /// it takes every wait its decision answers, and a deadline cannot be
    /// set on it.
    ///
    /// ```compile_fail,E0599
    /// use lunarlight_pace::{Retry, Retrying};
    /// use lunarlight_testkit::{ScriptedHttp, StoppedClock, StoppedTimer};
    ///
    /// let http = ScriptedHttp::default();
    /// let timer = StoppedTimer::new(&StoppedClock::default());
    /// let retrying = Retrying::deciding_without_clock(&http, &timer, Retry::STANDARD)
    ///     .until_read(|| None);
    /// ```
    #[must_use]
    pub fn deciding_without_clock(
        client: H,
        timer: T,
        decision: impl Decision + Send + Sync + 'static,
    ) -> Self {
        Self::deciding(client, NoClock, timer, decision)
    }
}

impl<H, C: Clock, T> Retrying<H, C, T> {
    /// The same, taking no wait that ends at or past `deadline`, in place
    /// of any deadline it had.
    #[must_use]
    pub fn until(mut self, deadline: Timestamp) -> Self {
        self.deadline = Deadline::At(deadline);
        self
    }

    /// The same, taking no wait that ends at or past the moment `deadline`
    /// answers, asked again before each wait, in place of any deadline it
    /// had. Where it answers nothing, the wait is not bounded.
    ///
    /// A client that runs under way share, each with a deadline of its
    /// own, is bounded by the earliest of them: the runs keep their
    /// deadlines where `deadline` reads them, and it answers the earliest,
    /// or nothing where no run under way must end. A run that starts or
    /// ends while a request waits to be sent again moves the bound of the
    /// next wait, and not of the one already taken.
    ///
    /// ```
    /// use std::sync::{Arc, Mutex};
    /// use std::time::Duration;
    ///
    /// use jiff::{SignedDuration, Timestamp};
    /// use lunarlight_http::{Headers, Http, Method, Request, Response};
    /// use lunarlight_pace::{Retry, Retrying};
    /// use lunarlight_testkit::{ScriptedHttp, StoppedClock, StoppedTimer};
    ///
    /// # lunarlight_testkit::StoppedTimer::default().ran(async {
    /// let notes = "https://api.example/notes";
    /// let busy = || Response::new(503, Headers::new(), "");
    /// let http = ScriptedHttp::default()
    ///     .answering(Method::Get, notes, busy())
    ///     .answering(Method::Get, notes, busy());
    /// let clock = StoppedClock::default();
    /// let timer = StoppedTimer::new(&clock);
    /// // The deadlines of the runs under way, which they hold and let go.
    /// let held: Arc<Mutex<Vec<Timestamp>>> = Arc::default();
    /// let earliest = Arc::clone(&held);
    /// let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD)
    ///     .until_read(move || earliest.lock().ok()?.iter().min().copied());
    ///
    /// // A run that must end two seconds from now: the second wait, of
    /// // two seconds, would end past it.
    /// let soon = Timestamp::UNIX_EPOCH.checked_add(SignedDuration::from_secs(2)).unwrap();
    /// held.lock().unwrap().push(soon);
    /// let get = Request::new(Method::Get, notes.into());
    /// let answer = timer.run(retrying.send(get)).await;
    /// assert_eq!(answer.map(|response| response.status), Ok(503));
    /// assert_eq!(timer.waits(), [Duration::from_secs(1)]);
    /// assert!(http.finish().is_ok());
    /// # }).unwrap();
    /// ```
    #[must_use]
    pub fn until_read(
        mut self,
        deadline: impl Fn() -> Option<Timestamp> + Send + Sync + 'static,
    ) -> Self {
        self.deadline = Deadline::Read(Box::new(deadline));
        self
    }

    /// Whether a wait of `wait` from now, as `clock` reads it, ends before
    /// the deadline, where there is one. A wait too long to be added to now
    /// does not.
    fn in_time(&self, clock: &C, wait: Duration) -> bool {
        let Some(deadline) = self.deadline.now() else {
            return true;
        };
        SignedDuration::try_from(wait)
            .ok()
            .and_then(|wait| clock.now().checked_add(wait).ok())
            .is_some_and(|end| end < deadline)
    }
}

impl<H: Http, C: Clock, T: Timer> Http for Retrying<H, C, T> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        self.sending(request, |clock, wait| self.in_time(clock, wait))
            .await
    }
}

/// With no clock there is no deadline, so every wait is in time.
impl<H: Http, T: Timer> Http for Retrying<H, NoClock, T> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        self.sending(request, |_, _| true).await
    }
}

impl<H: Http, C, T: Timer> Retrying<H, C, T> {
    /// What `request` came to, sent again where it repeats as the decision
    /// says, after each wait that `in_time` finds ends in time on the clock
    /// it is handed.
    async fn sending(
        &self,
        request: Request,
        in_time: impl Fn(&C, Duration) -> bool,
    ) -> Result<Response, HttpError> {
        let Some(time) = self.time.as_ref().filter(|_| request.repeats()) else {
            return self.client.send(request).await;
        };
        let mut sent = 0_u32;
        loop {
            let answer = self.client.send(request.clone()).await;
            // The sending numbered `sent` is the last where it is the most.
            let last = sent.saturating_add(1) >= MOST_SENDINGS;
            let wait = self
                .decision
                .decide(sent, &answer, &self.hints)
                .filter(|_| !last)
                .map(|wait| self.moved(wait))
                .filter(|wait| in_time(&time.clock, *wait));
            let Some(wait) = wait else {
                return match sent {
                    0 => answer,
                    _ => answer.map_err(|error| error.after(sent.saturating_add(1))),
                };
            };
            time.timer.sleep(wait).await;
            sent = sent.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod tests;
