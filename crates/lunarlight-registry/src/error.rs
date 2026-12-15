//! Why a request could not be written or a registry's answer was refused.

use std::fmt;
use std::time::Duration;

use lunarlight_http::{Credential, HttpError, Response, UnansweredKind};
use lunarlight_secret::withheld::Quoted;

/// What went wrong.
///
/// None of them holds what was refused. A package's name, a namespace and a
/// registry's answer may hold anything whoever wrote them put there, so an
/// error says what kind of thing was wrong, with the status, the origin, the
/// wait or the registry's own words where those help.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// An API's base is not the URL of a host over HTTPS, or over HTTP where
    /// the caller allows it, with no login, query or fragment.
    BadUrl,
    /// A package's name is not written as its registry names a package, or
    /// is longer than is read.
    BadName,
    /// A namespace is not written as its registry names one: an npm scope,
    /// a Packagist vendor, a crates.io owner or a Docker Hub namespace.
    BadNamespace,
    /// A token is one the header the registry is sent it in cannot carry:
    /// HTTP Basic's holds an ASCII control character, and a bearer token's
    /// is empty, or holds a byte that is not printable ASCII or a space, or
    /// a space at an end.
    BadToken,
    /// The registry cannot do what was asked of it: list a namespace it has
    /// no listing of, read development versions anywhere but on Packagist,
    /// or take a credential it does not take, or without the account it is
    /// taken with.
    Unsupported,
    /// A request to crates.io does not say who sends it, which crates.io
    /// refuses.
    NoAgent,
    /// An answer is not the JSON or HTML it should be.
    Malformed,
    /// An answer is longer than the request reads.
    TooLong,
    /// A package lists more versions, or a namespace more packages, than
    /// are read.
    TooMany,
    /// A Python index answers in a version of its API, or as a media type,
    /// that is not read here.
    UnknownFormat,
    /// A listing's next page is outside the API it was asked of, where the
    /// credential would follow it.
    Elsewhere,
    /// A namespace's listing names a package outside the namespace, or a
    /// name that is no package's.
    Outside,
    /// Docker Hub took the account's token and answered no token of its
    /// own to send in its place, or one a header cannot carry as it is.
    NoToken,
    /// The registry asks for a credential: none was given, or the one given
    /// was refused.
    Unauthorized,
    /// The credential may not read what was asked.
    Forbidden,
    /// The registry's rate limit was reached.
    RateLimited,
    /// The registry answered with a status this does not read as an answer.
    Answered,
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
            Self::BadName => "bad_name",
            Self::BadNamespace => "bad_namespace",
            Self::BadToken => "bad_token",
            Self::Unsupported => "unsupported",
            Self::NoAgent => "no_agent",
            Self::Malformed => "malformed",
            Self::TooLong => "too_long",
            Self::TooMany => "too_many",
            Self::UnknownFormat => "unknown_format",
            Self::Elsewhere => "elsewhere",
            Self::Outside => "outside",
            Self::NoToken => "no_token",
            Self::Unauthorized => "unauthorized",
            Self::Forbidden => "forbidden",
            Self::RateLimited => "rate_limited",
            Self::Answered => "answered",
            Self::Unanswered(_) => "unanswered",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BadUrl => "the API is not the URL of a host over HTTPS, on its own",
            Self::BadName => "the package's name is not written as its registry names one",
            Self::BadNamespace => "the namespace is not written as its registry names one",
            Self::BadToken => Credential::REFUSED,
            Self::Unsupported => "the registry cannot do what was asked of it",
            Self::NoAgent => "crates.io refuses a request that does not say who sends it",
            Self::Malformed => "the registry's answer is not what it should be",
            Self::TooLong => "the registry's answer is longer than is read",
            Self::TooMany => "the registry lists more than is read",
            Self::UnknownFormat => "the index answers in a format that is not read",
            Self::Elsewhere => "the listing's next page is outside the API it was asked of",
            Self::Outside => "the listing names a package outside the namespace",
            Self::NoToken => "Docker Hub answered no token for the account's",
            Self::Unauthorized => {
                "the registry asks for a credential that was not given or was refused"
            }
            Self::Forbidden => "the credential may not read what was asked",
            Self::RateLimited => "the registry's rate limit was reached",
            Self::Answered => {
                "the registry answered with a status that is no answer to what was asked"
            }
            Self::Unanswered(_) => "nothing answered",
        })
    }
}

/// Why something was refused, with what the registry said where it said
/// anything that is part of the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    status: Option<u16>,
    said: Option<Box<Quoted>>,
    origin: Option<String>,
    wait: Option<Duration>,
    most: Option<usize>,
    unanswered: Option<Box<HttpError>>,
}

impl Error {
    /// An error of `kind` alone.
    pub(crate) const fn new(kind: Kind) -> Self {
        Self {
            kind,
            status: None,
            said: None,
            origin: None,
            wait: None,
            most: None,
            unanswered: None,
        }
    }

    /// An answer longer than is read: [`Kind::TooLong`], naming the most
    /// bytes of `response`'s body that were read, the limit that held.
    pub(crate) fn too_long(response: &Response) -> Self {
        Self {
            most: Some(response.most),
            ..Self::new(Kind::TooLong)
        }
    }

    /// An error of `kind`, the registry having answered `status`, and said
    /// `said` where it said anything.
    pub(crate) fn answered(kind: Kind, status: u16, said: Option<Quoted>) -> Self {
        Self {
            status: Some(status),
            said: said.map(Box::new),
            ..Self::new(kind)
        }
    }

    /// The same error, saying how long the registry asked to be left alone.
    pub(crate) fn waiting(self, wait: Option<Duration>) -> Self {
        Self { wait, ..self }
    }

    /// An error of `kind`, at `origin`: a scheme, a host and any port.
    pub(crate) fn at(kind: Kind, origin: Option<String>) -> Self {
        Self {
            origin,
            ..Self::new(kind)
        }
    }

    /// The client's `error`: nothing answered.
    #[must_use]
    pub fn unanswered(error: HttpError) -> Self {
        let mut made = Self::new(Kind::Unanswered(error.unanswered()));
        made.unanswered = Some(Box::new(error));
        made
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

    /// The status the registry answered with, where it answered one that is
    /// part of the reason.
    #[must_use]
    pub const fn status(&self) -> Option<u16> {
        self.status
    }

    /// The origin a listing's next page led to, where that is the reason.
    #[must_use]
    pub fn origin(&self) -> Option<&str> {
        self.origin.as_deref()
    }

    /// How long the registry asked to be left alone, by its `Retry-After`
    /// or the reset of its rate limit, where its rate limit was reached and
    /// it said.
    #[must_use]
    pub const fn wait(&self) -> Option<Duration> {
        self.wait
    }

    /// The most bytes of an answer that were read, where it was longer:
    /// the limit that held as the client read it, which may be less than
    /// the request asked for where an egress policy reads less.
    #[must_use]
    pub const fn most(&self) -> Option<usize> {
        self.most
    }

    /// What the registry said of a refusal, with anything that reads as a
    /// credential withheld: a reason a person can act on, such as crates.io
    /// saying who it wants a request to name.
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

/// Nothing answered: the client's error, as [`Error::unanswered`] keeps it,
/// so that [`run`](crate::run) hands it on as a flow's own.
impl From<HttpError> for Error {
    fn from(error: HttpError) -> Self {
        Self::unanswered(error)
    }
}

/// The reason, then the most bytes that were read, the status, the origin,
/// the wait and what the registry said, where there are any.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.kind)?;
        if let Some(error) = &self.unanswered {
            return write!(f, ": {error}");
        }
        if let Some(most) = self.most {
            write!(f, ", which is {most} bytes")?;
        }
        if let Some(status) = self.status {
            write!(f, " ({status})")?;
        }
        if let Some(origin) = &self.origin {
            write!(f, " at {origin}")?;
        }
        if let Some(wait) = self.wait {
            write!(f, "; it resets in {}s", wait.as_secs())?;
        }
        match &self.said {
            Some(said) => write!(f, ": {said}"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;
