use std::future::ready;
use std::sync::atomic::{AtomicUsize, Ordering};

use jiff::Timestamp;
use lunarlight_crypto::CryptoError;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_encoding::{encode_base64url, encode_hex};
use lunarlight_secret::Secret;
use lunarlight_testkit::{StoppedClock, answered};
use serde_json::json;

use super::*;
use crate::scheme::Encoding;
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

fn at() -> StoppedClock {
    StoppedClock::at(Timestamp::from_second(1_800_000_000).unwrap())
}

fn refused(scheme: &Scheme<'_>, headers: &[(&str, &str)], keys: &Keys) -> Option<Refused> {
    let headers = Headers::received(headers.iter().copied());
    answered(verify(&Refusing, scheme, &headers, b"{}", keys, &at()))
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
    let part = |value: serde_json::Value| encode_base64url(value.to_string().as_bytes());
    let token = format!(
        "{}.{}.{}",
        part(json!({ "alg": "RS256", "kid": "one" })),
        part(json!({})),
        encode_base64url(&[1; 256])
    );
    let modulus = encode_base64url(&[0xC5; 256]);
    let jwks = json!({ "keys": [{ "kty": "RSA", "kid": "one", "n": modulus, "e": "AQAB" }] });
    let keys = lunarlight_crypto::JwkSet::read(jwks.to_string().as_bytes()).unwrap();
    let headers = Headers::received([("authorization", format!("Bearer {token}"))]);
    let expected = openid::Expected::google("https://hooks.example", "push@example.com");
    let clock = Counting::default();
    let verified = openid::verify(&Refusing, &headers, &keys, &expected, &clock);
    assert_eq!(
        answered(verified).unwrap().err(),
        Some(Refused::UnusableKey)
    );
    // The time is read once the signature holds, and it did not.
    assert_eq!(clock.0.load(Ordering::Relaxed), 0);
}

/// A clock that counts how often it is read.
#[derive(Default)]
struct Counting(AtomicUsize);

impl Clock for Counting {
    fn now(&self) -> Timestamp {
        self.0.fetch_add(1, Ordering::Relaxed);
        Timestamp::from_second(1_800_000_000).unwrap()
    }
}

#[test]
fn the_clock_is_read_once_a_signature_holds_and_only_for_a_signed_time() {
    let secret = "an invented signing secret";
    let keys = Keys::from(Secret::new(secret));
    let hmac = |content: &[u8]| {
        let mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
        encode_hex(&mac.chain_update(content).finalize().into_bytes())
    };
    let read = |scheme: &Scheme<'_>, value: &str| {
        let clock = Counting::default();
        let headers = Headers::received([("x-signature", value)]);
        let verifier = RustCrypto::verifying();
        let answer = answered(verify(&verifier, scheme, &headers, b"{}", &keys, &clock)).unwrap();
        (answer.is_ok(), clock.0.load(Ordering::Relaxed))
    };
    let stamped = Scheme::stamped("x-signature");
    let signed = format!("t=1800000000,v1={}", hmac(b"1800000000.{}"));
    assert_eq!(read(&stamped, &signed), (true, 1));
    let forged = format!("t=1800000000,v1={}", "00".repeat(32));
    assert_eq!(read(&stamped, &forged), (false, 0));
    let body = Scheme::body("x-signature", "", Hash::Sha256, Encoding::Hex);
    assert_eq!(read(&body, &hmac(b"{}")), (true, 0));
}

#[test]
fn a_delivery_names_the_scheme_it_was_checked_under() {
    let keys = Keys::from(Secret::new("hs-token"));
    let checked = |scheme: &Scheme<'_>, headers: &[(&str, &str)]| {
        let headers = Headers::received(headers.iter().copied());
        let verifier = RustCrypto::verifying();
        answered(verify(&verifier, scheme, &headers, b"{}", &keys, &at()))
            .unwrap()
            .unwrap()
    };
    // Two credentials that sign nothing name no id, and their schemes tell
    // them apart.
    let matrix = checked(
        &vendors::MATRIX_APPSERVICE,
        &[("authorization", "Bearer hs-token")],
    );
    let gitlab = checked(&vendors::GITLAB_TOKEN, &[("x-gitlab-token", "hs-token")]);
    assert_eq!((matrix.proof(), matrix.id()), (ProofKind::Presented, None));
    assert_eq!((gitlab.proof(), gitlab.id()), (ProofKind::Presented, None));
    assert_eq!(matrix.scheme(), "matrix_appservice");
    assert_eq!(gitlab.scheme(), "gitlab_token");
    assert_ne!(matrix, gitlab);
}

#[test]
fn a_delivery_names_the_body_it_was_checked_with_and_the_key_that_held() {
    let keys: Keys = [
        Key::new(Secret::new("another app's token")).with_id("app-a"),
        Key::new(Secret::new("hs-token")).with_id("app-b"),
    ]
    .into_iter()
    .collect();
    let headers = Headers::received([("authorization", "Bearer hs-token")]);
    let verifier = RustCrypto::verifying();
    let checked = |keys: &Keys| {
        let scheme = &vendors::MATRIX_APPSERVICE;
        answered(verify(&verifier, scheme, &headers, b"{}", keys, &at()))
            .unwrap()
            .unwrap()
    };
    let verified = checked(&keys);
    assert_eq!(verified.key(), Some("app-b"));
    // The SHA-256 of `{}`.
    let digest = "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a";
    assert_eq!(verified.digest(), Some(digest));
    assert!(verified.vouches_for(b"{}"));
    for other in [&b"{} "[..], b"", b"{\"a\":1}"] {
        assert!(!verified.vouches_for(other), "{other:?}");
    }
    // A key the caller gave no id names none.
    let unnamed = checked(&Keys::from(Secret::new("hs-token")));
    assert_eq!(unnamed.key(), None);
    assert_eq!(unnamed.digest(), Some(digest));
}
