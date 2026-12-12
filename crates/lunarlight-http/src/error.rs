//! Why nothing answered a request.

use std::fmt;

use lunarlight_secret::withheld::{self, Quoted};
use lunarlight_secret::{REDACTED, SecretText, Segment};

/// How far a request got before it went unanswered.
///
/// What tells them apart is what may be done next: whether the request
/// may have been acted on, whether asking again costs the whole wait, and
/// whether asking again can be answered at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum UnansweredKind {
    /// It was not sent, because no client sends it as it is written: a
    /// header given that cannot be written as one header, or no address
    /// it may connect to, as [`Request::unsendable`](crate::Request::unsendable)
    /// names it. Every client refuses it alike, so asking again, of any
    /// host, is refused again until the request is written otherwise.
    Unsendable,
    /// It was not sent, because it may not reach the host its URL names.
    Refused,
    /// No connection to the host was made, so nothing of the request left.
    /// The one failure that may be a blip: a service still starting, or a
    /// name that resolved a moment late.
    Unconnected,
    /// The connection broke off before an answer was read.
    Broken,
    /// The host took the connection and did not answer in time. Asking again
    /// costs the whole wait again.
    TimedOut,
}

impl UnansweredKind {
    /// Every kind, in the order a request gets further.
    pub const ALL: [Self; 5] = [
        Self::Unsendable,
        Self::Refused,
        Self::Unconnected,
        Self::Broken,
        Self::TimedOut,
    ];

    /// The kind's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unsendable => "unsendable",
            Self::Refused => "refused",
            Self::Unconnected => "unconnected",
            Self::Broken => "broken",
            Self::TimedOut => "timed_out",
        }
    }

    /// Whether the request provably never left, so one that must not be made
    /// twice may be made again.
    #[must_use]
    pub const fn unsent(self) -> bool {
        matches!(self, Self::Unsendable | Self::Refused | Self::Unconnected)
    }

    /// Whether a connection was made before it failed.
    ///
    /// A host that took the connection and then said nothing within the
    /// wait is not a blip a moment's pause cures: asking it again costs the
    /// whole wait again, and the request may have been acted on. Only a
    /// connection that was never made is worth trying again at once.
    #[must_use]
    pub const fn connected(self) -> bool {
        matches!(self, Self::Broken | Self::TimedOut)
    }
}

lunarlight_named::named!(UnansweredKind);

/// Nothing answered.
///
/// This is never a status code. A service that answers `401` has answered,
/// and so has one whose answer is longer than was asked for: both are a
/// [`Response`](crate::Response). Here nothing was said, so nothing can be
/// concluded about what was asked.
///
/// A client's own account of a failure quotes the URL it failed on, so the
/// account passes through [`new`](Self::new), which takes the URL's secrets
/// and anything else that reads as a credential out of it. The fields are
/// private so that there is no way around that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpError {
    unanswered: UnansweredKind,
    url: String,
    reason: Quoted,
    attempts: u32,
}

impl HttpError {
    /// The request to `url` went unanswered, as `unanswered` says and for
    /// the `reason` the client gives.
    ///
    /// Each secret in `url` is taken out of `reason` as it is spelled in the
    /// URL. One that a client spells another way, percent-encoded say, is
    /// caught only where it stands in a place a credential does, so a client
    /// that can leave the URL out of its message should.
    #[must_use]
    pub fn new(unanswered: UnansweredKind, url: &SecretText, reason: impl fmt::Display) -> Self {
        Self {
            unanswered,
            url: withheld::without_credentials(&shown(url)),
            reason: Quoted::new(without_secrets(url, &reason.to_string())),
            attempts: 1,
        }
    }

    /// The same failure, after `attempts` in all: for what asks again before
    /// it gives up. A service that did not answer once may have been busy,
    /// and one that did not answer every time is down.
    #[must_use]
    pub const fn after(mut self, attempts: u32) -> Self {
        self.attempts = attempts;
        self
    }

    /// How far the request got.
    #[must_use]
    pub const fn unanswered(&self) -> UnansweredKind {
        self.unanswered
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It is how far
    /// the request got, as [`UnansweredKind::name`] says it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.unanswered.name()
    }

    /// The URL that was tried, without its credentials.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The client's own account of why, without any credential it quoted.
    #[must_use]
    pub fn reason(&self) -> &str {
        self.reason.as_str()
    }

    /// Whether a connection was made before it failed, as
    /// [`UnansweredKind::connected`] says.
    #[must_use]
    pub const fn connected(&self) -> bool {
        self.unanswered.connected()
    }

    /// How many times it was tried, the first included. One where nothing
    /// tried it again.
    #[must_use]
    pub const fn attempts(&self) -> u32 {
        self.attempts
    }
}

/// `url` with each of its secrets redacted, and none by its name: a name such
/// as `API_TOKEN` standing in a path would read as announcing the segment
/// after it, and that would be withheld too.
fn shown(url: &SecretText) -> String {
    url.redacted_with(|_| REDACTED)
}

/// `text` with every secret `url` holds redacted.
///
/// The longest first: a secret that holds another is taken out whole, and
/// not left in pieces around the shorter one.
fn without_secrets(url: &SecretText, text: &str) -> String {
    let mut values: Vec<&str> = url
        .segments()
        .iter()
        .filter_map(|segment| match segment {
            Segment::Secret(secret) => Some(secret.expose().as_str()),
            Segment::Plain(_) => None,
        })
        .filter(|value| !value.is_empty())
        .collect();
    values.sort_by_key(|value| std::cmp::Reverse(value.len()));
    values
        .into_iter()
        .fold(text.to_owned(), |text, value| text.replace(value, REDACTED))
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let happened = match self.unanswered {
            UnansweredKind::Unsendable => "cannot be sent as it is written",
            UnansweredKind::Refused => "may not be reached",
            UnansweredKind::Unconnected => "could not be reached",
            UnansweredKind::Broken => "broke off before it answered",
            UnansweredKind::TimedOut => "did not answer in time",
        };
        write!(f, "{} {happened}: {}", self.url, self.reason)
    }
}

impl std::error::Error for HttpError {}

#[cfg(test)]
mod tests;
