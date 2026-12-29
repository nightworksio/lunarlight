//! Why a session's id is not drawn, its key not read, or a request refused.

use lunarlight_rand::RandomError;
use lunarlight_said::Message;

use crate::messages;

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

impl Kind {
    fn message(self) -> Message<'static> {
        match self {
            Self::CrossOrigin => messages::refused_cross_origin(),
            Self::FormToken => messages::refused_form_token(),
            Self::BadKey => messages::unmade_bad_key(),
            Self::BadOrigin => messages::unmade_bad_origin(),
            Self::Unrandom => lunarlight_said::refused::unrandom().into(),
        }
    }
}

lunarlight_said::says!(Kind);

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

impl Error {
    fn message(&self) -> Message<'_> {
        match &self.cause {
            Some(error) => lunarlight_said::refused::unrandom_because(error).into_owned(),
            None => self.reason.message(),
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause
            .as_ref()
            .map(|error| error as &(dyn std::error::Error + 'static))
    }
}

#[cfg(test)]
mod tests;
