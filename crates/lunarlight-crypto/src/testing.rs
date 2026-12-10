//! The published keys the tests read, and the helpers that read them.

use std::future::{Future, Ready, ready as now};
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use lunarlight_secret::Secret;
use serde_json::Value;

use crate::{Algorithm, CryptoError, PrivateKey, PublicKey, Signer, SigningKey};

/// An `oct` JWK, a signing input and its HS256 signature: RFC 7515, A.1.
pub const RFC7515_A1: &str = include_str!("../fixtures/rfc7515-a1.json");
/// A private RSA JWK, a signing input and its RS256 signature: RFC 7515,
/// A.2.
pub const RFC7515_A2: &str = include_str!("../fixtures/rfc7515-a2.json");
/// A private EC JWK on P-256 and an ES256 signature: RFC 7515, A.3.
pub const RFC7515_A3: &str = include_str!("../fixtures/rfc7515-a3.json");
/// A private Ed25519 JWK, its thumbprint and a signature: RFC 8037.
pub const RFC8037: &str = include_str!("../fixtures/rfc8037-a.json");
/// A set of a public EC key and a public RSA key: RFC 7517, A.1.
pub const RFC7517_A1: &str = include_str!("../fixtures/rfc7517-a1.json");
/// The same set with private members: RFC 7517, A.2.
pub const RFC7517_A2: &str = include_str!("../fixtures/rfc7517-a2.json");
/// A set of two `oct` keys: RFC 7517, A.3.
pub const RFC7517_A3: &str = include_str!("../fixtures/rfc7517-a3.json");

/// The RSA key of RFC 7515 A.2 as PKCS#8, as OpenSSL writes it.
pub const RSA_PKCS8: &str = include_str!("../fixtures/rfc7515-a2-pkcs8.b64");
/// The same key as PKCS#1.
pub const RSA_PKCS1: &str = include_str!("../fixtures/rfc7515-a2-pkcs1.b64");
/// Its public key as a `SubjectPublicKeyInfo` in PEM.
pub const RSA_SPKI: &str = include_str!("../fixtures/rfc7515-a2-spki.pem");
/// Its public key as PKCS#1 in PEM.
pub const RSA_PKCS1_PUBLIC: &str = include_str!("../fixtures/rfc7515-a2-pkcs1-public.pem");
/// The EC key of RFC 7515 A.3 as PKCS#8, as OpenSSL writes it.
pub const EC_PKCS8: &str = include_str!("../fixtures/rfc7515-a3-pkcs8.b64");
/// The same key as RFC 5915's `ECPrivateKey`, its curve named.
pub const EC_SEC1: &str = include_str!("../fixtures/rfc7515-a3-sec1.b64");
/// Its public key as a `SubjectPublicKeyInfo` in PEM.
pub const EC_SPKI: &str = include_str!("../fixtures/rfc7515-a3-spki.pem");
/// The Ed25519 key of RFC 8037 as PKCS#8, as OpenSSL writes it.
pub const ED_PKCS8: &str = include_str!("../fixtures/rfc8037-a-pkcs8.b64");
/// Its public key as a `SubjectPublicKeyInfo` in PEM, computed by OpenSSL.
pub const ED_SPKI: &str = include_str!("../fixtures/rfc8037-a-spki.pem");
/// RFC 8410's Ed25519 key as PKCS#8 version 1.
pub const RFC8410_PRIVATE: &str = include_str!("../fixtures/rfc8410-private.b64");
/// The same key as version 2, with an attribute and its public key.
pub const RFC8410_PRIVATE_V2: &str = include_str!("../fixtures/rfc8410-private-v2.b64");
/// An ML-DSA public key of each parameter set, as OpenSSL writes its
/// `SubjectPublicKeyInfo`.
pub const ML_DSA_SPKI: [&str; 3] = [
    include_str!("../fixtures/ml-dsa-44-spki.pem"),
    include_str!("../fixtures/ml-dsa-65-spki.pem"),
    include_str!("../fixtures/ml-dsa-87-spki.pem"),
];
/// RFC 8410's Ed25519 public key.
pub const RFC8410_PUBLIC: &str = include_str!("../fixtures/rfc8410-public.pem");

/// The JSON of a fixture.
pub fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// The text of the member `name` of a fixture.
pub fn member(text: &str, name: &str) -> String {
    json(text)[name].as_str().unwrap().to_owned()
}

/// The JWK of a fixture, as its text.
pub fn jwk(text: &str) -> String {
    json(text)["jwk"].to_string()
}

/// The bytes of base64 written across lines.
pub fn base64(body: &str) -> Vec<u8> {
    let joined: String = body.split_whitespace().collect();
    STANDARD.decode(joined).unwrap()
}

/// The bytes of base64url.
pub fn base64url(text: &str) -> Vec<u8> {
    URL_SAFE_NO_PAD.decode(text).unwrap()
}

/// The base64 `body` armoured as a PEM block labelled `label`.
pub fn armoured(label: &str, body: &str) -> String {
    format!(
        "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
        body.trim()
    )
}

/// The base64 `body` armoured as a PEM block labelled `label`, held as the
/// secret `name`.
pub fn armoured_secret(name: &str, label: &str, body: &str) -> Secret<String> {
    Secret::named(name, armoured(label, body))
}

/// The DER of the one PEM block `text`.
pub fn der_of(text: &str) -> Vec<u8> {
    base64(
        &text
            .lines()
            .filter(|line| !line.starts_with("-----"))
            .collect::<String>(),
    )
}

/// What `future` answers, polled once: every future here answers at once.
pub fn ready<F: Future>(future: F) -> F::Output {
    let mut answer = None;
    let _: Poll<()> = pin!(future)
        .poll(&mut Context::from_waker(Waker::noop()))
        .map(|ready| answer = Some(ready));
    answer.expect("the future did not answer at once")
}

/// A port's refusal of the key named `name`, answered at once.
pub fn refusal<T>(name: Option<&str>) -> Ready<Result<T, CryptoError>> {
    now(Err(CryptoError::Refused {
        name: name.map(str::to_owned),
    }))
}

/// A signer that signs every message as `signed:` and the message, so a
/// test reads what was signed out of the signature. It knows no key's
/// public half.
pub struct Constant;

impl Signer for Constant {
    fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        now(key
            .fitting(algorithm)
            .map(|_| [b"signed:".as_slice(), message].concat()))
    }

    fn public(
        &self,
        key: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        refusal(key.name())
    }
}

/// A signer that refuses every key, as one does whose halves differ.
pub struct Refusing;

impl Signer for Refusing {
    fn sign(
        &self,
        _: Algorithm,
        key: SigningKey<'_>,
        _: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        refusal(key.name())
    }

    fn public(
        &self,
        key: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        refusal(key.name())
    }
}
