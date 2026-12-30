//! A service's answer that is no success, told by its kind.
//!
//! Each service names a failure its own way: DeepL by its status alone,
//! `456` for a spent quota among them, with a `message`; Google by the gRPC
//! `status` and the `reason` of its details, or in its Basic API by the
//! `reason` of each of its `errors`; Azure by a six-digit `code`, its
//! status and three digits more; and a LibreTranslate server by its status
//! and an `error`, a sentence. The status alone does not tell them apart:
//! Azure answers a spent free tier with a `403`, Google a key that is not
//! valid with a `400` and a project whose billing is off with a `403`. So
//! the words are read first, and then the status and the headers as
//! `http`'s [`Refusal`] reads them for every client of a service.
//!
//! A language a service does not translate has no word of its own at
//! DeepL, at Google and at a LibreTranslate server, only a sentence, so it
//! is told by the sentences each writes. Google writes that a target or a
//! source language "is invalid", and its Basic API `Invalid Value` of its
//! `target` or `source`, the only values of its request a caller's choice
//! can make invalid. That is the one part read from a message, and a
//! service that words it otherwise reads as [`Kind::Rejected`], which
//! still says what the service said.

use lunarlight_http::{Refusal, Response};
use lunarlight_secret::withheld::Quoted;
use serde_json::Value;

use crate::api::{Limits, Service};
use crate::error::{Error, Kind};
use crate::read::json;

/// The kind a word names that Google writes of a refusal, the gRPC
/// `status` or a `reason`, where it names one.
///
/// The account has spent what it may, or pays for nothing, which a wait
/// does not cure; the key or the token was refused; or a rate limit was
/// reached.
fn word(written: &str) -> Option<Kind> {
    Some(match written {
        "BILLING_DISABLED" | "dailyLimitExceeded" | "quotaExceeded" => Kind::Quota,
        "API_KEY_INVALID"
        | "keyInvalid"
        | "UNAUTHENTICATED"
        | "PERMISSION_DENIED"
        | "SERVICE_DISABLED"
        | "ACCESS_TOKEN_EXPIRED" => Kind::Unauthorized,
        "RATE_LIMIT_EXCEEDED"
        | "rateLimitExceeded"
        | "userRateLimitExceeded"
        | "RESOURCE_EXHAUSTED" => Kind::RateLimited,
        _ => return None,
    })
}

/// What DeepL writes, in lower case, of a language it does not translate:
/// `value for 'target_lang' not supported`, or for `source_lang`.
const DEEPL_UNSUPPORTED: &str = "_lang' not supported";

/// What Google writes, in lower case, of a language it does not translate,
/// to or from.
const GOOGLE_UNSUPPORTED: [&str; 2] = ["target language is invalid", "source language is invalid"];

/// What Google's Basic API writes, in lower case, of a value of its request
/// it does not take, the language among them.
const GOOGLE_BASIC_INVALID: &str = "invalid value";

/// The values of a Basic request that name a language, as Google writes
/// the `location` of what it refused.
const GOOGLE_BASIC_LANGUAGES: [&str; 2] = ["target", "source"];

/// What a LibreTranslate server writes, in lower case, at the end of its
/// refusal of a language it does not translate: "xx is not supported".
const LIBRE_UNSUPPORTED: &str = " is not supported";

/// What a LibreTranslate server writes, in lower case, of two languages it
/// translates but not from the one to the other.
const LIBRE_UNAVAILABLE: &str = "is not available as a target language";

/// DeepL's status for a quota that is spent.
const DEEPL_QUOTA: u16 = 456;

/// The status DeepL documents beside `429` for too many requests.
const TOO_MANY_REQUESTS: u16 = 529;

/// What a refusal's body says of itself: its message, the kinds its words
/// name, each as [`word`] reads it and in the order they are written,
/// Azure's code, and the `location` of each of the Basic API's `errors`
/// that names one.
#[derive(Debug, Default)]
struct Told {
    message: Option<String>,
    named: Vec<Kind>,
    code: Option<u64>,
    located: Vec<String>,
}

/// What `body` says, in any of the services' shapes.
fn told(body: &Value) -> Told {
    let mut told = Told::default();
    let error = body.get("error");
    let inner = error.filter(|error| error.is_object()).unwrap_or(body);
    told.message = inner
        .get("message")
        .and_then(Value::as_str)
        .or_else(|| error.and_then(Value::as_str))
        .map(str::to_owned);
    told.code = inner.get("code").and_then(Value::as_u64);
    if let Some(status) = inner.get("status").and_then(Value::as_str) {
        told.named.extend(word(status));
    }
    for key in ["details", "errors"] {
        for detail in inner
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(reason) = detail.get("reason").and_then(Value::as_str) {
                told.named.extend(word(reason));
            }
            if let Some(location) = detail.get("location").and_then(Value::as_str) {
                told.located.push(location.to_owned());
            }
        }
    }
    told
}

/// The kind Azure's six-digit `code` names, where it names one.
fn azure(code: u64) -> Option<Kind> {
    Some(match code {
        403_001 => Kind::Quota,
        400_003 | 400_019 | 400_023 | 400_035 | 400_036 => Kind::UnsupportedLanguage,
        400_050 | 400_077 => Kind::TooLarge,
        400_072 => Kind::TooMany,
        408_001 | 503_000..=503_999 => Kind::Overloaded,
        401_000..=401_999 | 403_000..=403_999 => Kind::Unauthorized,
        429_000..=429_999 => Kind::RateLimited,
        500_000..=500_999 => Kind::ServerError,
        _ => return None,
    })
}

/// The kind the status and headers alone say, as `http`'s [`Refusal`]
/// reads them, which a word the service writes of its own can still tell
/// otherwise.
const fn by_status(refusal: Option<Refusal>) -> Kind {
    match refusal {
        Some(Refusal::Unauthorized) => Kind::Unauthorized,
        Some(Refusal::Quota) => Kind::Quota,
        Some(Refusal::RateLimited) => Kind::RateLimited,
        Some(Refusal::Overloaded) => Kind::Overloaded,
        Some(Refusal::TooLarge) => Kind::TooLarge,
        Some(Refusal::Gone) => Kind::NotFound,
        Some(Refusal::ServerError) => Kind::ServerError,
        _ => Kind::Rejected,
    }
}

/// The refusal `response` is, which `service` answered and which did not
/// succeed.
pub(crate) fn refused(response: &Response, service: Service, limits: &Limits) -> Error {
    let code = response.status;
    let body = response.body.as_deref().unwrap_or_default();
    let read = std::str::from_utf8(body)
        .ok()
        .and_then(|text| json(text, limits).ok());
    let told = read.as_ref().map(told).unwrap_or_default();
    let said = match &told.message {
        Some(message) => Quoted::of(message, limits.most_excerpt()),
        None if read.is_none() => Quoted::of(&String::from_utf8_lossy(body), limits.most_excerpt()),
        None => None,
    };
    let message = told.message.as_deref().unwrap_or_default().to_lowercase();
    let language = (400..500).contains(&code)
        && match service {
            Service::DeepL => message.contains(DEEPL_UNSUPPORTED),
            Service::Google => GOOGLE_UNSUPPORTED
                .iter()
                .any(|sentence| message.contains(sentence)),
            Service::GoogleBasic => {
                message == GOOGLE_BASIC_INVALID
                    && told
                        .located
                        .iter()
                        .all(|location| GOOGLE_BASIC_LANGUAGES.contains(&location.as_str()))
            }
            Service::LibreTranslate => {
                message.ends_with(LIBRE_UNSUPPORTED) || message.contains(LIBRE_UNAVAILABLE)
            }
            _ => false,
        };
    // `456` and `529` are DeepL's own: any other service's is read by its
    // class alone.
    let deepl = service == Service::DeepL;
    let kind = if let Some(kind) = told
        .code
        .filter(|_| service == Service::Azure)
        .and_then(azure)
    {
        kind
    } else if (deepl && code == DEEPL_QUOTA) || told.named.contains(&Kind::Quota) {
        Kind::Quota
    } else if told.named.contains(&Kind::Unauthorized) {
        Kind::Unauthorized
    } else if (deepl && code == TOO_MANY_REQUESTS) || told.named.contains(&Kind::RateLimited) {
        Kind::RateLimited
    } else if language {
        Kind::UnsupportedLanguage
    } else {
        by_status(response.refusal())
    };
    let error = Error::answered(kind, code).saying(said);
    match kind {
        Kind::RateLimited | Kind::Overloaded => error.waiting(response.rate_limit_wait()),
        _ => error,
    }
}

#[cfg(test)]
mod tests;
