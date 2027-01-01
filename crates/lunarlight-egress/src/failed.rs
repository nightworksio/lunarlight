//! Why a request an adapter sent got no answer, said once for them all.
//!
//! An adapter knows how far a request got before it knows the address the
//! error is told of: a client's error, a host's code or the policy's own
//! clock says the one, and the request as it was asked holds the other. So
//! it carries a [`Failed`], and makes the [`HttpError`] of it where it
//! answers.

use std::fmt;

use lunarlight_http::{HttpError, UnansweredKind, UnconnectedKind};
use lunarlight_secret::SecretText;
use lunarlight_socket::SocketError;

use crate::policy::Policy;

/// How far a request got that was not answered, and why no further, in the
/// words of whoever sent it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failed {
    /// No connection was made, for why.
    Unconnected(UnconnectedKind, String),
    /// It ended otherwise.
    Ended(UnansweredKind, String),
}

impl Failed {
    /// One that was refused before it was sent, for `why`.
    pub fn refused(why: impl fmt::Display) -> Self {
        Self::Ended(UnansweredKind::Refused, why.to_string())
    }

    /// One that was given up, for the reason the policy gives:
    /// [`Policy::TOTAL_PASSED`] or [`Policy::IDLE_PASSED`].
    #[must_use]
    pub fn timed_out(why: &str) -> Self {
        Self::Ended(UnansweredKind::TimedOut, why.to_owned())
    }

    /// The error of the request to `url` that failed so.
    #[must_use]
    pub fn of(self, url: &SecretText) -> HttpError {
        match self {
            Self::Unconnected(why, reason) => HttpError::unconnecting(url, why, reason),
            Self::Ended(unanswered, reason) => HttpError::new(unanswered, url, reason),
        }
    }
}

/// That a connection to `place` did not open within the policy's `connect`,
/// so nothing of what it was for left. A request that waited for it fails with
/// it, as the error it converts into.
#[must_use]
pub fn unopened(place: &SecretText) -> SocketError {
    SocketError::unconnecting(place, UnconnectedKind::TimedOut, Policy::CONNECT_PASSED)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url() -> SecretText {
        SecretText::plain("https://api.example/")
    }

    #[test]
    fn a_failure_is_the_error_of_the_address_it_is_told_of() {
        let unconnected = Failed::Unconnected(UnconnectedKind::Untrusted, "no".to_owned());
        assert_eq!(
            unconnected.of(&url()),
            HttpError::unconnecting(&url(), UnconnectedKind::Untrusted, "no")
        );
        let broken = Failed::Ended(UnansweredKind::Broken, "cut".to_owned());
        assert_eq!(
            broken.of(&url()),
            HttpError::new(UnansweredKind::Broken, &url(), "cut")
        );
    }

    #[test]
    fn a_request_is_refused_or_given_up_for_a_reason() {
        assert_eq!(
            Failed::refused("no body"),
            Failed::Ended(UnansweredKind::Refused, "no body".to_owned())
        );
        assert_eq!(
            Failed::timed_out(Policy::IDLE_PASSED),
            Failed::Ended(UnansweredKind::TimedOut, Policy::IDLE_PASSED.to_owned())
        );
    }

    #[test]
    fn a_connection_that_did_not_open_in_time_sent_nothing() {
        let error = unopened(&url());
        assert_eq!(error.unanswered(), UnansweredKind::Unconnected);
        assert_eq!(error.unconnected(), Some(UnconnectedKind::TimedOut));
        assert!(error.to_string().contains(Policy::CONNECT_PASSED));
    }
}
