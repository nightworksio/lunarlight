//! `lunarlight_signin` reads what any request carries to prove who sent it,
//! without stopping the process: a bearer token, and where a request that
//! changes something came from.
//!
//! A token is answered only where one `Authorization` of the `Bearer` scheme
//! carries one, and it is one word. A request that carries no session is let
//! through unless its browser says another site's page sent it.

#![no_main]

use http::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue, ORIGIN};
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_signin::{Bearers, CSRF_HEADER, Csrf, SignInRefusal};

#[derive(Debug, Arbitrary)]
struct Case {
    method: String,
    headers: Vec<(u8, Vec<u8>)>,
    body: Vec<u8>,
}

/// The headers a sign-in reads, the fuzzer's choice by its remainder.
const NAMES: [HeaderName; 5] = [
    AUTHORIZATION,
    ORIGIN,
    CONTENT_TYPE,
    HeaderName::from_static("sec-fetch-site"),
    HeaderName::from_static(CSRF_HEADER),
];

fuzz_target!(|case: Case| {
    let mut headers = HeaderMap::new();
    for (name, value) in case.headers.iter().take(16) {
        if let Ok(value) = HeaderValue::from_bytes(value) {
            headers.append(NAMES[usize::from(*name) % NAMES.len()].clone(), value);
        }
    }
    if let Ok(token) = Bearers::presented(&headers) {
        let token = token.expose();
        assert_eq!(headers.get_all(AUTHORIZATION).iter().count(), 1);
        assert!(!token.is_empty() && !token.contains([' ', '\t', ',']));
    }

    let Ok(method) = http::Method::from_bytes(case.method.as_bytes()) else {
        return;
    };
    let csrf = Csrf::new(["https://notes.example"]).expect("an origin");
    let checked = csrf.check(&method, &headers, &case.body, None);
    assert!(matches!(checked, Ok(()) | Err(SignInRefusal::CrossOrigin)));
    if !headers.contains_key(ORIGIN) && !headers.contains_key("sec-fetch-site") {
        assert!(checked.is_ok());
    }
});
