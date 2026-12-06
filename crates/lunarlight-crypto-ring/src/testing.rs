//! The published keys and signatures the tests are held to, read from
//! `lunarlight-crypto`'s fixtures, and the helpers that read them.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use lunarlight_crypto::{Jwk, PrivateKey};
use lunarlight_secret::Secret;
use serde_json::Value;

/// An `oct` JWK, a signing input and its HS256 signature: RFC 7515, A.1.
pub const RFC7515_A1: &str = include_str!("../../lunarlight-crypto/fixtures/rfc7515-a1.json");
/// A private RSA JWK, a signing input and its RS256 signature: RFC 7515, A.2.
pub const RFC7515_A2: &str = include_str!("../../lunarlight-crypto/fixtures/rfc7515-a2.json");
/// A private EC JWK on P-256 and an ES256 signature: RFC 7515, A.3.
pub const RFC7515_A3: &str = include_str!("../../lunarlight-crypto/fixtures/rfc7515-a3.json");
/// A private Ed25519 JWK and its signature: RFC 8037.
pub const RFC8037: &str = include_str!("../../lunarlight-crypto/fixtures/rfc8037-a.json");
/// The public key of RFC 7515 A.2 as a `SubjectPublicKeyInfo`.
pub const RSA_SPKI: &str = include_str!("../../lunarlight-crypto/fixtures/rfc7515-a2-spki.pem");
/// The public key of RFC 7515 A.3 as a `SubjectPublicKeyInfo`.
pub const EC_SPKI: &str = include_str!("../../lunarlight-crypto/fixtures/rfc7515-a3-spki.pem");
/// The public key of RFC 8037 as a `SubjectPublicKeyInfo`.
pub const ED_SPKI: &str = include_str!("../../lunarlight-crypto/fixtures/rfc8037-a-spki.pem");
/// RFC 8410's Ed25519 key as PKCS#8 version 1.
pub const RFC8410_PRIVATE: &str =
    include_str!("../../lunarlight-crypto/fixtures/rfc8410-private.b64");
/// The same key as version 2, with an attribute and its public key.
pub const RFC8410_PRIVATE_V2: &str =
    include_str!("../../lunarlight-crypto/fixtures/rfc8410-private-v2.b64");
/// RFC 8410's Ed25519 public key.
pub const RFC8410_PUBLIC: &str =
    include_str!("../../lunarlight-crypto/fixtures/rfc8410-public.pem");

/// One published signature: the key that made it, what it signed, and it.
pub struct Example {
    /// The key, as its JWK.
    pub key: Jwk,
    /// The JWS signing input.
    pub input: Vec<u8>,
    /// The signature.
    pub signature: Vec<u8>,
}

/// The example a fixture holds.
pub fn example(fixture: &str) -> Example {
    let json: Value = serde_json::from_str(fixture).unwrap();
    Example {
        key: Jwk::read(json["jwk"].to_string().as_bytes()).unwrap(),
        input: json["input"].as_str().unwrap().as_bytes().to_vec(),
        signature: base64url(json["signature"].as_str().unwrap()),
    }
}

/// The bytes of base64url.
pub fn base64url(text: &str) -> Vec<u8> {
    URL_SAFE_NO_PAD.decode(text).unwrap()
}

/// The private key a base64 PKCS#8 body holds, as the secret `name`.
pub fn private(name: &str, body: &str) -> PrivateKey {
    let joined: String = body.split_whitespace().collect();
    PrivateKey::from_pkcs8(Secret::named(name, STANDARD.decode(joined).unwrap())).unwrap()
}

/// What `future` answers, polled once: ring answers at once.
pub fn ready<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(answer) => answer,
        Poll::Pending => panic!("the future did not answer at once"),
    }
}
