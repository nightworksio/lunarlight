//! A provider's answer, read as the message sent or as the refusal it
//! names.
//!
//! Every provider answers a success with `2xx` and a refusal with its own
//! body. What is read of that body is the provider's id for the message, or
//! its own code for the refusal, never the rest of its words but as an
//! excerpt with every credential withheld: a provider's message may repeat
//! an address, a header or a key it was sent.

use std::time::Duration;

use lunarlight_aws::protocol::{error_name, throttled};
use lunarlight_http::{MediaReading, Refusal, Response};
use lunarlight_json::{Document, Limits, Options, Step, Value, parse_object};
use lunarlight_vendors::{Meaning, google};

use super::{Api, Error, Kind, MOST_ANSWER_BYTES, MOST_CODE, Provider, Sent, kept_id};
use crate::MessageId;

/// How deep an answer is read. An id is a member of the top object, and a
/// code at most one object below it.
const MOST_DEPTH: usize = 8;

/// The status Mailgun answers where a domain sends to more recipients than
/// its rate allows, in place of `429`
/// (<https://documentation.mailgun.com/docs/mailgun/api-reference/api-overview>,
/// "Rate Limits").
const MAILGUN_LIMITED: u16 = 420;

impl Api {
    /// What `response`, the answer to a request it wrote, says: the message
    /// sent, with the provider's id for it where it gave one, or why not.
    ///
    /// A success is any `2xx`, as each provider documents it: Microsoft
    /// Graph's `202` with no body, the others' JSON with an id, Gmail's the
    /// `id` of the message it sent and the `threadId` of the thread it
    /// filed it in, each kept where it is at most
    /// [`MOST_ID`](super::MOST_ID) bytes of printable ASCII. The message
    /// was taken whatever the id is, so an id that cannot be kept is
    /// dropped, and nothing else of a success is read.
    ///
    /// # Errors
    ///
    /// For any other status, with the status, the provider's own code for
    /// the refusal where it names one, the wait its `Retry-After` asks for,
    /// and an excerpt of what it said, withheld:
    ///
    /// - [`Kind::RejectedRecipient`] where the provider names a recipient
    ///   as the reason: Postmark's `406`, an inactive recipient
    ///   (<https://postmarkapp.com/developer/api/overview>, "API error
    ///   codes"), and Microsoft Graph's `ErrorInvalidRecipients`.
    /// - [`Kind::RateLimited`] for `429`, Mailgun's `420`, Amazon SES's
    ///   throttling errors, `aws`'s
    ///   [`THROTTLED`](lunarlight_aws::protocol::THROTTLED) such as
    ///   `ThrottlingException`, which it answers with `400`
    ///   (<https://docs.aws.amazon.com/ses/latest/APIReference-V2/CommonErrors.html>),
    ///   and Gmail's `rateLimitExceeded` and `userRateLimitExceeded`, which
    ///   it answers with `403`
    ///   (<https://developers.google.com/workspace/gmail/api/guides/handle-errors>).
    ///   Gmail's reasons mean what `lunarlight-vendors` says Google's words
    ///   mean to every client of Google's.
    /// - [`Kind::TooLarge`] for `413`, and Microsoft Graph's
    ///   `ErrorMessageSizeExceeded`.
    /// - [`Kind::AuthFailed`] for `401` and `403`, Postmark's `10` and
    ///   `1480`, a token it does not take and an address it may not be used
    ///   from, and Amazon SES's errors of a key or a signature; but for
    ///   Resend's `403` `validation_error`, which refuses an unverified
    ///   domain or a recipient its test address may not reach
    ///   (<https://resend.com/docs/api-reference/errors>).
    /// - [`Kind::ProviderDown`] for `5xx`.
    /// - [`Kind::Transient`] for `408`, and Resend's
    ///   `concurrent_idempotent_requests`, a request of the same key still
    ///   being carried out.
    /// - [`Kind::Refused`] for any other: a request the provider does not
    ///   take, a redirect, which is never followed with a credential, and
    ///   Gmail's `dailyLimitExceeded`, a quota for the day that a wait of
    ///   moments does not cure, so that it is not sent again all day.
    pub fn read(&self, response: &Response) -> Result<Sent, Error> {
        let provider = self.provider;
        let document = read_within(response, MOST_ANSWER_BYTES);
        if response.succeeded() {
            let id = match provider {
                Provider::Graph => None,
                _ => document
                    .as_ref()
                    .and_then(|read| identified(provider, read)),
            };
            let thread = match provider {
                Provider::Gmail => document
                    .as_ref()
                    .and_then(|read| kept_as_id(member(read, &["threadId"]))),
                _ => None,
            };
            return Ok(Sent {
                provider,
                id,
                thread,
            });
        }
        Err(self.refusal(response, document.as_ref()))
    }

    /// What `response`, the answer to a
    /// [`message_id_request`](Self::message_id_request), says: the
    /// `Message-ID` field Resend wrote into the message it sent, its
    /// `message_id`, read as [`MessageId::parse`] reads one, so the next
    /// message replies to it with
    /// [`Message::in_reply_to`](crate::Message::in_reply_to). `None` where
    /// the answer names none, its `message_id` `null` or left out, as
    /// Resend's reference allows.
    ///
    /// # Errors
    ///
    /// Each [`read_back`](Error::read_back):
    ///
    /// - [`Kind::Unsupported`] where the provider is not Resend.
    /// - [`Kind::BadAnswer`] where a success is no JSON object, is longer
    ///   than the request asked to read, names a member twice, or has a
    ///   `message_id` that is neither `null` nor a message id.
    /// - For any other status, a refusal as [`read`](Self::read) names
    ///   one: Resend's `not_found` for an id it sent nothing as is
    ///   [`Kind::Refused`], and its `restricted_api_key`, a key made to
    ///   send alone, is [`Kind::AuthFailed`].
    pub fn read_message_id(&self, response: &Response) -> Result<Option<MessageId>, Error> {
        let provider = self.provider;
        if provider != Provider::Resend {
            return Err(Error::new(Kind::Unsupported, provider).reading_back());
        }
        let document = read_within(response, self.most_read_back());
        if !response.succeeded() {
            return Err(self.refusal(response, document.as_ref()).reading_back());
        }
        let unread = || {
            Error::new(Kind::BadAnswer, provider)
                .answered(response.status, None, None, None)
                .reading_back()
        };
        let read = document.ok_or_else(unread)?;
        match read
            .find(&[Step::Key("message_id")])
            .map(|node| node.value())
        {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(id)) => MessageId::parse(id).map(Some).map_err(|_| unread()),
            Some(_) => Err(unread()),
        }
    }

    /// The refusal `response` names, a status other than `2xx`, `document`
    /// its body where it is a JSON object: its kind, with the status, the
    /// provider's own code for it, the wait its `Retry-After` asks for and
    /// an excerpt of what it said, withheld.
    fn refusal(&self, response: &Response, document: Option<&Document<'_>>) -> Error {
        let provider = self.provider;
        let code = coded(provider, document, response);
        let kind = classified(provider, response, code.as_deref());
        let said = response
            .json_body(MediaReading::Strict)
            .err()
            .and_then(|refused| refused.said().cloned());
        let retry_after = waited(kind, response);
        Error::new(kind, provider).answered(response.status, code.as_deref(), retry_after, said)
    }
}

/// The body of `response`, read as [`object`] reads one, where it is at
/// most `most` bytes: a client that read more than the request asked for
/// hands over nothing more that is read.
fn read_within(response: &Response, most: usize) -> Option<Document<'_>> {
    response
        .body
        .as_deref()
        .filter(|body| body.len() <= most)
        .and_then(|body| object(body, most))
}

/// `body`, read as one JSON object of at most `most` bytes in which no
/// member is named twice, where it is one: a member named twice is read as
/// the first by some readers and the last by others, so such an answer
/// names nothing.
fn object(body: &[u8], most: usize) -> Option<Document<'_>> {
    let limits = Limits::default().bytes(most).depth(MOST_DEPTH);
    parse_object(body, &Options::new().limits(limits)).ok()
}

/// The text of the member at `path` of `read`, where there is one.
fn member<'a>(read: &'a Document<'_>, path: &[&str]) -> Option<&'a str> {
    let mut node = read.root();
    for name in path {
        node = match node.value() {
            Value::Object(members) => members.get(name)?,
            _ => return None,
        };
    }
    node.as_str()
}

/// The provider's id for the message a success names, where it is kept:
/// Postmark's `MessageID`, Resend's and Mailgun's `id`, and Amazon SES's
/// `MessageId`.
fn identified(provider: Provider, read: &Document<'_>) -> Option<String> {
    let name = match provider {
        Provider::Postmark => "MessageID",
        Provider::Ses => "MessageId",
        _ => "id",
    };
    kept_as_id(member(read, &[name]))
}

/// `id`, where it is one that is kept: an id the caller can log and send
/// back, which [`kept_id`] says.
fn kept_as_id(id: Option<&str>) -> Option<String> {
    id.filter(|id| kept_id(id)).map(str::to_owned)
}

/// The provider's own code for the refusal `read` answers, where it names
/// one that is kept: ASCII letters, digits and `_`, at most [`MOST_CODE`]
/// bytes, and Amazon SES's as every client of AWS's JSON protocols keeps
/// one, by `aws`'s [`error_name`].
///
/// Postmark's is its numeric `ErrorCode`; Resend's its `name`; Microsoft
/// Graph's its error's `code` (<https://learn.microsoft.com/en-us/graph/errors>);
/// Gmail's the `reason` of the first of its error's `errors`, which its
/// guide to its errors says to tell them by
/// (<https://developers.google.com/workspace/gmail/api/guides/handle-errors>);
/// and Amazon SES's its `X-Amzn-ErrorType`, else its body's `__type` or
/// `code`, cut before a `:` and after a `#`, as AWS's REST JSON protocol
/// names an error
/// (<https://smithy.io/2.0/aws/protocols/aws-restjson1-protocol.html>,
/// "Operation error serialization"). Mailgun names none: its refusal is a
/// sentence.
fn coded(provider: Provider, read: Option<&Document<'_>>, response: &Response) -> Option<String> {
    if provider == Provider::Ses {
        return error_name(response);
    }
    let read = read?;
    let named = match provider {
        // Postmark's code is a whole number, written in digits alone.
        Provider::Postmark => match read.find(&[Step::Key("ErrorCode")])?.value() {
            Value::Number(number) if number.bytes().all(|byte| byte.is_ascii_digit()) => {
                Some(number.to_owned())
            }
            _ => None,
        },
        Provider::Resend => member(read, &["name"]).map(str::to_owned),
        Provider::Graph => member(read, &["error", "code"]).map(str::to_owned),
        Provider::Gmail => {
            let reason = [
                Step::Key("error"),
                Step::Key("errors"),
                Step::Index(0),
                Step::Key("reason"),
            ];
            read.find(&reason)?.as_str().map(str::to_owned)
        }
        _ => None,
    }?;
    kept(named)
}

/// `named`, where it is a code that is kept.
fn kept(named: String) -> Option<String> {
    let word = (1..=MOST_CODE).contains(&named.len())
        && named
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    word.then_some(named)
}

/// The kind of refusal `response` is, by the provider's `code` where it says
/// one, or else by its status and headers.
fn classified(provider: Provider, response: &Response, code: Option<&str>) -> Kind {
    let named = match (provider, code) {
        (Provider::Postmark, Some("406")) | (Provider::Graph, Some("ErrorInvalidRecipients")) => {
            Some(Kind::RejectedRecipient)
        }
        (Provider::Postmark, Some("10" | "1480"))
        | (
            Provider::Ses,
            Some(
                "AccessDeniedException"
                | "ExpiredTokenException"
                | "IncompleteSignature"
                | "InvalidSignatureException"
                | "MissingAuthenticationTokenException"
                | "NotAuthorized"
                | "UnrecognizedClientException",
            ),
        ) => Some(Kind::AuthFailed),
        (Provider::Ses, Some(code)) if throttled(code) => Some(Kind::RateLimited),
        (Provider::Gmail, Some(code)) => google::meaning(code).map(gmail),
        (Provider::Graph, Some("ErrorMessageSizeExceeded")) => Some(Kind::TooLarge),
        (Provider::Resend, Some("concurrent_idempotent_requests")) => Some(Kind::Transient),
        (Provider::Resend, Some("validation_error")) if response.status == 403 => {
            Some(Kind::Refused)
        }
        _ => None,
    };
    named.unwrap_or_else(|| by_status(provider, response))
}

/// The kind the status and headers of `response` alone say, as `http` reads
/// them: a `403` that asks for a wait is a rate limit, and not a credential
/// refused. What a request to send makes of the rest is its own: a `408` is
/// sent again, and any failure of the provider's is that it is down.
fn by_status(provider: Provider, response: &Response) -> Kind {
    match response.refusal() {
        Some(Refusal::RateLimited) => Kind::RateLimited,
        Some(Refusal::Unauthorized) => Kind::AuthFailed,
        Some(Refusal::TooLarge) => Kind::TooLarge,
        _ => match response.status {
            408 => Kind::Transient,
            MAILGUN_LIMITED if provider == Provider::Mailgun => Kind::RateLimited,
            500.. => Kind::ProviderDown,
            _ => Kind::Refused,
        },
    }
}

/// The kind a refusal of Gmail's is where Google's word for it means
/// `meaning`. A quota spent is refused, as no wait of moments cures it; a
/// service overloaded or failed, and whatever else a word means, is down.
const fn gmail(meaning: Meaning) -> Kind {
    match meaning {
        Meaning::Quota => Kind::Refused,
        Meaning::Unauthorized => Kind::AuthFailed,
        Meaning::RateLimited => Kind::RateLimited,
        _ => Kind::ProviderDown,
    }
}

/// The wait `response` asks for where a refusal of `kind` is one to send
/// again: its `Retry-After`, and nothing else. A rate limit's reset fields
/// are each provider's own, Mailgun's in milliseconds where others write
/// seconds, so none is read as a wait.
fn waited(kind: Kind, response: &Response) -> Option<Duration> {
    matches!(
        kind,
        Kind::RateLimited | Kind::ProviderDown | Kind::Transient
    )
    .then(|| response.retry_after())
    .flatten()
}
