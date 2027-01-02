//! AWS's JSON protocols: the request an action of a JSON service is, and
//! the name of the error a refusal answers with.
//!
//! `DynamoDB`, SQS, Secrets Manager and most of AWS's later services speak
//! `awsJson1_0` or `awsJson1_1`: each action is a `POST` to the service's
//! root, its name in `X-Amz-Target` and its parameters one JSON object.
//! Those and the services of `restJson1`, such as Amazon SES's v2 API and
//! Bedrock, name the error of a refusal in one way: in the
//! `X-Amzn-ErrorType` header, else in the body's `__type` or `code`, cut
//! before a `:` and after a `#`
//! (<https://smithy.io/2.0/aws/protocols/aws-json-1_0-protocol.html>,
//! "Operation error serialization"). So every client of one reads the
//! name here, under one rule, and a name one client keeps is the name
//! every other keeps.
//!
//! The name is all a client reads of a refusal by rule. Its message may
//! quote the request, and with it the session token the request was signed
//! with, so a name is held to an alphabet and a bound that no token passes
//! through: ASCII letters and digits alone, at most [`MOST_ERROR_NAME`]
//! bytes. AWS writes the name of each of its errors so, and a session
//! token is hundreds of base64 characters, `+`, `/` and `=` among them.
//! What fails the rule is no name at all, so a client says the status
//! alone.

use lunarlight_http::{Method, Request, Response};
use lunarlight_json::{Limits, Options, parse_object};
use lunarlight_secret::SecretText;

use crate::endpoint::Endpoint;
use crate::json::member;

/// The longest error name that is kept. AWS's longest are some forty
/// bytes, such as `ItemCollectionSizeLimitExceededException`.
pub const MOST_ERROR_NAME: usize = 64;

/// The most bytes of a refusal's body, 64 KiB, that are read for its error's name.
/// A refusal is a name and a sentence; a longer body names nothing, and
/// its header still may.
pub const MOST_ERROR_BYTES: usize = 65_536;

/// How deep a refusal's body is read: its name is a member of the top
/// object.
pub const MOST_ERROR_DEPTH: usize = 8;

/// The header `restJson1` names a refusal's error in, which the JSON
/// protocols may send too: where it is there, it is the name, whatever the
/// body says.
pub const ERROR_TYPE: &str = "x-amzn-errortype";

/// The members of a refusal's body that name its error, in the order they
/// are read.
const NAMED_BY: [&str; 2] = ["__type", "code"];

/// The errors that say AWS was too busy for the request, which has the
/// status of one that says the request is wrong: the same request may pass
/// later.
///
/// They are the AWS SDKs' throttling errors, which each SDK's standard
/// retry asks again after, and SQS's `KmsThrottled`, for the key its queue
/// is encrypted with.
pub const THROTTLED: [&str; 15] = [
    "Throttling",
    "ThrottlingException",
    "ThrottledException",
    "RequestThrottledException",
    "TooManyRequestsException",
    "ProvisionedThroughputExceededException",
    "TransactionInProgressException",
    "RequestLimitExceeded",
    "BandwidthLimitExceeded",
    "LimitExceededException",
    "RequestThrottled",
    "SlowDown",
    "PriorRequestNotComplete",
    "EC2ThrottledException",
    "KmsThrottled",
];

/// Which of AWS's JSON protocols a service speaks: each is a media type a
/// request is sent as, and the same request besides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum JsonVersion {
    /// `awsJson1_0`, as `DynamoDB` and SQS speak it.
    V1_0,
    /// `awsJson1_1`, as Secrets Manager speaks it.
    V1_1,
}

impl JsonVersion {
    /// The media type a request is sent as.
    #[must_use]
    pub const fn media_type(self) -> &'static str {
        match self {
            Self::V1_0 => "application/x-amz-json-1.0",
            Self::V1_1 => "application/x-amz-json-1.1",
        }
    }
}

/// The request for the action `target`, such as
/// `DynamoDB_20120810.GetItem`, with the parameters `body`, a JSON object,
/// to the service at `endpoint`: a `POST` to its root, sent as `version`'s
/// media type with the action in `X-Amz-Target`, to be signed with a
/// [`Signer`](crate::Signer) and sent.
///
/// The body is sealed, shown by its length alone: the parameters are the
/// caller's, and an item, a message or a name among them may be a
/// credential.
#[must_use]
pub fn json_request(
    endpoint: &Endpoint,
    version: JsonVersion,
    target: &str,
    body: impl Into<Vec<u8>>,
) -> Request {
    Request::new(Method::Post, SecretText::plain(endpoint.at("/")))
        .header("Content-Type", SecretText::plain(version.media_type()))
        .header("X-Amz-Target", SecretText::plain(target))
        .sealed_body(body)
}

/// The name of the error `response` answers with, where it names one that
/// is kept: its [`ERROR_TYPE`] header where it has one, else the body's
/// `__type`, else its `code`, cut before a `:` and after a `#`.
///
/// `com.amazonaws.dynamodb.v20120810#ResourceNotFoundException` and
/// `ThrottlingException:http://internal.amazon.com/coral/com.amazon.coral.service/`
/// each name the part a client matches. The body is read where it is one
/// JSON object of at most [`MOST_ERROR_BYTES`] bytes and [`MOST_ERROR_DEPTH`]
/// levels in which no member is named twice: one named twice is read as
/// the first by some readers and the last by others. A name that is not
/// ASCII letters and digits alone, from one to [`MOST_ERROR_NAME`] bytes,
/// is none, and a header that holds one is not passed over for the body.
#[must_use]
pub fn error_name(response: &Response) -> Option<String> {
    if let Some(header) = response.headers.get(ERROR_TYPE) {
        return kept(&header.expose()).map(str::to_owned);
    }
    let body = response.body.as_deref()?;
    let limits = Limits::default()
        .bytes(MOST_ERROR_BYTES)
        .depth(MOST_ERROR_DEPTH);
    let document = parse_object(body, &Options::new().limits(limits)).ok()?;
    let root = document.root();
    let written = NAMED_BY
        .into_iter()
        .find_map(|name| member(&root, name)?.as_str())?;
    kept(written).map(str::to_owned)
}

/// The name `written` holds, before any `:` and after any `#`, where it is
/// one that is kept.
fn kept(written: &str) -> Option<&str> {
    let before = written.split(':').next().unwrap_or_default();
    let name = before.rsplit('#').next().unwrap_or_default();
    let word = (1..=MOST_ERROR_NAME).contains(&name.len())
        && name.bytes().all(|byte| byte.is_ascii_alphanumeric());
    word.then_some(name)
}

/// Whether the error `name` says AWS was too busy, so that the request may
/// pass later: one of [`THROTTLED`].
#[must_use]
pub fn throttled(name: &str) -> bool {
    THROTTLED.contains(&name)
}

#[cfg(test)]
mod tests;
