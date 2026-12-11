//! When a request that failed is sent again, and how long it waits first.

use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_http::{HttpError, Response, UnansweredKind, status};

use crate::hint::Hint;

/// How a request that may be repeated is sent again where it failed in a
/// way that may pass: how many attempts in all, and how long it waits
/// before each after the first.
///
/// What may pass is a failure of the server's own other than `501`, no
/// connection, and a connection that broke off: a service still starting,
/// a host restarting, a moment of load. A host that took the connection
/// and did not answer in time is not asked again, unless
/// [`timed_out`](Self::timed_out) says so: asking costs the whole wait
/// again, and a host too slow once is slow the next time too. A rate
/// limit passes too, once it resets: a `429`, a `403` that some services
/// answer for the same, or any answer whose body a [`Hint::rate_limited`]
/// reads as one, where the answer says when to ask again. A `429` or `403`
/// that does not say is not asked again, because asking blindly is what the
/// limit is there to stop. An answer whose body alone says it was refused
/// for the rate limit, and not for how long, is asked again as a failure
/// of the server's own is, after the doubling wait the sender chooses: the
/// services that refuse that way name no reset, and backing off is how
/// their limit is waited out.
///
/// The wait doubles each time, from [`wait`](Self::wait), so a service
/// that is struggling is asked less and less often. One that says how long
/// to wait is waited for as long as it says, where that is no longer than
/// [`longest`](Self::longest); one that asks for longer is not asked again,
/// and its answer is the answer. Where a refusal for the rate limit says
/// when to ask again in its rate-limit fields alone, by when the limit
/// resets, that is the wait unless [`reset`](Self::reset) is off.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_pace::Retry;
///
/// // Four attempts in all, a second, two and four apart.
/// let patient = Retry { attempts: 4, ..Retry::STANDARD };
/// assert_eq!(patient.wait, Duration::from_secs(1));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Retry {
    /// How many times a request is sent in all, the first included, as
    /// `lunarlight-problem`'s `Retry` counts its attempts. Neither 0 nor 1
    /// sends it again.
    pub attempts: u32,
    /// The wait before it is sent the second time, doubled before each time
    /// after.
    pub wait: Duration,
    /// The longest wait taken. A doubled wait is held to it, and an answer
    /// that asks for a longer one is not sent again.
    pub longest: Duration,
    /// Whether a request that timed out is sent again, after the doubling
    /// wait, as one that never connected is.
    ///
    /// Off unless asked for, for two reasons. The host took the request
    /// and may have acted on it before its answer was given up, so even a
    /// request that [`repeats`](lunarlight_http::Request::repeats) is
    /// sent twice only where doing it twice is harmless. And each try costs
    /// the whole wait again, so three tries of a host that hangs take three
    /// times as long to fail. A caller whose time-outs are short beside
    /// its waits, and whose service is known to drop a request now and
    /// then, turns it on.
    pub timed_out: bool,
    /// Whether a refusal for the rate limit that names no wait in its
    /// `Retry-After` or through a [`Hint`] is waited for until the limit
    /// resets, as its rate-limit fields (`RateLimit-Reset`,
    /// `X-RateLimit-Reset-After`, `X-RateLimit-Reset`) say.
    ///
    /// On unless turned off. Off, only `Retry-After` and the hints name a
    /// wait, and a refusal that names neither is one that names none: a
    /// `429` is not sent again, and a refusal in the body is backed off.
    /// It is for a service whose reset fields say when a window ends for
    /// every caller rather than when this one may ask again, and for a
    /// caller that waits only where it is told to.
    pub reset: bool,
}

impl Retry {
    /// Three attempts, the second after a second and the third after two,
    /// and a service's own wait taken up to a minute.
    ///
    /// Two, because a blip has passed by the third try and an outage has
    /// not; a minute, because a rate limit that resets within it is worth
    /// the wait for a run that is under way, and one that resets later is
    /// the run's to plan around.
    ///
    /// A request that timed out is not sent again, and a rate limit's reset
    /// is waited for: see [`timed_out`](Self::timed_out) and
    /// [`reset`](Self::reset).
    pub const STANDARD: Self = Self {
        attempts: 3,
        wait: Duration::from_secs(1),
        longest: Duration::from_mins(1),
        timed_out: false,
        reset: true,
    };

    /// Nothing sent again: one attempt.
    pub const NEVER: Self = Self {
        attempts: 1,
        ..Self::STANDARD
    };

    /// How long to wait before sending again a request whose sending
    /// numbered `sent`, the first being 0, came to `answer`, reading a wait
    /// its body names through `hints`. Nothing where it is not sent again:
    /// it succeeded or failed in a way that does not pass, it was sent as
    /// many times as these settings allow, or it asks for a longer wait than
    /// [`longest`](Self::longest).
    ///
    /// The wait the answer asks for is the first of the hints that reads
    /// one, then its `Retry-After`, then, where it refuses for the rate
    /// limit and [`reset`](Self::reset) is on, when that resets.
    #[must_use]
    pub fn again(
        &self,
        sent: u32,
        answer: &Result<Response, HttpError>,
        hints: &[Hint],
    ) -> Option<Duration> {
        self.decide(sent, answer, hints).map(|wait| wait.after)
    }

    /// The wait [`again`](Self::again) answers, and whether the answer named
    /// it or the sender chose it.
    pub(crate) fn decide(
        &self,
        sent: u32,
        answer: &Result<Response, HttpError>,
        hints: &[Hint],
    ) -> Option<Wait> {
        // The sending numbered `sent` is attempt `sent + 1`.
        if sent.saturating_add(1) >= self.attempts {
            return None;
        }
        let asked = match answer {
            Ok(response) => asked(response, hints, self.reset),
            Err(error) => match error.unanswered() {
                UnansweredKind::Unconnected | UnansweredKind::Broken => Asked::Unsaid,
                // A request that timed out would cost the whole wait again
                // and may have been acted on, so it is sent again only
                // where the caller said so.
                UnansweredKind::TimedOut if self.timed_out => Asked::Unsaid,
                // A refusal is not sent again, nor a way to go unanswered
                // this does not know: it may have been acted on.
                _ => Asked::Not,
            },
        };
        match asked {
            Asked::After(after) => (after <= self.longest).then_some(Wait { after, named: true }),
            Asked::Unsaid => Some(Wait {
                after: self.backed_off(sent),
                named: false,
            }),
            Asked::Not => None,
        }
    }

    /// The wait before the sending after the one numbered `sent`: `wait`,
    /// doubled `sent` times, and never longer than `longest`, a first wait
    /// longer than it included. Jitter is the caller's to add, through
    /// [`Retrying::jittered`](crate::Retrying::jittered), and moves the
    /// wait either way rather than below it alone.
    fn backed_off(&self, sent: u32) -> Duration {
        Backoff {
            first: self.wait.min(self.longest),
            longest: self.longest,
            jitter: false,
        }
        .wait(sent, None)
    }
}

/// How long to wait before a request is sent again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wait {
    /// The wait.
    pub(crate) after: Duration,
    /// Whether the answer named it, rather than the sender choosing it.
    pub(crate) named: bool,
}

/// What an answer asks of what would send its request again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// To be sent again after this long.
    After(Duration),
    /// To be sent again, after a wait it leaves to the sender.
    Unsaid,
    /// Not to be sent again.
    Not,
}

/// What `response` asks of a retry, reading a wait its body names through
/// `hints`, and when its rate limit resets where `reset` says to.
///
/// A rate limit names its wait, as the first of the hints that reads one,
/// its `Retry-After`, or, where `reset`, when the limit resets: a `429`
/// that names none is not asked again. A `403` is a refusal for the rate limit where `http`
/// reads it as one, naming a wait or no requests left, or where a hint
/// names a wait: one that does none of these refuses the credential, which
/// no wait cures. A failure of the server's own, and an answer of any
/// status that a hint reads as refused for the rate limit, may name its
/// wait, and is otherwise sent again after a wait the sender chooses.
fn asked(response: &Response, hints: &[Hint], reset: bool) -> Asked {
    let hinted = || hints.iter().find_map(|hint| hint.read(response));
    let limited = || {
        let named = hinted().or_else(|| response.retry_after());
        named.or_else(|| reset.then(|| response.rate_limit_reset()).flatten())
    };
    if hints.iter().any(|hint| hint.limits(response)) {
        return limited().map_or(Asked::Unsaid, Asked::After);
    }
    let wait = match response.status {
        _ if response.rate_limited() => limited(),
        status::FORBIDDEN => hinted(),
        status if failing(status) => {
            let named = hinted().or_else(|| response.retry_after());
            return named.map_or(Asked::Unsaid, Asked::After);
        }
        _ => None,
    };
    wait.map_or(Asked::Not, Asked::After)
}

/// Whether `status` is a failure of the server's own that may pass: any of
/// the 500s but `501`, which says the server does not do what was asked.
fn failing(status: u16) -> bool {
    (status::SERVER_ERROR..600).contains(&status) && status != status::NOT_IMPLEMENTED
}

#[cfg(test)]
mod tests;
