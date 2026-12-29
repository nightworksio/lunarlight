//! Why a request could not be written, or a service's answer is no
//! translation.

use std::time::Duration;

use lunarlight_http::{Credential, ServiceAnswer, UnansweredKind};
use lunarlight_said::Message;
use lunarlight_secret::withheld::Quoted;

use crate::messages;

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
    /// The kind's name and the message of its sentence, told in one place
    /// so that no kind can have the one without the other.
    const fn words(self) -> (&'static str, fn() -> Message<'static>) {
        match self {
            Self::BadUrl => ("bad_url", messages::kind_bad_url),
            Self::BadKey => ("bad_key", Credential::refused),
            Self::BadProject => ("bad_project", messages::kind_bad_project),
            Self::BadRegion => ("bad_region", messages::kind_bad_region),
            Self::BadGlossary => ("bad_glossary", messages::kind_bad_glossary),
            Self::BadLanguage => ("bad_language", messages::kind_bad_language),
            Self::NoTexts => ("no_texts", messages::kind_no_texts),
            Self::Unsupported => ("unsupported", messages::kind_unsupported),
            Self::TooMany => ("too_many", messages::kind_too_many),
            Self::TooLarge => ("too_large", messages::kind_too_large),
            Self::Unauthorized => ("unauthorized", messages::kind_unauthorized),
            Self::RateLimited => ("rate_limited", messages::kind_rate_limited),
            Self::Quota => ("quota", messages::kind_quota),
            Self::Overloaded => ("overloaded", messages::kind_overloaded),
            Self::UnsupportedLanguage => {
                ("unsupported_language", messages::kind_unsupported_language)
            }
            Self::NotFound => ("not_found", messages::kind_not_found),
            Self::Rejected => ("rejected", messages::kind_rejected),
            Self::ServerError => ("server_error", messages::kind_server_error),
            Self::TooLong => ("too_long", messages::kind_too_long),
            Self::TooDeep => ("too_deep", messages::kind_too_deep),
            Self::Malformed => ("malformed", messages::kind_malformed),
            Self::Unanswered(_) => ("unanswered", messages::kind_unanswered),
        }
    }

    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.words().0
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

impl Kind {
    /// The kind's sentence: what a person reads, which no caller matches on.
    fn message(self) -> Message<'static> {
        (self.words().1)()
    }
}

lunarlight_said::says!(Kind);

/// Why something was refused, with what is known of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    /// What the service answered: the status, the wait it asked for, what
    /// it said, the limit an answer too long was read within and the
    /// client's account, as every client of a service holds them.
    answered: ServiceAnswer,
    text: Option<usize>,
}

impl Error {
    /// An error of `kind` alone, which says nothing more.
    #[must_use]
    pub const fn new(kind: Kind) -> Self {
        Self {
            kind,
            answered: ServiceAnswer::NONE,
            text: None,
        }
    }

    /// A refusal of `kind` the service answered with `status`.
    pub(crate) fn answered(kind: Kind, status: u16) -> Self {
        Self {
            answered: ServiceAnswer::of(status),
            ..Self::new(kind)
        }
    }

    /// The same error, quoting `said` where there is anything to quote.
    pub(crate) fn saying(self, said: Option<Quoted>) -> Self {
        Self {
            answered: self.answered.saying(said),
            ..self
        }
    }

    /// The same error, with the wait the service asked for.
    pub(crate) fn waiting(self, retry_after: Option<Duration>) -> Self {
        Self {
            answered: self.answered.waiting(retry_after),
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

    /// The place of the text that is longer than the service takes in one
    /// request on its own, which no batch can send.
    #[must_use]
    pub const fn text(&self) -> Option<usize> {
        self.text
    }
}

impl Error {
    /// The reason, then the status, the text, the wait and what was said,
    /// where there are any.
    fn message(&self) -> Message<'static> {
        let mut said = self.answered.around(&self.kind);
        if self.answered.unanswered_by().is_some() {
            return said;
        }
        if let Some(text) = self.text {
            said = messages::part_text(&said, text).into_owned();
        }
        if let Some(wait) = self.answered.retry_after() {
            said = messages::part_wait(&said, wait.as_secs()).into_owned();
        }
        match self.answered.said() {
            Some(words) => messages::part_words(&said, words.as_str()).into_owned(),
            None => said,
        }
    }
}

lunarlight_said::says!(Error);

lunarlight_http::answers!(Error.answered:
    status,
    /// By the service's `Retry-After` or the reset of its rate limit.
    ///
    /// The wait is the service's own word and has no ceiling: whoever
    /// waits decides how long is too long.
    retry_after,
    most,
    /// It is cut to the characters the [`Limits`](crate::Limits) quote and
    /// withheld again.
    ///
    /// A service may repeat a text, which may hold anything, so what is
    /// quoted is the caller's to show with care.
    said,
    unanswered_by,
);

// A call hands a client's error on as its own, and an answer longer than
// is read is named by the limit that held.
lunarlight_http::answers!(Error.answered where
    unanswered => Kind::Unanswered,
    too_long => Kind::TooLong,
);

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;
