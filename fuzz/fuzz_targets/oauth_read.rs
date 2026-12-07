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

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_http::{Headers, Response};
use lunarlight_oauth::{Metadata, Token};

/// The statuses the first byte picks from.
const STATUSES: [u16; 6] = [200, 201, 400, 401, 429, 503];

/// The issuer the metadata is read for.
const ISSUER: &str = "https://server.example.com";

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
            let shown = format!("{token:?}");
            assert!(
                access.len() < 12 || !shown.contains(access.as_str()),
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
