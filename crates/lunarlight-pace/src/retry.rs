//! When a request that failed is sent again, and how long it waits first.

use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_http::{HttpError, Response, UnansweredKind, status};

use crate::hint::Hint;

/// How a request that may be repeated is sent again where it failed in a
/// way that may pass: how many more times, and how long it waits before
/// each.
///
/// What may pass is a failure of the server's own other than `501`, no
/// connection, a connection that broke off, and no answer in time: a
/// service still starting, a host restarting, a moment of load. A rate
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
/// and its answer is the answer.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_pace::Retry;
///
/// // Three more tries, a second, two and four apart.
/// let patient = Retry { times: 3, ..Retry::STANDARD };
/// assert_eq!(patient.wait, Duration::from_secs(1));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Retry {
    /// How many more times a request is sent after its first.
    pub times: u32,
    /// The wait before it is sent the second time, doubled before each time
    /// after.
    pub wait: Duration,
    /// The longest wait taken. A doubled wait is held to it, and an answer
    /// that asks for a longer one is not sent again.
    pub longest: Duration,
}

impl Retry {
    /// Two more tries, the first after a second and the next after two, and
    /// a service's own wait taken up to a minute.
    ///
    /// Two, because a blip has passed by the third try and an outage has
    /// not; a minute, because a rate limit that resets within it is worth
    /// the wait for a run that is under way, and one that resets later is
    /// the run's to plan around.
    pub const STANDARD: Self = Self {
        times: 2,
        wait: Duration::from_secs(1),
        longest: Duration::from_mins(1),
    };

    /// Nothing sent again.
    pub const NEVER: Self = Self {
        times: 0,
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
    /// limit, when that resets.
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
        if sent >= self.times {
            return None;
        }
        let asked = match answer {
            Ok(response) => asked(response, hints),
            Err(error) => match error.unanswered() {
                UnansweredKind::Unconnected | UnansweredKind::Broken | UnansweredKind::TimedOut => {
                    Asked::Unsaid
                }
                // A refusal is not sent again, and neither is a way to go
                // unanswered this does not know: it may have been acted on.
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
/// `hints`.
///
/// A rate limit names its wait, as the first of the hints that reads one,
/// its `Retry-After`, or when the limit resets: a `429` that names none is
/// not asked again. A `403` is a refusal for the rate limit only where it
/// names a wait or has no requests left: one that does neither refuses the
/// credential, which no wait cures. A failure of the server's own, and an
/// answer of any status that a hint reads as refused for the rate limit,
/// may name its wait, and is otherwise sent again after a wait the sender
/// chooses.
fn asked(response: &Response, hints: &[Hint]) -> Asked {
    let named = || {
        hints
            .iter()
            .find_map(|hint| hint.read(response))
            .or_else(|| response.retry_after())
    };
    let reset = || response.rate_limit_reset();
    if hints.iter().any(|hint| hint.limits(response)) {
        return named().or_else(reset).map_or(Asked::Unsaid, Asked::After);
    }
    let wait = match response.status {
        status::TOO_MANY_REQUESTS => named().or_else(reset),
        status::FORBIDDEN => named().or_else(|| {
            (response.rate_limit_remaining() == Some(0))
                .then(reset)
                .flatten()
        }),
        status if failing(status) => return named().map_or(Asked::Unsaid, Asked::After),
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
