//! The published keys and signatures the tests are held to, read from
//! `lunarlight-crypto`'s fixtures, and the helpers that read them.

use base64::Engine as _;
#[cfg(all(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
use base64::engine::general_purpose::STANDARD;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lunarlight_crypto::Jwk;
use lunarlight_testkit::FakeRandom;
use serde_json::Value;

use crate::RustCrypto;

/// An `oct` JWK, a signing input and its HS256 signature: RFC 7515, A.1.
pub const RFC7515_A1: &str = include_str!("../../lunarlight-crypto/fixtures/rfc7515-a1.json");
/// A private RSA JWK, a signing input and its RS256 signature: RFC 7515, A.2.
#[cfg(feature = "rsa")]
pub const RFC7515_A2: &str = include_str!("../../lunarlight-crypto/fixtures/rfc7515-a2.json");
/// A private EC JWK on P-256 and an ES256 signature: RFC 7515, A.3.
#[cfg(all(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
pub const RFC7515_A3: &str = include_str!("../../lunarlight-crypto/fixtures/rfc7515-a3.json");
/// A private Ed25519 JWK and its signature: RFC 8037.
#[cfg(all(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
pub const RFC8037: &str = include_str!("../../lunarlight-crypto/fixtures/rfc8037-a.json");
/// The public key of RFC 7515 A.2 as a `SubjectPublicKeyInfo`.
#[cfg(all(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
pub const RSA_SPKI: &str = include_str!("../../lunarlight-crypto/fixtures/rfc7515-a2-spki.pem");
/// The public key of RFC 7515 A.3 as a `SubjectPublicKeyInfo`.
#[cfg(all(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
pub const EC_SPKI: &str = include_str!("../../lunarlight-crypto/fixtures/rfc7515-a3-spki.pem");
/// The key of RFC 7515 A.3 as RFC 5915's `ECPrivateKey`, its curve named.
#[cfg(all(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
pub const EC_SEC1: &str = include_str!("../../lunarlight-crypto/fixtures/rfc7515-a3-sec1.b64");
/// The public key of RFC 8037 as a `SubjectPublicKeyInfo`.
#[cfg(all(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
pub const ED_SPKI: &str = include_str!("../../lunarlight-crypto/fixtures/rfc8037-a-spki.pem");
/// RFC 8410's Ed25519 key as PKCS#8 version 1.
#[cfg(all(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
pub const RFC8410_PRIVATE: &str =
    include_str!("../../lunarlight-crypto/fixtures/rfc8410-private.b64");
/// The same key as version 2, with an attribute and its public key.
#[cfg(all(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
pub const RFC8410_PRIVATE_V2: &str =
    include_str!("../../lunarlight-crypto/fixtures/rfc8410-private-v2.b64");
/// RFC 8410's Ed25519 public key.
#[cfg(all(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
pub const RFC8410_PUBLIC: &str =
    include_str!("../../lunarlight-crypto/fixtures/rfc8410-public.pem");

/// An implementation whose random bytes are the same in every run.
pub fn pure() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(7))
}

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

/// The key pair RFC 6979 signs its examples with on P-256 (appendix A.2.5)
/// or, where `wide`, on P-384 (appendix A.2.6), as a private JWK.
#[cfg(feature = "ecdsa")]
pub fn rfc6979(wide: bool) -> Jwk {
    let (curve, private, x, y) = if wide {
        (
            "P-384",
            "6b9d3dad2e1b8c1c05b19875b6659f4de23c3b667bf297ba9aa47740787137d8\
             96d5724e4c70a825f872c9ea60d2edf5",
            "ec3a4e415b4e19a4568618029f427fa5da9a8bc4ae92e02e06aae5286b300c64\
             def8f0ea9055866064a254515480bc13",
            "8015d9b72d7d57244ea8ef9ac0c621896708a59367f9dfb9f54ca84b3f1c9db1\
             288b231c3ae0d4fe7344fd2533264720",
        )
    } else {
        (
            "P-256",
            "c9afa9d845ba75166b5c215767b1d6934e50c3db36e89b127b8a622b120f6721",
            "60fed4ba255a9d31c961eb74c6356d68c049b8923b61fa6ce669622e60f29fb6",
            "7903fe1008b8bc99a41ae9e95628bc64f2f1b20c2d7e9f5177a3c294d4462299",
        )
    };
    let member = |hex: &str| URL_SAFE_NO_PAD.encode(unhex(hex));
    let jwk = serde_json::json!({
        "kty": "EC", "crv": curve, "d": member(private), "x": member(x), "y": member(y),
    });
    Jwk::read_secret(&lunarlight_secret::Secret::named(
        "RFC6979",
        jwk.to_string(),
    ))
    .unwrap()
}

/// The bytes of base64url.
pub fn base64url(text: &str) -> Vec<u8> {
    URL_SAFE_NO_PAD.decode(text).unwrap()
}

/// The bytes of base64 written across lines.
#[cfg(all(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
pub fn base64(body: &str) -> Vec<u8> {
    let joined: String = body.split_whitespace().collect();
    STANDARD.decode(joined).unwrap()
}

/// The private key a base64 PKCS#8 body holds, as the secret `name`.
#[cfg(all(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
pub fn private(name: &str, body: &str) -> lunarlight_crypto::PrivateKey {
    lunarlight_crypto::PrivateKey::from_pkcs8(lunarlight_secret::Secret::named(name, base64(body)))
        .unwrap()
}

/// The bytes of hexadecimal, written across lines.
#[cfg(any(
    feature = "ecdsa",
    feature = "ed25519",
    feature = "ml-dsa",
    feature = "seal",
    feature = "sealed-box"
))]
pub fn unhex(text: &str) -> Vec<u8> {
    let digits: Vec<u8> = text.bytes().filter(u8::is_ascii_hexdigit).collect();
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

/// `bytes` in hexadecimal.
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, byte| {
        write!(out, "{byte:02x}").unwrap();
        out
    })
}
