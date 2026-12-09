use std::future::ready;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lunarlight_crypto::CryptoError;
use lunarlight_secret::Secret;
use lunarlight_testkit::answered;
use serde_json::json;

use super::*;
use crate::{openid, vendors};

/// A verifier that refuses every key, as one does that does not check the
/// algorithm at all, or takes no key of the size it is handed.
struct Refusing;

impl Verifier for Refusing {
    fn verify(
        &self,
        algorithm: lunarlight_crypto::Algorithm,
        _key: VerifyingKey<'_>,
        _message: &[u8],
        _signature: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        ready(Err(CryptoError::Unsupported { algorithm }))
    }
}

fn at() -> Timestamp {
    Timestamp::from_second(1_800_000_000).unwrap()
}

fn refused(scheme: &Scheme<'_>, headers: &[(&str, &str)], keys: &Keys) -> Option<Refused> {
    let headers = Headers::received(headers.iter().copied());
    answered(verify(&Refusing, scheme, &headers, b"{}", keys, at()))
        .unwrap()
        .err()
}

#[test]
fn a_key_the_verifier_refuses_cannot_be_used() {
    let keys = Keys::from(Secret::new("an invented signing secret"));
    let signature = format!("sha256={}", "00".repeat(32));
    let hmac = refused(
        &vendors::GITHUB,
        &[("x-hub-signature-256", &signature)],
        &keys,
    );
    assert_eq!(hmac, Some(Refused::UnusableKey));
    // The public key of RFC 8032's first example.
    let public = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";
    let keys = Keys::from(Secret::new(public));
    let headers = [
        ("x-signature-ed25519", &*"00".repeat(64)),
        ("x-signature-timestamp", "1800000000"),
    ];
    let ed25519 = refused(&vendors::DISCORD, &headers, &keys);
    assert_eq!(ed25519, Some(Refused::UnusableKey));
}

#[test]
fn a_key_that_is_no_ed25519_key_signed_nothing_and_the_verifier_is_not_asked() {
    let keys = Keys::from(Secret::new("d75a98"));
    let headers = [
        ("x-signature-ed25519", &*"00".repeat(64)),
        ("x-signature-timestamp", "1800000000"),
    ];
    assert_eq!(
        refused(&vendors::DISCORD, &headers, &keys),
        Some(Refused::WrongSignature)
    );
}

#[test]
fn a_token_whose_key_the_verifier_refuses_cannot_be_used() {
    let part = |value: serde_json::Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let token = format!(
        "{}.{}.{}",
        part(json!({ "alg": "RS256", "kid": "one" })),
        part(json!({})),
        URL_SAFE_NO_PAD.encode([1; 256])
    );
    let modulus = URL_SAFE_NO_PAD.encode([0xC5; 256]);
    let jwks = json!({ "keys": [{ "kty": "RSA", "kid": "one", "n": modulus, "e": "AQAB" }] });
    let keys = lunarlight_crypto::JwkSet::read(jwks.to_string().as_bytes()).unwrap();
    let headers = Headers::received([("authorization", format!("Bearer {token}"))]);
    let expected = openid::Expected::google("https://hooks.example", "push@example.com");
    let verified = openid::verify(&Refusing, &headers, &keys, &expected, at());
    assert_eq!(
        answered(verified).unwrap().err(),
        Some(Refused::UnusableKey)
    );
}
