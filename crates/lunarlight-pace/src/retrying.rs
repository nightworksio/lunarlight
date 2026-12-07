//! A client that sends a request again where it failed in a way that may
//! pass.

use std::fmt;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::{Clock, Timer};
use lunarlight_http::{Http, HttpError, Request, Response};
use lunarlight_rand::Random;

use crate::hint::Hint;
use crate::jitter::Jitter;
use crate::retry::{Retry, Wait};

/// Any [`Http`], sending a request again where it failed in a way that may
/// pass, as a [`Retry`] says.
///
/// Only a request that [`repeats`](Request::repeats) is sent again: a
/// `GET` or a `HEAD`, or one the caller said is
/// [`repeatable`](Request::repeatable).
/// Any other is sent once, because sending it twice may do twice what it
/// asks.
///
/// A wait is waited through a [`Timer`], and a deadline, where one is set
/// with [`until`](Self::until), is read on a [`Clock`]: no wait is taken
/// that would end at or past it, and the answer the request had is the
/// answer. A run that must end by a time ends by it, and is told why the
/// request failed rather than that it ran out of time.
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
/// its own around a borrowed client, with its own deadline.
///
/// # Example
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_http::{Headers, Http, Method, Request, Response, UnansweredKind};
/// use lunarlight_pace::{Retry, Retrying};
/// use lunarlight_testkit::{FakeClock, FakeTimer, ScriptedHttp};
///
/// # let mut test = std::pin::pin!(async {
/// let notes = "https://api.example/notes";
/// let http = ScriptedHttp::default()
///     .failing(Method::Get, notes, UnansweredKind::TimedOut)
///     .answering(Method::Get, notes, Response::new(503, Headers::new(), ""))
///     .answering(Method::Get, notes, Response::new(200, Headers::new(), "[]"));
/// let clock = FakeClock::default();
/// let timer = FakeTimer::new(&clock);
/// let retrying = Retrying::new(&http, &clock, &timer, Retry::STANDARD);
///
/// let get = Request::new(Method::Get, notes.into());
/// let answer = timer.run(retrying.send(get)).await;
/// assert_eq!(answer.map(|response| response.status), Ok(200));
/// // A second, then two, before each time it was sent again.
/// assert_eq!(timer.waits(), [Duration::from_secs(1), Duration::from_secs(2)]);
/// assert!(http.finish().is_ok());
/// # });
/// # let mut context = std::task::Context::from_waker(std::task::Waker::noop());
/// # while test.as_mut().poll(&mut context).is_pending() {}
/// ```
#[derive(Debug)]
pub struct Retrying<H, C, T> {
    client: H,
    clock: C,
    timer: T,
    retry: Retry,
    hints: Vec<Hint>,
    deadline: Option<Timestamp>,
    jitter: Option<Jittering>,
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
            clock,
            timer,
            retry,
            hints: Vec::new(),
            deadline: None,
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

    /// The same, taking no wait that ends at or past `deadline`.
    #[must_use]
    pub const fn until(mut self, deadline: Timestamp) -> Self {
        self.deadline = Some(deadline);
        self
    }

    /// The same, moving each wait it chose itself as `jitter` says, by two
    /// bytes drawn from `random` for each.
    ///
    /// The moved wait is still never longer than the
    /// [`longest`](Retry::longest), and is held to the deadline as any wait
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
    /// chose it.
    fn moved(&self, wait: Wait) -> Duration {
        let Some(jittering) = self.jitter.as_ref().filter(|_| !wait.named) else {
            return wait.after;
        };
        let mut draw = [0; 2];
        match jittering.random.fill(&mut draw) {
            Ok(()) => jittering
                .jitter
                .spread(wait.after, u16::from_be_bytes(draw))
                .min(self.retry.longest),
            Err(_) => wait.after,
        }
    }
}

impl<H, C: Clock, T> Retrying<H, C, T> {
    /// Whether a wait of `wait` from now ends before the deadline, where
    /// there is one. A wait too long to be added to now does not.
    fn in_time(&self, wait: Duration) -> bool {
        let Some(deadline) = self.deadline else {
            return true;
        };
        SignedDuration::try_from(wait)
            .ok()
            .and_then(|wait| self.clock.now().checked_add(wait).ok())
            .is_some_and(|end| end < deadline)
    }
}

impl<H: Http, C: Clock, T: Timer> Http for Retrying<H, C, T> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        if !request.repeats() {
            return self.client.send(request).await;
        }
        let mut sent = 0_u32;
        loop {
            let answer = self.client.send(request.clone()).await;
            let wait = self
                .retry
                .decide(sent, &answer, &self.hints)
                .map(|wait| self.moved(wait))
                .filter(|wait| self.in_time(*wait));
            let Some(wait) = wait else {
                return match sent {
                    0 => answer,
                    _ => answer.map_err(|error| error.after(sent.saturating_add(1))),
                };
            };
            self.timer.sleep(wait).await;
            sent = sent.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod tests;
