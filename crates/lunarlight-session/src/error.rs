//! Why a session's id is not drawn, its key not read, or a request refused.

use std::fmt;

use lunarlight_rand::RandomError;

/// What went wrong.
///
/// The first two refuse a request, which its sender is told of;
/// [`refused`](Kind::refused) tells them from the rest, which are the
/// caller's own input and the host's source of random bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The browser says another site's page sent the request.
    CrossOrigin,
    /// The request says nothing of where it was sent from, carries a
    /// session, and does not carry back its form's token.
    FormToken,
    /// A kept key is not `sha256:` and 64 lowercase hex digits.
    BadKey,
    /// An origin the application names as its own is no URL of `https` or
    /// `http` with a host.
    BadOrigin,
    /// No random bytes could be drawn for an id.
    Unrandom,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::CrossOrigin => "cross_origin",
            Self::FormToken => "form_token",
            Self::BadKey => "bad_key",
            Self::BadOrigin => "bad_origin",
            Self::Unrandom => "unrandom",
        }
    }

    /// Whether it refuses a request, which its sender is told of, rather
    /// than the caller's own input or a port that failed, which is the
    /// application's to fix.
    #[must_use]
    pub const fn refused(self) -> bool {
        matches!(self, Self::CrossOrigin | Self::FormToken)
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::CrossOrigin => "the request was sent by another site's page",
            Self::FormToken => "the request does not carry its session's form token",
            Self::BadKey => "a kept key is not `sha256:` and 64 lowercase hex digits",
            Self::BadOrigin => "an origin is no URL of https or http with a host",
            Self::Unrandom => "no random bytes could be drawn",
        })
    }
}

/// Why a session's id is not drawn, its key not read, or a request refused.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Error {
    reason: Kind,
    cause: Option<RandomError>,
}

impl Error {
    /// The error of `reason`.
    pub(crate) const fn new(reason: Kind) -> Self {
        Self {
            reason,
            cause: None,
        }
    }

    /// No random bytes were drawn, as `error` says.
    pub(crate) const fn random(error: RandomError) -> Self {
        Self {
            reason: Kind::Unrandom,
            cause: Some(error),
        }
    }

    /// What went wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.reason
    }

    /// The name of what went wrong, in `snake_case`, the same in every
    /// language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }
}

impl From<Kind> for Error {
    fn from(reason: Kind) -> Self {
        Self::new(reason)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.cause {
            Some(error) => write!(f, "{}: {error}", self.reason),
            None => fmt::Display::fmt(&self.reason, f),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause
            .as_ref()
            .map(|error| error as &(dyn std::error::Error + 'static))
    }
}

#[cfg(test)]
mod tests;
