//! Why a request could not be written, or a service's answer is no
//! translation.

use std::fmt;
use std::time::Duration;

use lunarlight_http::{Credential, HttpError, TooLong, UnansweredKind};
use lunarlight_secret::withheld::Quoted;

/// What went wrong.
///
/// None of them holds what was refused. A text may hold anything, a
/// credential pasted into it included, and a service may repeat it, so an
/// error says what kind of thing was wrong, with the status, the wait, the
/// text it is about and the service's own words, withheld, where those
/// help.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The API's base is not the URL of a host over HTTPS, or over HTTP to
    /// a host the caller allowed, with no login, query or fragment.
    BadUrl,
    /// The key or the token is empty, or holds a byte that is not printable
    /// ASCII or a space, or a space at an end, so its header cannot carry it
    /// as it is written.
    BadKey,
    /// Google's project or location is not 1 to
    /// [`MOST_NAME`](crate::MOST_NAME) of the letters, digits and marks a
    /// project's id or number and a location are written with.
    BadProject,
    /// Azure's region is not 1 to [`MOST_NAME`](crate::MOST_NAME) lowercase
    /// ASCII letters and digits.
    BadRegion,
    /// A glossary's id is not 1 to [`MOST_NAME`](crate::MOST_NAME) ASCII
    /// letters, digits, `-` and `_`; or a glossary to create has no
    /// dictionary, two of one pair of languages, a name or a term that is
    /// empty, longer than [`MOST_TERM`](crate::MOST_TERM) bytes, holds a
    /// control character or a space at an end, a source term twice, or
    /// more than [`MOST_GLOSSARY`](crate::MOST_GLOSSARY) bytes of terms.
    BadGlossary,
    /// A language's tag names no language, as a tag for private use alone
    /// does.
    BadLanguage,
    /// There is no text to translate.
    NoTexts,
    /// The service takes nothing of the kind asked for: a formality it
    /// cannot hold to, a glossary where it reads none, or a glossary of
    /// Google's in its `global` location, which holds none.
    Unsupported,
    /// There are more texts than the service takes in one request, as its
    /// [`Bounds`](crate::Bounds) say, or as it answered.
    TooMany,
    /// The texts, or one of them, are longer than the service takes in one
    /// request, as its [`Bounds`](crate::Bounds) say, or as it answered.
    TooLarge,
    /// The service refused the key or the token: none was given, it is not
    /// valid, or it may not do what was asked.
    Unauthorized,
    /// The service's rate limit was reached; a wait cures it.
    RateLimited,
    /// The account has spent what it may, or its billing is off; a wait
    /// does not cure it.
    Quota,
    /// The service cannot answer now; a wait cures it.
    Overloaded,
    /// The service translates from or to no such language, or not between
    /// the two.
    UnsupportedLanguage,
    /// What the request names, such as a glossary, is not there.
    NotFound,
    /// The service refused the request as it is written: anything it said
    /// is the caller's to change.
    Rejected,
    /// The service failed on its side.
    ServerError,
    /// The service's answer is longer than is read.
    TooLong,
    /// The service's answer nests deeper than is read.
    TooDeep,
    /// The service's answer is not the JSON its API writes, or holds
    /// another number of translations than there are texts.
    Malformed,
    /// Nothing answered, as the client's [`UnansweredKind`] says.
    Unanswered(UnansweredKind),
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::BadUrl => "bad_url",
            Self::BadKey => "bad_key",
            Self::BadProject => "bad_project",
            Self::BadRegion => "bad_region",
            Self::BadGlossary => "bad_glossary",
            Self::BadLanguage => "bad_language",
            Self::NoTexts => "no_texts",
            Self::Unsupported => "unsupported",
            Self::TooMany => "too_many",
            Self::TooLarge => "too_large",
            Self::Unauthorized => "unauthorized",
            Self::RateLimited => "rate_limited",
            Self::Quota => "quota",
            Self::Overloaded => "overloaded",
            Self::UnsupportedLanguage => "unsupported_language",
            Self::NotFound => "not_found",
            Self::Rejected => "rejected",
            Self::ServerError => "server_error",
            Self::TooLong => "too_long",
            Self::TooDeep => "too_deep",
            Self::Malformed => "malformed",
            Self::Unanswered(_) => "unanswered",
        }
    }

    /// Whether a wait may cure it: a rate limit, a service that cannot
    /// answer now, a failure on its side, and nothing that answered.
    #[must_use]
    pub const fn passes(self) -> bool {
        matches!(
            self,
            Self::RateLimited | Self::Overloaded | Self::ServerError | Self::Unanswered(_)
        )
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BadUrl => {
                "the API is not the URL of a host over HTTPS, or over HTTP to a host allowed, on its own"
            }
            Self::BadKey => Credential::REFUSED,
            Self::BadProject => "the project or the location is not one Google names",
            Self::BadRegion => "the region is not one Azure names",
            Self::BadGlossary => "the glossary is not one the service takes",
            Self::BadLanguage => "the tag names no language",
            Self::NoTexts => "there is no text to translate",
            Self::Unsupported => "the service takes nothing of the kind asked for",
            Self::TooMany => "there are more texts than the service takes at once",
            Self::TooLarge => "the texts are longer than the service takes at once",
            Self::Unauthorized => "the service refused the key",
            Self::RateLimited => "the service's rate limit was reached",
            Self::Quota => "the account has spent what it may",
            Self::Overloaded => "the service cannot answer now",
            Self::UnsupportedLanguage => "the service does not translate between these languages",
            Self::NotFound => "what the request names is not there",
            Self::Rejected => "the service refused the request as it is written",
            Self::ServerError => "the service failed on its side",
            Self::TooLong => "the service's answer is longer than is read",
            Self::TooDeep => "the service's answer nests deeper than is read",
            Self::Malformed => "the service's answer is not the JSON its API writes",
            Self::Unanswered(_) => "nothing answered",
        })
    }
}

/// Why something was refused, with what is known of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    status: Option<u16>,
    retry_after: Option<Duration>,
    text: Option<usize>,
    said: Option<Box<Quoted>>,
    long: Option<TooLong>,
    unanswered: Option<Box<HttpError>>,
}

impl Error {
    /// An error of `kind` alone, which says nothing more.
    #[must_use]
    pub const fn new(kind: Kind) -> Self {
        Self {
            kind,
            status: None,
            retry_after: None,
            text: None,
            said: None,
            long: None,
            unanswered: None,
        }
    }

    /// A refusal of `kind` the service answered with `status`.
    pub(crate) fn answered(kind: Kind, status: u16) -> Self {
        Self {
            status: Some(status),
            ..Self::new(kind)
        }
    }

    /// The same error, quoting `said` where there is anything to quote.
    pub(crate) fn saying(self, said: Option<Quoted>) -> Self {
        Self {
            said: said.map(Box::new),
            ..self
        }
    }

    /// The same error, with the wait the service asked for.
    pub(crate) fn waiting(self, retry_after: Option<Duration>) -> Self {
        Self {
            retry_after,
            ..self
        }
    }

    /// The same error, about the text at `index`.
    pub(crate) fn about(self, index: usize) -> Self {
        Self {
            text: Some(index),
            ..self
        }
    }

    /// The client's `error`: nothing answered.
    #[must_use]
    pub fn unanswered(error: HttpError) -> Self {
        let kind = Kind::Unanswered(error.unanswered());
        Self {
            unanswered: Some(Box::new(error)),
            ..Self::new(kind)
        }
    }

    /// What went wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// What went wrong, in `snake_case`: the [`name`](Kind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The status the service answered with, where that is part of the
    /// reason.
    #[must_use]
    pub const fn status(&self) -> Option<u16> {
        self.status
    }

    /// How long the service asked to be left alone, by its `Retry-After`
    /// or the reset of its rate limit, where it said.
    ///
    /// The wait is the service's own word and has no ceiling: whoever
    /// waits decides how long is too long.
    #[must_use]
    pub const fn retry_after(&self) -> Option<Duration> {
        self.retry_after
    }

    /// The place of the text that is longer than the service takes in one
    /// request on its own, which no batch can send.
    #[must_use]
    pub const fn text(&self) -> Option<usize> {
        self.text
    }

    /// The most bytes of an answer that were read, where it was longer:
    /// the limit that held, which may be less than the request asked for
    /// where an egress policy reads less.
    #[must_use]
    pub const fn most(&self) -> Option<usize> {
        TooLong::most_of(self.long)
    }

    /// What the service said of a refused request, with anything that reads
    /// as a credential withheld, cut to the characters the
    /// [`Limits`](crate::Limits) quote and withheld again.
    ///
    /// A service may repeat a text, which may hold anything, so what is
    /// quoted is the caller's to show with care.
    #[must_use]
    pub fn said(&self) -> Option<&Quoted> {
        self.said.as_deref()
    }

    /// The client's account of why nothing answered, where nothing did.
    #[must_use]
    pub fn unanswered_by(&self) -> Option<&HttpError> {
        self.unanswered.as_deref()
    }
}

/// Nothing answered: the client's error, as [`Error::unanswered`] keeps
/// it, so that [`run`](crate::run) hands it on as a call's own.
impl From<HttpError> for Error {
    fn from(error: HttpError) -> Self {
        Self::unanswered(error)
    }
}

/// An answer longer than is read, named by the limit that held.
impl From<TooLong> for Error {
    fn from(long: TooLong) -> Self {
        Self {
            long: Some(long),
            ..Self::new(Kind::TooLong)
        }
    }
}

/// The reason, then the status, the text, the wait and what was said,
/// where there are any.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(error) = &self.unanswered {
            return write!(f, "{}: {error}", self.kind);
        }
        fmt::Display::fmt(&self.kind, f)?;
        if let Some(long) = self.long {
            write!(f, "{}", long.clause())?;
        }
        if let Some(status) = self.status {
            write!(f, " ({status})")?;
        }
        if let Some(text) = self.text {
            write!(f, ", text {text}")?;
        }
        if let Some(wait) = self.retry_after {
            write!(f, "; wait {}s", wait.as_secs())?;
        }
        if let Some(said) = &self.said {
            write!(f, ": {said}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;
