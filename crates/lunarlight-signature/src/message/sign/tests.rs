//! Signing and checking through the ports, with an HMAC port written here
//! over a library that is no part of the crate, held to RFC 9421's B.2.5.

use std::future::{Future, ready};
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{KeyInit as _, Mac as _};
use jiff::Timestamp;
use lunarlight_crypto::{PrivateKey, PublicKey, SharedKey};
use lunarlight_http::Headers;
use lunarlight_secret::Secret;

use super::*;
use crate::message::{Component, FIELD_MOST, Pick, Request};

/// An implementation that makes and checks HMAC-SHA256 alone.
struct Hmac;

fn mac(key: &SharedKey, message: &[u8]) -> Vec<u8> {
    let mut mac = hmac::Hmac::<sha2::Sha256>::new_from_slice(key.secret().expose()).unwrap();
    mac.update(message);
    mac.finalize().into_bytes().to_vec()
}

impl Signer for Hmac {
    fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(match (algorithm, key) {
            (Algorithm::HmacSha256, SigningKey::Shared(key)) => Ok(mac(key, message)),
            _ => Err(CryptoError::Unsupported { algorithm }),
        })
    }

    fn public(
        &self,
        _key: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        ready(Err(CryptoError::Refused { name: None }))
    }
}

impl Verifier for Hmac {
    fn verify(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        ready(match (algorithm, key) {
            (Algorithm::HmacSha256, VerifyingKey::Shared(key)) => Ok(mac(key, message) == signature),
            _ => Err(CryptoError::Unsupported { algorithm }),
        })
    }
}

/// What `future` answers, polled once: every future here answers at once.
fn now<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(answer) => answer,
        Poll::Pending => panic!("the future did not answer at once"),
    }
}

fn key() -> SharedKey {
    let bytes = STANDARD
        .decode("uzvJfB4u3N0Jy4T7NZ75MDVcr8zSTInedJtkgcu46YW4XByzNJjxBdtjUkdJPBtbmHhIDi6pcl8jsasjlTMtDQ==")
        .unwrap();
    SharedKey::new(Secret::named("test-shared-secret", bytes)).unwrap()
}

fn headers() -> Headers {
    Headers::received([
        ("Host", "example.com"),
        ("Date", "Tue, 20 Apr 2021 02:07:55 GMT"),
        ("Content-Type", "application/json"),
        (
            "Signature-Input",
            r#"sig-b25=("date" "@authority" "content-type");created=1618884473;keyid="test-shared-secret""#,
        ),
        ("Signature", "sig-b25=:pxcQw6G3AjtMBQjwo8XzkZf/bws5LelbaMk5rGIGtE8=:"),
    ])
}

fn request(headers: &Headers) -> Message<'_> {
    Message::Request(Request {
        method: "POST",
        target: "https://example.com/foo?param=Value&Pet=dog",
        headers,
    })
}

fn input() -> Input {
    Input::new([
        Component::field("date"),
        Component::Authority,
        Component::field("content-type"),
    ])
    .with_created(Timestamp::from_second(1_618_884_473).unwrap())
    .with_keyid("test-shared-secret")
}

#[test]
fn the_port_signs_the_rfc_s_base_as_the_rfc_does() {
    let headers = headers();
    let key = key();
    let signature = now(input().sign(
        &Hmac,
        Algorithm::HmacSha256,
        SigningKey::Shared(&key),
        &request(&headers),
    ))
    .unwrap();
    assert_eq!(
        STANDARD.encode(signature),
        "pxcQw6G3AjtMBQjwo8XzkZf/bws5LelbaMk5rGIGtE8="
    );
}

#[test]
fn an_alg_that_names_the_algorithm_is_signed_and_another_is_refused() {
    let headers = headers();
    let key = key();
    let sign = |input: Input, algorithm| {
        now(input.sign(
            &Hmac,
            algorithm,
            SigningKey::Shared(&key),
            &request(&headers),
        ))
    };
    assert!(sign(input().with_alg("hmac-sha256"), Algorithm::HmacSha256).is_ok());
    assert_eq!(
        sign(input().with_alg("ed25519"), Algorithm::HmacSha256),
        Err(SignatureError::Algorithm {
            used: Algorithm::HmacSha256
        })
    );
    // HMAC over SHA-512 has no name in RFC 9421's registry, so no `alg`
    // can name it.
    assert_eq!(
        sign(input().with_alg("hmac-sha256"), Algorithm::HmacSha512),
        Err(SignatureError::Algorithm {
            used: Algorithm::HmacSha512
        })
    );
    assert_eq!(
        sign(input(), Algorithm::HmacSha512),
        Err(SignatureError::Crypto(CryptoError::Unsupported {
            algorithm: Algorithm::HmacSha512
        }))
    );
}

#[test]
fn a_message_without_a_base_is_neither_signed_nor_checked() {
    let empty = Headers::received([("Host", "example.com")]);
    let key = key();
    let missing = Err(SignatureError::Base(BaseError::Missing {
        component: "date".to_owned(),
    }));
    assert_eq!(
        now(input().sign(
            &Hmac,
            Algorithm::HmacSha256,
            SigningKey::Shared(&key),
            &request(&empty),
        )),
        missing
    );
    let headers = headers();
    let presented = Presented::find(&headers, Pick::Label("sig-b25"), FIELD_MOST).unwrap();
    assert_eq!(
        now(presented.verify(
            &Hmac,
            Algorithm::HmacSha256,
            VerifyingKey::Shared(&key),
            &request(&empty),
        )),
        missing.map(|_: Vec<u8>| false)
    );
}

#[test]
fn the_rfc_s_signature_holds_and_a_changed_message_s_does_not() {
    let headers = headers();
    let key = key();
    let presented = Presented::find(&headers, Pick::Label("sig-b25"), FIELD_MOST).unwrap();
    let verify = |message: &Message<'_>, algorithm| {
        now(presented.verify(&Hmac, algorithm, VerifyingKey::Shared(&key), message))
    };
    assert_eq!(verify(&request(&headers), Algorithm::HmacSha256), Ok(true));
    let mut changed = headers.clone();
    changed.add("Content-Type", "text/plain".into());
    assert_eq!(verify(&request(&changed), Algorithm::HmacSha256), Ok(false));
    assert_eq!(
        verify(&request(&headers), Algorithm::HmacSha512),
        Err(SignatureError::Crypto(CryptoError::Unsupported {
            algorithm: Algorithm::HmacSha512
        }))
    );
}

#[test]
fn a_presented_alg_that_names_another_algorithm_is_refused_before_checking() {
    let mut headers = Headers::received([
        ("Host", "example.com"),
        ("Signature-Input", r#"sig=("@authority");alg="ed25519""#),
    ]);
    headers.add("Signature", "sig=:AAAA:".into());
    let presented = Presented::find(&headers, Pick::Label("sig"), FIELD_MOST).unwrap();
    let key = key();
    assert_eq!(
        now(presented.verify(
            &Hmac,
            Algorithm::HmacSha256,
            VerifyingKey::Shared(&key),
            &request(&headers),
        )),
        Err(SignatureError::Algorithm {
            used: Algorithm::HmacSha256
        })
    );
}

#[test]
fn every_signature_error_has_a_name_a_sentence_and_its_cause() {
    use std::error::Error as _;
    let base = SignatureError::from(BaseError::Target);
    let algorithm = SignatureError::Algorithm {
        used: Algorithm::Ed25519,
    };
    let crypto = SignatureError::from(CryptoError::Refused { name: None });
    assert_eq!(
        [base.name(), algorithm.name(), crypto.name()],
        ["target", "algorithm", "crypto"]
    );
    assert_eq!(base.to_string(), BaseError::Target.to_string());
    assert_eq!(
        algorithm.to_string(),
        "the signature's alg parameter does not name EdDSA, the algorithm its key is used with"
    );
    assert_eq!(
        crypto.to_string(),
        CryptoError::Refused { name: None }.to_string()
    );
    assert!(base.source().is_some());
    assert!(algorithm.source().is_none());
    assert!(crypto.source().is_some());
}
