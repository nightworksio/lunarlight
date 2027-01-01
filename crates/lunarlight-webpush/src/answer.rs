//! What a push service answered a push.

use std::time::Duration;

use lunarlight_http::{Refusal, Response};

/// A push service's answer to a push, read from its status and headers
/// (RFC 8030, RFC 8292).
///
/// A push service says why it refused in a body of its own making, a
/// different one for each service; what an application does next depends
/// on the status alone, so the body is not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Answer {
    /// The push service took the message: `201 Created`, as RFC 8030 has it
    /// answer, or any other `2xx` a service answers in its place.
    Created,
    /// The subscription is no more, `404` or `410`: the browser
    /// unsubscribed or the subscription expired, and it never comes back,
    /// so it is to be dropped and nothing sent to it again.
    Gone,
    /// The message is larger than the push service takes, `413`.
    TooLarge,
    /// The push service asks the sender to slow down, `429` or a `403` that
    /// asks for a wait or says no push is left, and to wait as long as its
    /// `Retry-After` says, where it says.
    RateLimited {
        /// How long it asks to be left alone.
        retry_after: Option<Duration>,
    },
    /// The push service refused the VAPID authorization, `401` or any other
    /// `403`: a token that expired or names another origin, or a key that is
    /// not the one the subscription was made with (RFC 8292, section 4.2). Every
    /// push with the same key is refused the same way until it is mended.
    Unauthorized,
    /// Any other status: a request the push service could not read, `400`,
    /// or a failure of its own, `5xx`, after the wait its `Retry-After`
    /// asks for, where it asks for one.
    Other {
        /// The status it answered.
        status: u16,
        /// How long it asks to be left alone.
        retry_after: Option<Duration>,
    },
}

impl Answer {
    /// The answer `response` is.
    #[must_use]
    pub fn read(response: &Response) -> Self {
        match response.refusal() {
            None => Self::Created,
            Some(Refusal::Gone) => Self::Gone,
            Some(Refusal::TooLarge) => Self::TooLarge,
            Some(Refusal::RateLimited) => Self::RateLimited {
                retry_after: response.retry_after(),
            },
            Some(Refusal::Unauthorized) => Self::Unauthorized,
            Some(_) => Self::Other {
                status: response.status,
                retry_after: response.retry_after(),
            },
        }
    }

    /// The answer's name, in `snake_case`: what a caller logs and matches
    /// on, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Gone => "gone",
            Self::TooLarge => "too_large",
            Self::RateLimited { .. } => "rate_limited",
            Self::Unauthorized => "unauthorized",
            Self::Other { .. } => "other",
        }
    }

    /// Whether the subscription is to be dropped: the push service said it
    /// is gone.
    #[must_use]
    pub const fn is_gone(self) -> bool {
        matches!(self, Self::Gone)
    }

    /// How long the push service asked to be left alone, where it asked.
    #[must_use]
    pub const fn retry_after(self) -> Option<Duration> {
        match self {
            Self::RateLimited { retry_after } | Self::Other { retry_after, .. } => retry_after,
            Self::Created | Self::Gone | Self::TooLarge | Self::Unauthorized => None,
        }
    }
}

#[cfg(test)]
mod tests;
