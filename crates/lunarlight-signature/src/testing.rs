//! What the tests of several modules need alike.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

/// What `future` answers, polled once: every future here answers at once.
pub(crate) fn now<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(answer) => answer,
        Poll::Pending => panic!("the future did not answer at once"),
    }
}

/// The bytes `text` writes in hexadecimal.
pub(crate) fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at.saturating_add(2)], 16).unwrap())
        .collect()
}

/// The key a fixture of `lunarlight-crypto` holds under `jwk`: a key an
/// RFC publishes.
fn published(fixture: &str) -> lunarlight_crypto::Jwk {
    let json: serde_json::Value = serde_json::from_str(fixture).unwrap();
    lunarlight_crypto::Jwk::read(json["jwk"].to_string().as_bytes()).unwrap()
}

/// The shared secret of RFC 7515, A.1.
pub(crate) fn shared() -> lunarlight_crypto::Jwk {
    published(include_str!(
        "../../lunarlight-crypto/fixtures/rfc7515-a1.json"
    ))
}

/// The RSA key pair of RFC 7515, A.2.
pub(crate) fn rsa() -> lunarlight_crypto::Jwk {
    published(include_str!(
        "../../lunarlight-crypto/fixtures/rfc7515-a2.json"
    ))
}

/// The key pair on P-256 of RFC 7515, A.3.
pub(crate) fn ec() -> lunarlight_crypto::Jwk {
    published(include_str!(
        "../../lunarlight-crypto/fixtures/rfc7515-a3.json"
    ))
}

/// The Ed25519 key pair of RFC 8037.
pub(crate) fn ed25519() -> lunarlight_crypto::Jwk {
    published(include_str!(
        "../../lunarlight-crypto/fixtures/rfc8037-a.json"
    ))
}
