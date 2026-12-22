//! Why a request could not be written, or a model's answer is no answer.

use std::fmt;
use std::time::Duration;

use lunarlight_http::{Credential, HttpError, ServiceAnswer, TooLong, UnansweredKind};
use lunarlight_secret::withheld::Quoted;

use crate::Limits;
use crate::answer::{Usage, word};

/// What went wrong.
///
/// None of them holds what was refused. A prompt and an answer may hold
/// anything, a credential pasted into either included, so an error says
/// what kind of thing was wrong, with the status, the wait, the place, the
/// provider's word for why it stopped and its own words, withheld, where
/// those help.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The API's base is not the URL of a host over HTTPS, or over HTTP to
    /// a host the caller allowed, with no login, query or fragment.
    BadUrl,
    /// The key is empty, or holds a byte that is not printable ASCII or a
    /// space, or a space at an end, so its header cannot carry it as it is
    /// written.
    BadKey,
    /// The model's id is empty, `.` or `..`, longer than
    /// [`MOST_MODEL`](crate::MOST_MODEL) bytes, or holds a control
    /// character; or, asked of Gemini, is empty, `.` or `..` once the
    /// `models/` Gemini lists it with is taken off.
    BadModel,
    /// The schema's name is not 1 to 64 ASCII letters, digits, `_` and `-`,
    /// which is what every provider takes.
    BadName,
    /// The schema is outside the subset every provider holds an answer to,
    /// as [`Schema`](crate::Schema) says.
    BadSchema,
    /// There is no message, the first or the last is not the user's, two
    /// that follow each other have one role, a message is empty, or an
    /// image is in the model's own message.
    BadMessages,
    /// The most tokens is none, or the temperature is not a number from 0
    /// to 2.
    BadSetting,
    /// The [`Questions`](crate::Questions) are not what `TypeSafe` takes, as
    /// [`Questions`](crate::Questions) says: none at all, a question's id
    /// empty, a choice or a score with no option or too many, the state or
    /// a question nested too deep, or an image's reference unfit or found
    /// nowhere.
    BadQuestions,
    /// The provider takes nothing of the kind asked for: a temperature of
    /// Anthropic at the version the requests are written for, an ask of a
    /// provider asked otherwise (`TypeSafe`'s questions, or a model a host
    /// runs), a URL or a key for a model a host runs, more than one message
    /// or an image for Spin, or an image `TypeSafe` does not read.
    Unsupported,
    /// The provider refused the key: none was given, it is not valid, or
    /// it may not do what was asked.
    Unauthorized,
    /// The provider's rate limit was reached; a wait cures it.
    RateLimited,
    /// The account has spent what it may, or has no credit left; a wait
    /// does not cure it.
    Quota,
    /// The provider or the model is overloaded for now; a wait cures it.
    Overloaded,
    /// The prompt is longer than the model's context, or than the provider
    /// takes in one request.
    ContextTooLong,
    /// The provider refused the request as it is written: a model it does
    /// not know, a schema it does not take, or anything else it said is the
    /// caller's to change.
    Rejected,
    /// The provider failed on its side.
    ServerError,
    /// The provider's answer is longer than is read.
    TooLong,
    /// The provider's answer, or the JSON the model wrote, nests deeper
    /// than is read.
    TooDeep,
    /// The provider's answer is not the JSON its API writes.
    Malformed,
    /// The model, or the safety layer in front of it, declined to answer.
    Refused,
    /// The answer was cut off at the most tokens it may have.
    CutOff,
    /// What the model wrote is not one JSON value, or holds a key twice.
    NotJson,
    /// What the model wrote is JSON that does not meet the schema, or
    /// `TypeSafe`'s answer to a question is not of the question's kind, or
    /// names an option it was not offered.
    OffSchema,
    /// What the model wrote takes more steps to check against the schema
    /// than the [`Limits`](crate::Limits) take: an answer longer than its
    /// schema's unions leave room for.
    TooCostly,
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
            Self::BadModel => "bad_model",
            Self::BadName => "bad_name",
            Self::BadSchema => "bad_schema",
            Self::BadMessages => "bad_messages",
            Self::BadSetting => "bad_setting",
            Self::BadQuestions => "bad_questions",
            Self::Unsupported => "unsupported",
            Self::Unauthorized => "unauthorized",
            Self::RateLimited => "rate_limited",
            Self::Quota => "quota",
            Self::Overloaded => "overloaded",
            Self::ContextTooLong => "context_too_long",
            Self::Rejected => "rejected",
            Self::ServerError => "server_error",
            Self::TooLong => "too_long",
            Self::TooDeep => "too_deep",
            Self::Malformed => "malformed",
            Self::Refused => "refused",
            Self::CutOff => "cut_off",
            Self::NotJson => "not_json",
            Self::OffSchema => "off_schema",
            Self::TooCostly => "too_costly",
            Self::Unanswered(_) => "unanswered",
        }
    }

    /// Whether nothing was asked of the provider: the caller's own input
    /// was refused before a request was written.
    #[must_use]
    pub const fn unasked(self) -> bool {
        matches!(
            self,
            Self::BadUrl
                | Self::BadKey
                | Self::BadModel
                | Self::BadName
                | Self::BadSchema
                | Self::BadMessages
                | Self::BadSetting
                | Self::BadQuestions
                | Self::Unsupported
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
            Self::BadModel => "the model's id is not one a provider names a model by",
            Self::BadName => "the schema's name is not 1 to 64 letters, digits, `_` and `-`",
            Self::BadSchema => "the schema is outside the subset every provider holds an answer to",
            Self::BadMessages => {
                "the messages do not take turns from the user's to the user's, each with something in it"
            }
            Self::BadSetting => "the most tokens or the temperature is out of its range",
            Self::BadQuestions => "the questions are not what the provider takes",
            Self::Unsupported => "the provider takes nothing of the kind asked for",
            Self::Unauthorized => "the provider refused the key",
            Self::RateLimited => "the provider's rate limit was reached",
            Self::Quota => "the account has spent what it may",
            Self::Overloaded => "the provider is overloaded",
            Self::ContextTooLong => "the prompt is longer than the model takes",
            Self::Rejected => "the provider refused the request as it is written",
            Self::ServerError => "the provider failed on its side",
            Self::TooLong => "the provider's answer is longer than is read",
            Self::TooDeep => "the answer nests deeper than is read",
            Self::Malformed => "the provider's answer is not the JSON its API writes",
            Self::Refused => "the model declined to answer",
            Self::CutOff => "the answer was cut off at its most tokens",
            Self::NotJson => "what the model wrote is not one JSON value",
            Self::OffSchema => "what the model wrote does not meet the schema",
            Self::TooCostly => "what the model wrote takes longer to check than is taken",
            Self::Unanswered(_) => "nothing answered",
        })
    }
}

/// Why something was refused, with what is known of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    /// What the provider answered, or why nothing did: the status, the
    /// wait, what was said, the limit an answer too long was read within
    /// and the client's account, as every client of a service holds them.
    answered: ServiceAnswer,
    place: Option<Box<Place>>,
    stopped: Option<Box<Stopped>>,
}

/// The place an error is about, and the schema's keyword there. Boxed,
/// like the rest of what an error may say, so that an error stays small
/// enough to hand back by value.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Place {
    at: String,
    keyword: String,
}

/// Why the model stopped, and what its answer cost.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stopped {
    stop: Option<String>,
    usage: Option<Usage>,
}

impl Error {
    /// An error of `kind` alone, which says nothing more: as an adapter of
    /// a host's binding refuses an [`Inference`](crate::Inference) its host
    /// does not run, with [`Kind::Unsupported`].
    #[must_use]
    pub const fn new(kind: Kind) -> Self {
        Self {
            kind,
            answered: ServiceAnswer::NONE,
            place: None,
            stopped: None,
        }
    }

    /// Why a text could not be read as JSON within `limits`: one too long
    /// names the most bytes they read.
    pub(crate) fn read(kind: Kind, limits: &Limits) -> Self {
        match kind {
            Kind::TooLong => TooLong::new(limits.most_answer()).into(),
            kind => Self::new(kind),
        }
    }

    /// An error of `kind`, the provider having answered `status`.
    pub(crate) fn answered(kind: Kind, status: u16) -> Self {
        Self {
            answered: ServiceAnswer::of(status),
            ..Self::new(kind)
        }
    }

    /// The same error, quoting `said`, which is withheld as it is kept.
    pub(crate) fn saying(self, said: Option<Quoted>) -> Self {
        Self {
            answered: self.answered.saying(said),
            ..self
        }
    }

    /// The same error, saying how long the provider asked to be left alone.
    pub(crate) fn waiting(self, wait: Option<Duration>) -> Self {
        Self {
            answered: self.answered.waiting(wait),
            ..self
        }
    }

    /// The same error, about the place `at`, a JSON Pointer, and the
    /// schema's `keyword` there.
    pub(crate) fn placed(self, at: String, keyword: &str) -> Self {
        Self {
            place: Some(Box::new(Place {
                at,
                keyword: keyword.to_owned(),
            })),
            ..self
        }
    }

    /// The same error, with the provider's word for why the model stopped,
    /// where it is one ([`word`]), and the tokens it counted.
    pub(crate) fn stopped(self, stop: Option<String>, usage: Option<Usage>) -> Self {
        let stop = word(stop);
        let stopped =
            (stop.is_some() || usage.is_some()).then(|| Box::new(Stopped { stop, usage }));
        Self { stopped, ..self }
    }

    /// The client's `error`: nothing answered.
    #[must_use]
    pub fn unanswered(error: HttpError) -> Self {
        let kind = Kind::Unanswered(error.unanswered());
        Self {
            answered: ServiceAnswer::unanswered(error),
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

    /// The status the provider answered with, where that is part of the
    /// reason.
    #[must_use]
    pub const fn status(&self) -> Option<u16> {
        self.answered.status()
    }

    /// The most bytes of an answer that were read, where it was longer:
    /// the limit that held, which may be less than the request asked for
    /// where an egress policy reads less.
    #[must_use]
    pub fn most(&self) -> Option<usize> {
        self.answered.most()
    }

    /// How long the provider asked to be left alone, by its `Retry-After`,
    /// the reset of its rate limit, or the delay Gemini writes in its
    /// answer, where it said.
    ///
    /// The wait is the provider's own word and has no ceiling: whoever
    /// waits decides how long is too long.
    #[must_use]
    pub const fn retry_after(&self) -> Option<Duration> {
        self.answered.retry_after()
    }

    /// What was said, with anything that reads as a credential withheld,
    /// cut to the characters the [`Limits`](crate::Limits) quote and
    /// withheld again, as [`Quoted::excerpt`] cuts every quote: the
    /// provider's message for a refused request, the model's own words for
    /// a refusal, and the start of what it wrote for an answer that is not
    /// JSON or does not meet the schema.
    ///
    /// A prompt may hold anything, and a provider or a model may repeat it,
    /// so what is quoted is the caller's to show with care.
    #[must_use]
    pub fn said(&self) -> Option<&Quoted> {
        self.answered.said()
    }

    /// The place the error is about, as a JSON Pointer: in the schema for a
    /// schema that is refused, and in what the model wrote for an answer
    /// that does not meet the schema.
    #[must_use]
    pub fn at(&self) -> Option<&str> {
        self.place.as_deref().map(|place| place.at.as_str())
    }

    /// The schema's keyword at [`at`](Self::at): the one that is outside the
    /// subset, or the one the answer does not meet.
    #[must_use]
    pub fn keyword(&self) -> Option<&str> {
        self.place.as_deref().map(|place| place.keyword.as_str())
    }

    /// The provider's own word for why the model stopped, where an answer
    /// came with one: `refusal`, `max_tokens`, `SAFETY`, `length` and the
    /// like, kept where it is a word of at most
    /// [`MOST_STOP`](crate::MOST_STOP) bytes.
    #[must_use]
    pub fn stop(&self) -> Option<&str> {
        self.stopped
            .as_deref()
            .and_then(|stopped| stopped.stop.as_deref())
    }

    /// The tokens the provider counted for an answer it gave and that was
    /// refused here: a refusal, a cut-off or an answer off the schema is
    /// still paid for.
    #[must_use]
    pub fn usage(&self) -> Option<Usage> {
        self.stopped.as_deref().and_then(|stopped| stopped.usage)
    }

    /// The client's account of why nothing answered, where nothing did.
    #[must_use]
    pub fn unanswered_by(&self) -> Option<&HttpError> {
        self.answered.unanswered_by()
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
            answered: long.into(),
            ..Self::new(Kind::TooLong)
        }
    }
}

/// The reason, then the status, the place, the provider's word, the wait
/// and what was said, where there are any.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(error) = self.answered.unanswered_by() {
            return write!(f, "{}: {error}", self.kind);
        }
        fmt::Display::fmt(&self.kind, f)?;
        if let Some(long) = self.answered.too_long() {
            write!(f, "{}", long.clause())?;
        }
        if let Some(status) = self.answered.status() {
            write!(f, " ({status})")?;
        }
        if let (Some(at), Some(keyword)) = (self.at(), self.keyword()) {
            write!(f, " at `{at}`, by `{keyword}`")?;
        }
        if let Some(stop) = self.stop() {
            write!(f, ", stopping for `{stop}`")?;
        }
        if let Some(wait) = self.answered.retry_after() {
            write!(f, "; wait {}s", wait.as_secs())?;
        }
        if let Some(said) = self.answered.said() {
            write!(f, ": {said}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;
