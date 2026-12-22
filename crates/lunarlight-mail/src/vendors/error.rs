//! Why a provider's request was not written, or its answer says the
//! message was not taken.

use std::fmt;
use std::time::Duration;

use lunarlight_http::{Credential, HttpError, ServiceAnswer, UnansweredKind};
use lunarlight_secret::withheld::Quoted;

use super::Provider;

/// What went wrong, before the request was sent or in what the provider
/// answered.
///
/// None of them holds what was refused: an address, a tag and a provider's
/// words are the caller's or the provider's, so an error names its kind,
/// the provider, the status, the provider's own code for the refusal, the
/// wait it asked for and the sizes that did not fit, and holds what the
/// provider said only as an excerpt with every credential withheld, apart
/// from what it prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The base a request is sent below is not `https`, or plain `http` to
    /// this machine.
    BadUrl,
    /// The domain a Mailgun request sends as is not a host name.
    BadDomain,
    /// The user a Microsoft Graph request sends as is empty, `.` or `..`.
    BadUser,
    /// A credential holds a character the header it is sent in cannot
    /// carry: a Mailgun key a control character, which HTTP Basic cannot,
    /// and any other a byte that is not printable ASCII or a space, or a
    /// space at an end, which a header does not carry as it is written.
    BadCredentials,
    /// An address is beyond ASCII, which the provider does not say it
    /// takes.
    AsciiOnly,
    /// The message has blind copies and no `Bcc` field, and the provider
    /// reads its recipients from the message's fields alone.
    BlindUnwritten,
    /// The message names more recipients than the provider takes.
    TooManyRecipients,
    /// The message is larger than the provider takes, or the provider
    /// answered that it is.
    TooLarge,
    /// The message carries an inline part and no HTML to show it.
    InlineWithoutHtml,
    /// A tag or a metadata entry is one the provider does not take: its
    /// characters, its length, how many there are, or a key given twice.
    BadTag,
    /// The thread a message is sent into is not an id the provider gives:
    /// empty, longer than [`MOST_ID`](super::MOST_ID) bytes, holding a byte
    /// that is not printable ASCII, or holding
    /// [`FORM_BOUNDARY`](super::FORM_BOUNDARY).
    BadThread,
    /// The id of a message sent, asked about, is not one the provider
    /// gives: empty, `.` or `..`, longer than [`MOST_ID`](super::MOST_ID)
    /// bytes, or holding a byte that is not printable ASCII.
    BadId,
    /// The message holds [`FORM_BOUNDARY`](super::FORM_BOUNDARY), the
    /// boundary of the form Mailgun takes it in and of Gmail's upload with
    /// a thread, in a field of the caller's own, which would end the
    /// message where the form reads it.
    HoldsBoundary,
    /// The request asks for what the provider does not take: tags, metadata,
    /// tracking, an idempotency key, or an option of another provider.
    Unsupported,
    /// The provider refused a recipient of the message.
    RejectedRecipient,
    /// The provider refused for its rate limit or its quota.
    RateLimited,
    /// The provider did not take the credential, or the credential may not
    /// send.
    AuthFailed,
    /// The provider answered that it is down or failed on its side.
    ProviderDown,
    /// The provider asked to be asked again later, for a reason of the
    /// moment that is neither its rate limit nor an outage.
    Transient,
    /// The provider refused the request.
    Refused,
    /// The provider answered with a success that is not what its reference
    /// writes: no JSON object, one longer than is read, or a `Message-ID`
    /// that is not one (RFC 5322 §3.6.4).
    BadAnswer,
    /// The request got no answer: it was not sent, no connection was made,
    /// or the connection broke off or fell silent, as
    /// [`unanswered`](Error::unanswered) says.
    Unanswered,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::BadUrl => "bad_url",
            Self::BadDomain => "bad_domain",
            Self::BadUser => "bad_user",
            Self::BadCredentials => "bad_credentials",
            Self::AsciiOnly => "ascii_only",
            Self::BlindUnwritten => "blind_unwritten",
            Self::TooManyRecipients => "too_many_recipients",
            Self::TooLarge => "too_large",
            Self::InlineWithoutHtml => "inline_without_html",
            Self::BadTag => "bad_tag",
            Self::BadThread => "bad_thread",
            Self::BadId => "bad_id",
            Self::HoldsBoundary => "holds_boundary",
            Self::Unsupported => "unsupported",
            Self::RejectedRecipient => "rejected_recipient",
            Self::RateLimited => "rate_limited",
            Self::AuthFailed => "auth_failed",
            Self::ProviderDown => "provider_down",
            Self::Transient => "transient",
            Self::Refused => "refused",
            Self::BadAnswer => "bad_answer",
            Self::Unanswered => "unanswered",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BadUrl => "the base URL is not https, or plain http to this machine",
            Self::BadDomain => {
                "the sending domain is not labels of ASCII letters, digits and hyphens joined by \
                 single dots"
            }
            Self::BadUser => "the sending user is empty, . or ..",
            Self::BadCredentials => Credential::REFUSED,
            Self::AsciiOnly => "the provider takes addresses of ASCII alone",
            Self::BlindUnwritten => {
                "the provider reads the recipients from the message's fields alone, and the \
                 message has blind copies and no Bcc field: write it with its Bcc field, or send \
                 each blind copy a message of its own"
            }
            Self::TooManyRecipients => "the message names more recipients than the provider takes",
            Self::TooLarge => "the message is larger than the provider takes",
            Self::InlineWithoutHtml => "the message carries an inline part and no HTML to show it",
            Self::BadTag => {
                "a tag or a metadata entry holds characters the provider does not take, is longer \
                 than it takes or names a key twice, or there are more of them than it takes"
            }
            Self::BadThread => "the thread is not an id the provider gives",
            Self::BadId => "the message's id is not one the provider gives",
            Self::HoldsBoundary => "the message holds the boundary of the form it is sent in",
            Self::Unsupported => "the provider takes nothing of what is asked",
            Self::RejectedRecipient => "the provider refused a recipient",
            Self::RateLimited => "the provider refused for its rate limit or its quota",
            Self::AuthFailed => "the provider did not take the credential, or it may not send",
            Self::ProviderDown => "the provider failed on its side",
            Self::Transient => "the provider asked to be asked again later",
            Self::Refused => "the provider refused the request",
            Self::BadAnswer => "the provider answered with what its reference does not write",
            Self::Unanswered => "the request got no answer",
        })
    }
}

/// Why a provider's request was not written, or its answer did not take the
/// message: the kind, the provider, and what of its answer is part of the
/// reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    provider: Provider,
    /// What the provider answered: the status, its code, the wait it
    /// asked for and what its answer said, or the client's account of a
    /// request nothing answered, as every client of a service holds them.
    answered: ServiceAnswer,
    sizes: Option<(usize, usize)>,
    /// Whether it is about a message sent before, whose `Message-ID` was
    /// asked for, rather than one to send: the message is sent all the
    /// same.
    read_back: bool,
}

impl Error {
    /// An error of `kind`, of `provider`.
    pub(crate) const fn new(kind: Kind, provider: Provider) -> Self {
        Self {
            kind,
            provider,
            answered: ServiceAnswer::NONE,
            sizes: None,
            read_back: false,
        }
    }

    /// The same error, about a message sent before whose `Message-ID` was
    /// asked for.
    pub(crate) const fn reading_back(mut self) -> Self {
        self.read_back = true;
        self
    }

    /// That the request to `provider` went unanswered, as the client's
    /// `error` says.
    pub(crate) fn unanswered_as(provider: Provider, error: HttpError) -> Self {
        Self {
            answered: ServiceAnswer::unanswered(error),
            ..Self::new(Kind::Unanswered, provider)
        }
    }

    /// The same error, `count` where `most` may be: the bytes of a message
    /// or the recipients it names.
    pub(crate) fn sized(self, count: usize, most: usize) -> Self {
        Self {
            sizes: Some((count, most)),
            ..self
        }
    }

    /// The same error, the provider having answered `status` with its own
    /// `code`, asked to wait `retry_after`, and said `said`.
    pub(crate) fn answered(
        self,
        status: u16,
        code: Option<&str>,
        retry_after: Option<Duration>,
        said: Option<Quoted>,
    ) -> Self {
        Self {
            answered: ServiceAnswer::of(status)
                .coded(code)
                .waiting(retry_after)
                .saying(said),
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

    /// The provider the request was for.
    #[must_use]
    pub const fn provider(&self) -> Provider {
        self.provider
    }

    /// The status the provider answered with, where its answer is the
    /// reason.
    #[must_use]
    pub const fn status(&self) -> Option<u16> {
        self.answered.status()
    }

    /// The provider's own name for the refusal, such as Postmark's `406`,
    /// Resend's `validation_error` or Amazon SES's `MessageRejected`, where
    /// it named one of ASCII letters, digits and `_`, of at most
    /// [`MOST_CODE`](super::MOST_CODE) bytes.
    #[must_use]
    pub fn code(&self) -> Option<&str> {
        self.answered.code()
    }

    /// How long the provider asked to be left alone, by its `Retry-After`.
    /// The wait is the provider's word, with no ceiling: whoever waits
    /// decides how long is too long.
    #[must_use]
    pub const fn retry_after(&self) -> Option<Duration> {
        self.answered.retry_after()
    }

    /// What the provider's answer said, at most
    /// [`MOST_SAID`](lunarlight_http::call::MOST_SAID) characters of it
    /// with every credential withheld, where it answered with a body that
    /// was read.
    ///
    /// It is not part of the error's `Display`: a provider's words may name
    /// a recipient's address, so a caller that logs them chooses to.
    #[must_use]
    pub fn said(&self) -> Option<&Quoted> {
        self.answered.said()
    }

    /// How many bytes the message is, or how many recipients it names, and
    /// how many it may, where its size is the reason.
    #[must_use]
    pub const fn sizes(&self) -> Option<(usize, usize)> {
        self.sizes
    }

    /// How far the request got where it went unanswered, as the caller's
    /// client said: the kind of [`unanswered_by`](Self::unanswered_by).
    #[must_use]
    pub fn unanswered(&self) -> Option<UnansweredKind> {
        self.unanswered_by().map(HttpError::unanswered)
    }

    /// The client's account of why nothing answered, where nothing did:
    /// the URL it tried and its own words, without any credential. The
    /// error's own message leaves both out, and says only how far the
    /// request got.
    #[must_use]
    pub fn unanswered_by(&self) -> Option<&HttpError> {
        self.answered.unanswered_by()
    }

    /// Whether it is about a message sent before, whose `Message-ID` was
    /// asked for with [`Api::message_id_request`](super::Api::message_id_request)
    /// or read with [`Api::read_message_id`](super::Api::read_message_id):
    /// that message went out all the same, and only its field is unknown.
    #[must_use]
    pub const fn read_back(&self) -> bool {
        self.read_back
    }

    /// Whether the same request may pass if it is sent again later: the
    /// provider refused for its rate limit, failed on its side, or asked to
    /// be asked again, or the request went unanswered for a reason other
    /// than one that refuses it again, as `lunarlight_http` tells one.
    #[must_use]
    pub fn transient(&self) -> bool {
        match self.unanswered() {
            Some(how) => !how.refused_before_sending(),
            None => matches!(
                self.kind,
                Kind::RateLimited | Kind::ProviderDown | Kind::Transient
            ),
        }
    }

    /// Whether another provider may take the message this one did not:
    /// every reason is this provider's own, its bounds, its rules, its
    /// credential, its rate or its state, but two. A recipient it refused
    /// is refused for the recipient, an address that does not exist or one
    /// that bounced or complained, which no other provider is to be made
    /// to reach; and an inline part with no HTML to show it is refused by
    /// every provider.
    #[must_use]
    pub const fn elsewhere(&self) -> bool {
        !matches!(self.kind, Kind::RejectedRecipient | Kind::InlineWithoutHtml)
    }

    /// Whether the message may have reached the provider all the same: the
    /// request went unanswered after its connection was made, so it may
    /// have been taken, and sending it elsewhere may send it twice.
    #[must_use]
    pub fn perhaps_taken(&self) -> bool {
        match self.unanswered() {
            Some(how) => how.connected(),
            None => false,
        }
    }
}

/// The provider, the reason, then the status and the provider's code, the
/// wait it asked for and the sizes, where there are any; never what the
/// provider said.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.provider, self.kind)?;
        match (
            self.answered.status(),
            self.answered.code(),
            self.unanswered(),
        ) {
            (Some(status), Some(code), _) => write!(f, " ({status} {code})")?,
            (Some(status), None, _) => write!(f, " ({status})")?,
            (None, _, Some(how)) => write!(f, " ({})", how.name())?,
            _ => {}
        }
        if let Some(wait) = self.answered.retry_after() {
            write!(f, ", and asked to wait {} s", wait.as_secs_f64())?;
        }
        if let Some((count, most)) = self.sizes {
            let what = if matches!(self.kind, Kind::TooManyRecipients) {
                "recipients"
            } else {
                "bytes"
            };
            write!(f, ": it is {count} {what}, and may be {most}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
pub(crate) mod tests;
