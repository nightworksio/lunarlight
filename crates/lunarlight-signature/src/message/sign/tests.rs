//! Signing and checking through the ports, with an HMAC port written here
//! over a library that is no part of the crate, held to RFC 9421's B.2.5.

use std::future::{Future, ready};

use hmac::{KeyInit as _, Mac as _};
use jiff::Timestamp;
use lunarlight_crypto::{PrivateKey, PublicKey, SharedKey};
use lunarlight_encoding::{decode_base64, encode_base64};
use lunarlight_http::Headers;
use lunarlight_secret::Secret;

use super::*;
use crate::message::{Component, Demands, MOST_FIELD_BYTES, Pick, Presented, Request};
use crate::testing::now;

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
            (Algorithm::HmacSha256, VerifyingKey::Shared(key)) => {
                Ok(mac(key, message) == signature)
            }
            _ => Err(CryptoError::Unsupported { algorithm }),
        })
    }
}

fn key() -> SharedKey {
    let bytes = decode_base64(
        "uzvJfB4u3N0Jy4T7NZ75MDVcr8zSTInedJtkgcu46YW4XByzNJjxBdtjUkdJPBtbmHhIDi6pcl8jsasjlTMtDQ==",
    )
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
        (
            "Signature",
            "sig-b25=:pxcQw6G3AjtMBQjwo8XzkZf/bws5LelbaMk5rGIGtE8=:",
        ),
    ])
}

fn request(headers: &Headers) -> Message<'_> {
    Message::Request(Request {
        method: "POST",
        target: "https://example.com/foo?param=Value&Pet=dog",
        headers,
    })
}

/// The signature as it meets demands of nothing but its components, when
/// the RFC made it.
fn met(presented: &Presented) -> Met<'_> {
    let demands = Demands {
        created: false,
        ..Demands::new(&[])
    };
    presented
        .meets(&demands, Timestamp::from_second(1_618_884_473).unwrap())
        .unwrap()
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
        encode_base64(&signature),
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
    let presented = Presented::find(&headers, Pick::Label("sig-b25"), MOST_FIELD_BYTES).unwrap();
    assert_eq!(
        now(met(&presented).verify(
            &Hmac,
            Algorithm::HmacSha256,
            VerifyingKey::Shared(&key),
            &request(&empty),
        )),
        missing.map(|_: Vec<u8>| ())
    );
}

#[test]
fn the_rfc_s_signature_holds_and_a_changed_message_s_does_not() {
    let headers = headers();
    let key = key();
    let presented = Presented::find(&headers, Pick::Label("sig-b25"), MOST_FIELD_BYTES).unwrap();
    let met = met(&presented);
    let verify = |message: &Message<'_>, algorithm| {
        now(met.verify(&Hmac, algorithm, VerifyingKey::Shared(&key), message))
    };
    assert_eq!(verify(&request(&headers), Algorithm::HmacSha256), Ok(()));
    let mut changed = headers.clone();
    changed.add("Content-Type", "text/plain".into());
    assert_eq!(
        verify(&request(&changed), Algorithm::HmacSha256),
        Err(SignatureError::Forged)
    );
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
    let presented = Presented::find(&headers, Pick::Label("sig"), MOST_FIELD_BYTES).unwrap();
    let key = key();
    assert_eq!(
        now(met(&presented).verify(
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
fn every_signature_error_has_a_kind_a_sentence_and_its_cause() {
    use std::error::Error as _;
    let base = SignatureError::from(BaseError::Target);
    let algorithm = SignatureError::Algorithm {
        used: Algorithm::Ed25519,
    };
    let crypto = SignatureError::from(CryptoError::Refused { name: None });
    let forged = SignatureError::Forged;
    assert_eq!(
        [base.kind(), algorithm.kind(), crypto.kind(), forged.kind()],
        ["target", "algorithm", "crypto", "forged"]
    );
    assert_eq!(
        forged.to_string(),
        "the signature is not the key's signature of the message"
    );
    assert!(forged.source().is_none());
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

#[test]
fn a_signature_that_meets_its_demands_is_verified_after_the_message_is_gone() {
    let key = key();
    let owned = {
        let headers = headers();
        let presented =
            Presented::find(&headers, Pick::Label("sig-b25"), MOST_FIELD_BYTES).unwrap();
        let met = met(&presented);
        assert_eq!(met.presented(), &presented);
        met.into_owned()
    };
    assert_eq!(owned.presented().label(), "sig-b25");
    let headers = headers();
    assert_eq!(
        now(owned.verify(
            &Hmac,
            Algorithm::HmacSha256,
            VerifyingKey::Shared(&key),
            &request(&headers),
        )),
        Ok(())
    );
}
