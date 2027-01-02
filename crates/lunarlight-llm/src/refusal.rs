//! A provider's answer that is no success, told by its kind.
//!
//! Each provider names a failure its own way: Anthropic by its `error.type`
//! and an `error_code` beside it, `OpenAI` and the chat servers by
//! `error.type` and `error.code`, Gemini by the gRPC `status` and the
//! `reason` of its details, which mean what `vendors` says Google's words
//! mean to every client of Google's, Bedrock by the exception it names in
//! `x-amzn-ErrorType` or its body, read as `aws`'s protocol reads one,
//! and `TypeSafe` by its `detail`, a sentence, an object
//! or a list of what failed to validate. The status alone does not tell them apart: a 429 is
//! a rate limit to every provider but a spent budget to `OpenAI` and
//! Anthropic, and the one asks for a wait where the other asks for money;
//! Gemini answers a key that is not valid with a 400; Bedrock answers a
//! model that is not ready with a 429. So the words are read first, and
//! the status where no word is known.
//!
//! The status and the headers are read as [`Refusal`] reads them for every
//! client of a service, a `403` that asks for a wait a rate limit among
//! them; Anthropic's `529` for an overload and Bedrock's `424` for a model
//! that failed are the two statuses read here besides.
//!
//! A prompt longer than the model's context has no word of its own at
//! most providers, only a sentence, so it is told by the sentences the
//! providers' documentation and servers write. That is the one part read
//! from a message, and a provider that words it otherwise reads as
//! [`Kind::Rejected`], which still says what the provider said.

use std::time::Duration;

use lunarlight_aws::protocol::{error_name, throttled};
use lunarlight_http::{Refusal, Response};
use lunarlight_vendors::{Meaning, google};
use serde_json::Value;

use crate::answer::{json, quoted};
use crate::api::Limits;
use crate::error::{InferError, Kind};

/// The words that say the account has spent what it may: a wait does not
/// cure them.
const QUOTA: [&str; 9] = [
    "billing_error",
    "enforced_spend_limit_reached",
    "insufficient_quota",
    "credit_balance_exhausted",
    "organization_spend_limit_exceeded",
    "project_spend_limit_exceeded",
    "api_key_spend_limit_exceeded",
    "organization_usage_limit_exceeded",
    "payment_required",
];

/// The words that say the key was refused.
const UNAUTHORIZED: [&str; 7] = [
    "authentication_error",
    "permission_error",
    "invalid_api_key",
    "AccessDeniedException",
    "UnrecognizedClientException",
    "ExpiredTokenException",
    "InvalidSignatureException",
];

/// The words that say the provider or the model is overloaded for now.
const OVERLOADED: [&str; 4] = [
    "overloaded_error",
    "server_is_overloaded",
    "ServiceUnavailableException",
    "ModelNotReadyException",
];

/// The words that say a rate limit was reached, besides AWS's throttled
/// errors, which `aws`'s protocol names.
const RATE_LIMITED: [&str; 4] = [
    "rate_limit_error",
    "rate_limit_exceeded",
    "slow_down",
    "ServiceQuotaExceededException",
];

/// The words that say the prompt is too long.
const TOO_LONG: [&str; 3] = [
    "context_length_exceeded",
    "request_too_large",
    "max_tokens_exceeded",
];

/// The words that say the provider failed on its side.
const FAILED: [&str; 6] = [
    "api_error",
    "timeout_error",
    "server_error",
    "InternalServerException",
    "ModelErrorException",
    "ModelTimeoutException",
];

/// What the providers write, in lower case, of a prompt longer than the
/// model takes: Anthropic's "prompt is too long", `OpenAI`'s and vLLM's
/// "maximum context length", Gemini's "input token count … exceeds",
/// Bedrock's "input is too long" and "too many input tokens", and the
/// word `TypeSafe` names it by, `max_tokens_exceeded`, where its detail is a
/// sentence alone.
pub(crate) const TOO_LONG_SAID: [&str; 7] = [
    "prompt is too long",
    "maximum context length",
    "context window",
    "input token count",
    "input is too long",
    "too many input tokens",
    "max_tokens_exceeded",
];

/// What a refusal's body says of itself: its message and the words that
/// name its kind, and the delay Gemini asks for.
#[derive(Debug, Default)]
struct Told {
    message: Option<String>,
    words: Vec<String>,
    delay: Option<Duration>,
}

impl Told {
    /// Whether a word of the refusal is one of `words`.
    fn names(&self, words: &[&str]) -> bool {
        self.words.iter().any(|word| words.contains(&word.as_str()))
    }

    /// Whether a word of the refusal is one Google writes for `meaning`.
    fn means(&self, meaning: Meaning) -> bool {
        self.words
            .iter()
            .any(|word| google::meaning(word) == Some(meaning))
    }
}

/// What `body` says, in any of the providers' shapes.
fn told(body: &Value) -> Told {
    let mut told = Told::default();
    let error = body.get("error").filter(|error| error.is_object());
    let inner = error.unwrap_or(body);
    // TypeSafe's `detail`: a sentence, an object, or a list of what failed
    // to validate, the first of which is told.
    let detail = match body.get("detail") {
        Some(Value::Array(items)) => items.first(),
        detail => detail,
    };
    told.message = inner
        .get("message")
        .and_then(Value::as_str)
        .or_else(|| body.get("Message").and_then(Value::as_str))
        .or_else(|| body.get("error").and_then(Value::as_str))
        .or_else(|| detail.and_then(Value::as_str))
        .or_else(|| {
            detail.and_then(|detail| {
                ["message", "msg"]
                    .iter()
                    .find_map(|key| detail.get(key).and_then(Value::as_str))
            })
        })
        .map(str::to_owned);
    for key in ["type", "code"] {
        if let Some(word) = detail.and_then(|detail| detail.get(key).and_then(Value::as_str)) {
            told.words.push(word.to_owned());
        }
    }
    for key in ["type", "code", "status"] {
        if let Some(word) = inner
            .get(key)
            .and_then(Value::as_str)
            .filter(|word| *word != "error")
        {
            told.words.push(word.to_owned());
        }
    }
    if let Some(code) = inner
        .get("details")
        .and_then(|details| details.get("error_code").and_then(Value::as_str))
    {
        told.words.push(code.to_owned());
    }
    for detail in inner
        .get("details")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(reason) = detail.get("reason").and_then(Value::as_str) {
            told.words.push(reason.to_owned());
        }
        let retry = detail
            .get("@type")
            .and_then(Value::as_str)
            .is_some_and(|kind| kind.ends_with("RetryInfo"));
        if retry && told.delay.is_none() {
            told.delay = detail
                .get("retryDelay")
                .and_then(Value::as_str)
                .and_then(delay);
        }
    }
    told
}

/// The delay Gemini writes, as protobuf writes a duration in JSON: seconds
/// with an `s`, and a fraction where there is one, such as `34s` or
/// `1.5s`.
fn delay(written: &str) -> Option<Duration> {
    let seconds = written.strip_suffix('s')?;
    let (whole, fraction) = seconds.split_once('.').unwrap_or((seconds, ""));
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if whole.is_empty() || !digits(whole) || !digits(fraction) || fraction.len() > 9 {
        return None;
    }
    let nanos: String = format!("{fraction:0<9}");
    Some(Duration::new(whole.parse().ok()?, nanos.parse().ok()?))
}

/// The refusal `response` is, which did not succeed.
pub(crate) fn refused(response: &Response, limits: &Limits) -> InferError {
    let code = response.status;
    let body = response.body.as_deref().unwrap_or_default();
    let read = std::str::from_utf8(body)
        .ok()
        .and_then(|text| json(text, limits).ok());
    let mut told = read.as_ref().map(told).unwrap_or_default();
    let aws = error_name(response);
    let busy = aws.as_deref().is_some_and(throttled);
    told.words.extend(aws);
    let said = match &told.message {
        Some(message) => quoted(message, limits),
        None if read.is_none() => quoted(&String::from_utf8_lossy(body), limits),
        None => None,
    };
    let client = (400..500).contains(&code);
    let message = told.message.as_deref().unwrap_or_default().to_lowercase();
    let wait = || response.rate_limit_wait().or(told.delay);
    // What the status and headers alone say, which a word the provider
    // writes of its own can still tell otherwise.
    let by = |refusal: Refusal| response.refusal() == Some(refusal);
    let kind = if by(Refusal::Quota) || told.names(&QUOTA) || told.means(Meaning::Quota) {
        Kind::Quota
    } else if by(Refusal::Unauthorized)
        || told.names(&UNAUTHORIZED)
        || told.means(Meaning::Unauthorized)
    {
        Kind::Unauthorized
    } else if code == OVERLOADED_STATUS
        || by(Refusal::Overloaded)
        || told.names(&OVERLOADED)
        || told.means(Meaning::Overloaded)
    {
        Kind::Overloaded
    } else if by(Refusal::RateLimited)
        || busy
        || told.names(&RATE_LIMITED)
        || told.means(Meaning::RateLimited)
    {
        Kind::RateLimited
    } else if by(Refusal::TooLarge)
        || told.names(&TOO_LONG)
        || (client && TOO_LONG_SAID.iter().any(|said| message.contains(said)))
    {
        Kind::ContextTooLong
    } else if by(Refusal::ServerError)
        || told.names(&FAILED)
        || told.means(Meaning::Failed)
        || code == FAILED_DEPENDENCY
    {
        Kind::ServerError
    } else {
        Kind::Rejected
    };
    let error = InferError::answered(kind, code).saying(said);
    match kind {
        Kind::RateLimited | Kind::Overloaded => error.waiting(wait()),
        _ => error,
    }
}

/// Anthropic's status for an API that is overloaded, which no RFC names.
const OVERLOADED_STATUS: u16 = 529;

/// The status Bedrock answers a model that failed with.
const FAILED_DEPENDENCY: u16 = 424;

#[cfg(test)]
mod tests;
