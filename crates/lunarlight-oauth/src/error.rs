//! Why a request cannot be written, or an answer gives nothing to use.

use std::time::Duration;

use lunarlight_crypto::CryptoError;
use lunarlight_http::base::Fault;
use lunarlight_http::{ServiceAnswer, TooLong};
use lunarlight_rand::RandomError;
use lunarlight_said::Message;

use crate::messages;

/// Why a request cannot be written, or an answer gives nothing to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// A value the caller gave cannot be sent as it is: empty where one is
    /// needed, a verifier or a state of characters OAuth does not take, or a
    /// parameter given twice.
    Setting,
    /// A URL is not one a credential may be sent to: not `https`, or `http`
    /// on another host than this machine's own, with a login, a fragment, or
    /// a query where none may be.
    Url,
    /// The service answered that it would not: a status that is no success,
    /// or a success that holds an error and no token.
    Refused,
    /// The service's rate limit was reached, and it takes no more requests
    /// for a while: `429`. Fewer requests keep it from being reached.
    RateLimited,
    /// The service cannot answer now, and asked to be asked again later:
    /// `503`. It says nothing of how many requests it was sent.
    Busy,
    /// The answer is longer than is read, or was dropped for being so.
    TooLarge,
    /// The answer is not a JSON object read once, member by member, of the
    /// types its specification gives them; or the parameters a browser was
    /// sent back with are more than are read, repeat one, or hold no code.
    Malformed,
    /// The answer succeeded and holds no token, or no device code, that can
    /// be sent.
    Tokenless,
    /// The answer names another issuer than the one asked.
    Issuer,
    /// The metadata names another API than the one it was asked for.
    Resource,
    /// The browser came back with another state than the one it was sent
    /// with, or with none.
    State,
    /// The signer did not sign the assertion.
    Unsigned,
    /// No random bytes could be drawn.
    Unrandom,
    /// Nothing answered the request for a provider's keys or after a token,
    /// or the client that sends would not send it on to where it was led.
    Unanswered,
    /// A token names a key its provider does not publish.
    UnknownKey,
    /// The key a token names is not one for the algorithm the token is
    /// signed with, or cannot be read; or the token names none, and its
    /// provider does not publish one alone.
    UnfitKey,
}

impl Reason {
    /// The reason's name, in `snake_case`: the word a vector expects, the
    /// same in every language whatever the message is worded as.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Setting => "bad_setting",
            Self::Url => "bad_url",
            Self::Refused => "refused",
            Self::RateLimited => "rate_limited",
            Self::Busy => "busy",
            Self::TooLarge => "too_large",
            Self::Malformed => "malformed",
            Self::Tokenless => "tokenless",
            Self::Issuer => "wrong_issuer",
            Self::Resource => "wrong_resource",
            Self::State => "wrong_state",
            Self::Unsigned => "unsigned",
            Self::Unrandom => "unrandom",
            Self::Unanswered => "unanswered",
            Self::UnknownKey => "unknown_key",
            Self::UnfitKey => "unfit_key",
        }
    }

    /// Whether the service asked for a wait, [`RateLimited`](Self::RateLimited)
    /// or [`Busy`](Self::Busy): the same request may be answered later, by
    /// [`Error::retry_after`] where it said when.
    #[must_use]
    pub const fn is_wait(self) -> bool {
        matches!(self, Self::RateLimited | Self::Busy)
    }

    /// The wait a service asks for by `status`, where it is one that does.
    pub(crate) const fn waited(status: u16) -> Option<Self> {
        match status {
            429 => Some(Self::RateLimited),
            503 => Some(Self::Busy),
            _ => None,
        }
    }

    /// What the reason means, as the end of a sentence.
    fn message(self) -> Message<'static> {
        match self {
            Self::Setting => messages::reason_bad_setting(),
            Self::Url => messages::reason_bad_url(),
            Self::Refused => messages::reason_refused(),
            Self::RateLimited => messages::reason_rate_limited(),
            Self::Busy => messages::reason_busy(),
            Self::TooLarge => messages::reason_too_large(),
            Self::Malformed => messages::reason_malformed(),
            Self::Tokenless => messages::reason_tokenless(),
            Self::Issuer => messages::reason_wrong_issuer(),
            Self::Resource => messages::reason_wrong_resource(),
            Self::State => messages::reason_wrong_state(),
            Self::Unsigned => messages::reason_unsigned(),
            Self::Unrandom => lunarlight_said::refused::unrandom().into(),
            Self::Unanswered => messages::reason_unanswered(),
            Self::UnknownKey => messages::reason_unknown_key(),
            Self::UnfitKey => messages::reason_unfit_key(),
        }
    }
}

/// Why a request cannot be written, or an answer gives nothing to use.
///
/// A refusal carries what the service named it by, and nothing it said
/// about it: an `error_description` is free text, and a service that
/// repeats what it was sent repeats a credential. The error code is kept
/// only where it is a short word of lower-case letters and `_`, as every
/// code OAuth registers is.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Error {
    reason: Reason,
    /// What the service answered: the status, the code it named a refusal
    /// by, the wait it asked for and the limit an answer too long was read
    /// within, as every client of a service holds them.
    answered: ServiceAnswer,
    number: Option<u64>,
    crypto: Option<Box<CryptoError>>,
    fault: Option<Fault>,
    endpoint: Option<Box<str>>,
}

impl Error {
    /// An error for `reason` and nothing more.
    pub(crate) const fn new(reason: Reason) -> Self {
        Self {
            reason,
            answered: ServiceAnswer::NONE,
            number: None,
            crypto: None,
            fault: None,
            endpoint: None,
        }
    }

    /// A URL refused for `fault`.
    pub(crate) fn url(fault: Fault) -> Self {
        Self {
            fault: Some(fault),
            ..Self::new(Reason::Url)
        }
    }

    /// The same error, about the endpoint `name` of a service's metadata.
    #[must_use]
    pub(crate) fn at_endpoint(self, name: &str) -> Self {
        Self {
            endpoint: Some(name.into()),
            ..self
        }
    }

    /// A refusal, answered with `status` where it came in a response,
    /// named by `code` and `number`.
    pub(crate) fn refused(status: Option<u16>, code: Option<&str>, number: Option<u64>) -> Self {
        let answered = status.map_or(ServiceAnswer::NONE, ServiceAnswer::of);
        Self {
            answered: answered.coded(code),
            number,
            ..Self::new(Reason::Refused)
        }
    }

    /// The service answered `status`, asking for the wait `reason` is, as
    /// long as `wait` where it said.
    pub(crate) fn waiting(reason: Reason, status: u16, wait: Option<Duration>) -> Self {
        Self {
            answered: ServiceAnswer::of(status).waiting(wait),
            ..Self::new(reason)
        }
    }

    /// Why the signer did not sign.
    pub(crate) fn unsigned(crypto: CryptoError) -> Self {
        Self {
            crypto: Some(Box::new(crypto)),
            ..Self::new(Reason::Unsigned)
        }
    }

    /// Why it failed.
    #[must_use]
    pub const fn reason(&self) -> Reason {
        self.reason
    }

    /// Its reason's name, in `snake_case`, as [`Reason::name`] says it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// The first number of the `error_codes` some services add to a
    /// refusal, where there is one.
    #[must_use]
    pub const fn number(&self) -> Option<u64> {
        self.number
    }

    /// Why the signer did not sign, where it did not.
    #[must_use]
    pub fn crypto(&self) -> Option<&CryptoError> {
        self.crypto.as_deref()
    }

    /// What is wrong with a URL that was refused, as `lunarlight_http`'s
    /// [`Base`](lunarlight_http::Base) reads one: where the reason is
    /// [`Reason::Url`], and never the URL, which may hold a login.
    #[must_use]
    pub const fn fault(&self) -> Option<Fault> {
        self.fault
    }

    /// The member of a service's metadata the error is about, such as
    /// `jwks_uri`, where it is one: the endpoint whose URL was refused, or
    /// whose value is no string. It is a name the caller or this crate
    /// gave, never a word of the answer.
    #[must_use]
    pub fn endpoint(&self) -> Option<&str> {
        self.endpoint.as_deref()
    }
}

impl From<Reason> for Error {
    fn from(reason: Reason) -> Self {
        Self::new(reason)
    }
}

impl From<RandomError> for Error {
    fn from(_: RandomError) -> Self {
        Self::new(Reason::Unrandom)
    }
}

/// An answer longer than is read, named by the limit that held.
impl From<TooLong> for Error {
    fn from(long: TooLong) -> Self {
        Self {
            answered: long.into(),
            ..Self::new(Reason::TooLarge)
        }
    }
}

impl Error {
    /// Its reason, with each part the error names after it: a part is a
    /// message that begins with the one before, so whichever are there are
    /// said together in another language.
    fn message(&self) -> Message<'static> {
        let mut said = self.reason.message();
        if let Some(most) = self.answered.most() {
            said = messages::part_limit(&said, most).into_owned();
        }
        said = match (self.answered.code(), self.number) {
            (Some(code), Some(number)) => {
                messages::part_code_and_number(&said, code, number).into_owned()
            }
            (Some(code), None) => messages::part_code(&said, code).into_owned(),
            (None, Some(number)) => messages::part_number(&said, number).into_owned(),
            (None, None) => said,
        };
        if let Some(status) = self.answered.status() {
            said = messages::part_status(&said, status).into_owned();
        }
        if let Some(wait) = self.answered.retry_after() {
            said = messages::part_wait(&said, wait.as_secs()).into_owned();
        }
        if let Some(crypto) = &self.crypto {
            said = lunarlight_said::joined::because_withheld(&said, &**crypto).into_owned();
        }
        if let Some(endpoint) = &self.endpoint {
            said = messages::part_endpoint(&said, endpoint).into_owned();
        }
        if let Some(fault) = self.fault {
            said = lunarlight_said::joined::because(&said, &fault).into_owned();
        }
        said
    }
}

lunarlight_said::says!(Error);

lunarlight_http::answers!(Error.answered:
    status,
    /// Such as `invalid_grant`, where a refusal named one OAuth's way.
    code,
    /// Where a service that is busy, or whose rate limit was reached, said.
    retry_after,
    /// The limit that held is the least of the request's as its client
    /// read it and the most this crate reads of an answer.
    most,
);

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.crypto
            .as_deref()
            .map(|crypto| crypto as &(dyn std::error::Error + 'static))
    }
}

#[cfg(test)]
mod tests;
