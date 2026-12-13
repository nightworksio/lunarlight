//! A provider's answer, read as the message sent or as the refusal it
//! names.
//!
//! Every provider answers a success with `2xx` and a refusal with its own
//! body. What is read of that body is the provider's id for the message, or
//! its own code for the refusal, never the rest of its words but as an
//! excerpt with every credential withheld: a provider's message may repeat
//! an address, a header or a key it was sent.

use std::time::Duration;

use lunarlight_http::{MediaReading, Response};
use lunarlight_json::{Document, Limits, Options, Step, Value, parse};

use super::{Api, Error, Kind, MOST_ANSWER_BYTES, MOST_CODE, Provider, Sent, kept_id};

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
    ///   `ThrottlingException`, which it answers with `400`
    ///   (<https://docs.aws.amazon.com/ses/latest/APIReference-V2/CommonErrors.html>),
    ///   and Gmail's `dailyLimitExceeded`, `rateLimitExceeded` and
    ///   `userRateLimitExceeded`, which it answers with `403`
    ///   (<https://developers.google.com/workspace/gmail/api/guides/handle-errors>).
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
    ///   take, and a redirect, which is never followed with a credential.
    pub fn read(&self, response: &Response) -> Result<Sent, Error> {
        let provider = self.provider;
        let document = response
            .body
            .as_deref()
            .filter(|body| body.len() <= MOST_ANSWER_BYTES)
            .and_then(object);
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
        let code = coded(provider, document.as_ref(), response);
        let kind = classified(provider, response.status, code.as_deref());
        let said = response
            .json_body(MediaReading::Strict)
            .err()
            .and_then(|refused| refused.said().cloned());
        let retry_after = waited(kind, response);
        Err(Error::new(kind, provider).answered(response.status, code, retry_after, said))
    }
}

/// `body`, read as one JSON object in which no member is named twice, where
/// it is one: a member named twice is read as the first by some readers and
/// the last by others, so such an answer names nothing.
fn object(body: &[u8]) -> Option<Document<'_>> {
    let text = std::str::from_utf8(body).ok()?;
    let read = parse(
        text,
        &Options::new().limits(Limits::default().bytes(MOST_ANSWER_BYTES).depth(MOST_DEPTH)),
    )
    .ok()?;
    let whole =
        matches!(read.root().value(), Value::Object(_)) && read.duplicates().next().is_none();
    whole.then_some(read)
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
/// bytes.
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
        return kept(aws_error(read, response)?);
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

/// The name of the error Amazon SES answered with, as AWS's REST JSON
/// protocol writes it: its header, which stands where its body is no JSON
/// at all, else its body's.
fn aws_error(read: Option<&Document<'_>>, response: &Response) -> Option<String> {
    let header = response
        .headers
        .get("x-amzn-errortype")
        .map(|value| value.expose().to_string());
    let named = header.or_else(|| {
        let read = read?;
        ["__type", "code"]
            .iter()
            .find_map(|name| member(read, &[name]))
            .map(str::to_owned)
    })?;
    let named = named.split(':').next().unwrap_or_default();
    let named = named.rsplit_once('#').map_or(named, |(_, shape)| shape);
    Some(named.to_owned())
}

/// The kind of refusal `status` and the provider's `code` name.
fn classified(provider: Provider, status: u16, code: Option<&str>) -> Kind {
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
        (Provider::Ses, Some("ThrottlingException" | "TooManyRequestsException"))
        | (
            Provider::Gmail,
            Some("dailyLimitExceeded" | "rateLimitExceeded" | "userRateLimitExceeded"),
        ) => Some(Kind::RateLimited),
        (Provider::Graph, Some("ErrorMessageSizeExceeded")) => Some(Kind::TooLarge),
        (Provider::Resend, Some("concurrent_idempotent_requests")) => Some(Kind::Transient),
        (Provider::Resend, Some("validation_error")) if status == 403 => Some(Kind::Refused),
        _ => None,
    };
    named.unwrap_or(match status {
        401 | 403 => Kind::AuthFailed,
        408 => Kind::Transient,
        413 => Kind::TooLarge,
        429 => Kind::RateLimited,
        MAILGUN_LIMITED if provider == Provider::Mailgun => Kind::RateLimited,
        500.. => Kind::ProviderDown,
        _ => Kind::Refused,
    })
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
