//! What a service's answer that is no success asks of whoever sent the
//! request, told by its status and its headers alone.
//!
//! Every client of a service reads a refusal the same way before it reads
//! the service's own words for it: a `401` is a credential to look at, a
//! `429` a wait, a `503` a service that cannot answer now. A client that
//! knows a service's words reads them first, and falls back on this where
//! the service names none it knows: a `429` that the service's body calls a
//! spent budget is a quota to its client, and a rate limit to anyone else.

use std::fmt;

use crate::Response;
use crate::status;

/// The kind of refusal a service's answer is, by its status and headers.
///
/// Each kind is cured by someone else, or by something else: the
/// credential's owner, money, a wait, a smaller request, another target,
/// the service, or a change to the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Refusal {
    /// `401`, or a `403` that asks for no wait and leaves requests: the
    /// credential is not taken, or may not do what is asked.
    Unauthorized,
    /// `402`: the account has spent what it may, or has no credit left. A
    /// wait does not cure it.
    Quota,
    /// `429`, or a `403` that asks for a wait or says no request is left,
    /// as [`Response::rate_limited`] reads one. A wait cures it, as long as
    /// [`Response::rate_limit_wait`] says where the service says.
    RateLimited,
    /// `503`: the service cannot answer now. A wait cures it.
    Overloaded,
    /// `413`: the request is larger than the service takes.
    TooLarge,
    /// `404` or `410`: what the request names is not there.
    Gone,
    /// `408`, or a status from `500` on but `501` and `503`: the service
    /// failed on its side, and another try may pass.
    ServerError,
    /// Any other status that is no success: the request is the caller's to
    /// change. A `501`, which no try cures, is one, and so is a redirection
    /// that was not followed.
    Rejected,
}

impl Refusal {
    /// The refusal `response` is, or nothing where it succeeded.
    pub(crate) fn of(response: &Response) -> Option<Self> {
        let code = response.status;
        let failed = code == status::REQUEST_TIMEOUT
            || (code >= status::SERVER_ERROR && code != status::NOT_IMPLEMENTED);
        if status::succeeded(code) {
            None
        } else if response.rate_limited() {
            Some(Self::RateLimited)
        } else if status::refuses_credential(code) {
            Some(Self::Unauthorized)
        } else if code == status::PAYMENT_REQUIRED {
            Some(Self::Quota)
        } else if code == status::UNAVAILABLE {
            Some(Self::Overloaded)
        } else if code == status::CONTENT_TOO_LARGE {
            Some(Self::TooLarge)
        } else if code == status::NOT_FOUND || code == status::GONE {
            Some(Self::Gone)
        } else if failed {
            Some(Self::ServerError)
        } else {
            Some(Self::Rejected)
        }
    }

    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unauthorized => "unauthorized",
            Self::Quota => "quota",
            Self::RateLimited => "rate_limited",
            Self::Overloaded => "overloaded",
            Self::TooLarge => "too_large",
            Self::Gone => "gone",
            Self::ServerError => "server_error",
            Self::Rejected => "rejected",
        }
    }

    /// Whether a wait may cure it: a rate limit, a service that cannot
    /// answer now, or one that failed on its side.
    #[must_use]
    pub const fn passes(self) -> bool {
        matches!(
            self,
            Self::RateLimited | Self::Overloaded | Self::ServerError
        )
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unauthorized => "the service refused the credential",
            Self::Quota => "the account has spent what it may",
            Self::RateLimited => "the service's rate limit was reached",
            Self::Overloaded => "the service cannot answer now",
            Self::TooLarge => "the request is larger than the service takes",
            Self::Gone => "what the request names is not there",
            Self::ServerError => "the service failed on its side",
            Self::Rejected => "the service refused the request as it is written",
        })
    }
}

#[cfg(test)]
mod tests;
