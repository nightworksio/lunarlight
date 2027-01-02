//! What an answer says of the service: the one reading a [`Retry`] and a
//! [`Breaking`] both take theirs from.
//!
//! [`Retry`]: crate::Retry
//! [`Breaking`]: crate::Breaking

use std::time::Duration;

use lunarlight_http::{Response, status};

use crate::hint::Hint;

/// What an answer says, as [`heard`] reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Said {
    /// Refused for the rate limit, naming its wait or not.
    Limited {
        /// The wait it names.
        wait: Option<Duration>,
        /// Whether a hint read the refusal in its body. A service that
        /// refuses that way names no reset, so a refusal it names no wait
        /// for is backed off, where one its status says is not asked again.
        in_body: bool,
    },
    /// A failure of the server's own that may pass, or a `408`, naming its
    /// wait or not.
    Failing(Option<Duration>),
    /// A `403` that refuses the credential, which no wait cures.
    Forbidden,
    /// Any other answer: the service answered.
    Answered,
}

/// What `response` says, reading a refusal for the rate limit and the wait
/// it names from its body through `hints`, and when its rate limit resets
/// where `reset` says to.
///
/// A refusal for the rate limit is any answer a hint reads as one, a `429`,
/// a `403` that `http` reads as one, naming a wait or no requests left, and
/// a `403` whose wait a hint reads. It names its wait as the first of the
/// hints that reads one, its `Retry-After`, or, where `reset`, when the
/// limit resets. Any other `403` refuses the credential. A failure of the
/// server's own, any of the 500s but `501`, which says the server does not
/// do what was asked, and a `408`, the server giving up a request that was
/// slow to arrive, may pass, and name their wait as a hint or their
/// `Retry-After` does.
pub(crate) fn heard(response: &Response, hints: &[Hint], reset: bool) -> Said {
    let hinted = || hints.iter().find_map(|hint| hint.read(response));
    let named = || hinted().or_else(|| response.retry_after());
    let limited = |in_body| Said::Limited {
        wait: named().or_else(|| reset.then(|| response.rate_limit_reset()).flatten()),
        in_body,
    };
    if hints.iter().any(|hint| hint.limits(response)) {
        return limited(true);
    }
    if response.rate_limited() {
        return limited(false);
    }
    match response.status {
        status::FORBIDDEN => hinted().map_or(Said::Forbidden, |wait| Said::Limited {
            wait: Some(wait),
            in_body: false,
        }),
        status if failing(status) => Said::Failing(named()),
        _ => Said::Answered,
    }
}

/// Whether `status` is a failure that may pass: any of the 500s but `501`,
/// which says the server does not do what was asked, and a `408`.
fn failing(status: u16) -> bool {
    status == status::REQUEST_TIMEOUT
        || ((status::SERVER_ERROR..600).contains(&status) && status != status::NOT_IMPLEMENTED)
}

#[cfg(test)]
mod tests;
