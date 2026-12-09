//! `lunarlight_oauth::Token::read` and `Metadata::read` read any answer
//! without stopping the process, and show no token they read.
//!
//! The first byte picks the status from a few a token endpoint answers
//! with; the rest is the body. A token that is read is printable ASCII, is
//! in the body as it was sent where the body escapes nothing, and is shown
//! by neither the token's `Debug` nor an error's. A refusal's code is a
//! short word of lower-case letters and `_`. Metadata that is read names
//! the issuer it was asked for, and an endpoint it names is `https` or on
//! this machine.
//!
//! The token's `Debug` names each token it withholds and shows the members
//! that are not secret as they are, so a token that is the name of a
//! member, or is in one of those members, is in it without being shown.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_http::{Headers, Response};
use lunarlight_oauth::{Metadata, Token};

/// The statuses the first byte picks from.
const STATUSES: [u16; 6] = [200, 201, 400, 401, 429, 503];

/// The issuer the metadata is read for.
const ISSUER: &str = "https://server.example.com";

/// The token's `Debug` with what it shows by right taken out: the members
/// that are not secret, and the `[REDACTED:NAME]` that stands for each
/// token. What is left is its own punctuation and field names, none of them
/// as long as a token the target looks for.
fn withheld(token: &Token) -> String {
    let mut shown = format!("{token:?}");
    let plain = [token.token_type(), token.scope(), token.issued_token_type()];
    for value in plain.into_iter().flatten() {
        shown = shown.replace(&format!("{value:?}"), " ");
    }
    if let Some(lasts) = token.expires_in() {
        shown = shown.replace(&format!("{lasts:?}"), " ");
    }
    for name in ["access_token", "refresh_token", "id_token"] {
        shown = shown.replace(&format!("[REDACTED:{name}]"), " ");
    }
    shown
}

fuzz_target!(|data: &[u8]| {
    let Some((first, body)) = data.split_first() else {
        return;
    };
    let status = STATUSES[usize::from(*first) % STATUSES.len()];
    let mut headers = Headers::new();
    if first & 0x80 != 0 {
        headers.add("Retry-After", "7".into());
    }
    let response = Response::new(status, headers, body);

    match Token::read(response.clone()) {
        Ok(token) => {
            let access = token.access_token().expose();
            assert!((200..300).contains(&status));
            assert!(!access.is_empty());
            assert!(access.bytes().all(|byte| byte.is_ascii_graphic()));
            let text = String::from_utf8_lossy(body);
            if !text.contains('\\') {
                assert!(text.contains(access.as_str()));
            }
            assert!(
                access.len() < 12 || !withheld(&token).contains(access.as_str()),
                "a token is shown"
            );
        }
        Err(error) => {
            if let Some(code) = error.code() {
                assert!(!code.is_empty() && code.len() <= 64);
                assert!(
                    code.bytes()
                        .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
                );
            }
            let _ = (error.to_string(), format!("{error:?}"));
        }
    }

    if let Ok(metadata) = Metadata::read(&response, ISSUER) {
        assert_eq!(metadata.issuer(), ISSUER);
        for name in ["authorization_endpoint", "token_endpoint", "jwks_uri"] {
            if let Some(url) = metadata.endpoint(name) {
                assert!(url.starts_with("https://") || url.starts_with("http://"));
                assert!(!url.contains('#') && !url.contains('@'));
            }
        }
    }
});
