//! `lunarlight_mail::vendors::Api::read` reads any answer of each provider
//! without stopping the process.
//!
//! The first byte picks the provider and whether the answer carries a
//! `Retry-After` and an `X-Amzn-ErrorType`; the second picks the status
//! from those the providers answer with; the rest is the body. A message
//! taken is a `2xx`, with an id of printable ASCII within its bound and
//! none from Microsoft Graph, and a thread of the same only from Gmail. A
//! refusal is any other status, its code a word within its bound, its wait
//! asked for only where it is one to send again, and its excerpt within
//! its bound and what withholding its cut again adds: a cut that leaves a
//! value alone, as `Session: a` of `Session: a b`, puts the marker in its
//! place, of one character at least.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_http::call::MOST_SAID;
use lunarlight_http::{Headers, Response};
use lunarlight_mail::vendors::{Api, MOST_CODE, MOST_ID, Provider};
use lunarlight_secret::Secret;

/// The statuses the second byte picks from.
const STATUSES: [u16; 12] = [200, 202, 301, 400, 401, 403, 408, 413, 420, 422, 429, 503];

/// The API of each provider, which the first byte picks from.
fn apis() -> [Api; 6] {
    let key = || Secret::new("key".to_owned());
    [
        Api::postmark(key()).expect("a token a header carries"),
        Api::resend(key()).expect("a key a header carries"),
        Api::mailgun("mg.example.org", &key()).expect("a host name and a key Basic carries"),
        Api::graph_me(key()).expect("a token a header carries"),
        Api::gmail_me(key()).expect("a token a header carries"),
        Api::ses("https://email.us-east-1.amazonaws.com").expect("an https base"),
    ]
}

fuzz_target!(|data: &[u8]| {
    let [first, second, body @ ..] = data else {
        return;
    };
    let apis = apis();
    let api = &apis[usize::from(first % 0x40) % apis.len()];
    let status = STATUSES[usize::from(*second) % STATUSES.len()];
    let mut headers = Headers::new();
    if first & 0x80 != 0 {
        headers.add("Retry-After", "7".into());
    }
    if first & 0x40 != 0 {
        headers.add(
            "X-Amzn-ErrorType",
            "ThrottlingException:http://internal/".into(),
        );
    }
    let response = Response::new(status, headers, body);

    match api.read(&response) {
        Ok(sent) => {
            assert!((200..300).contains(&status));
            assert_eq!(sent.provider(), api.provider());
            if let Some(id) = sent.id() {
                assert!(api.provider() != Provider::Graph);
                assert!(!id.is_empty() && id.len() <= MOST_ID);
                assert!(id.bytes().all(|byte| byte.is_ascii_graphic()));
            }
            if let Some(thread) = sent.thread() {
                assert_eq!(api.provider(), Provider::Gmail);
                assert!(!thread.is_empty() && thread.len() <= MOST_ID);
                assert!(thread.bytes().all(|byte| byte.is_ascii_graphic()));
            }
        }
        Err(error) => {
            assert!(!(200..300).contains(&status));
            assert_eq!(error.status(), Some(status));
            if let Some(code) = error.code() {
                assert!(!code.is_empty() && code.len() <= MOST_CODE);
                assert!(
                    code.bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
                );
            }
            if error.retry_after().is_some() {
                assert!(error.transient());
            }
            if let Some(said) = error.said() {
                let marker = lunarlight_secret::REDACTED.chars().count();
                let most = MOST_SAID.saturating_mul(1 + marker);
                assert!(said.as_str().chars().count() <= most, "{said}");
            }
            let _ = (error.to_string(), format!("{error:?}"));
        }
    }
});
