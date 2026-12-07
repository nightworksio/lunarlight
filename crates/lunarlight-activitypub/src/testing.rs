//! What the tests of several modules need alike.

use lunarlight_crypto::Jwk;

/// The key a fixture of `lunarlight-crypto` holds under `jwk`: a key an
/// RFC publishes.
fn published(fixture: &str) -> Jwk {
    let json: serde_json::Value = serde_json::from_str(fixture).unwrap();
    Jwk::read(json["jwk"].to_string().as_bytes()).unwrap()
}

/// The RSA key pair of RFC 7515, A.2.
pub(crate) fn rsa() -> Jwk {
    published(include_str!(
        "../../lunarlight-crypto/fixtures/rfc7515-a2.json"
    ))
}

/// The Ed25519 key pair of RFC 8037.
pub(crate) fn ed25519() -> Jwk {
    published(include_str!(
        "../../lunarlight-crypto/fixtures/rfc8037-a.json"
    ))
}

/// The key pair on P-256 of RFC 7515, A.3.
pub(crate) fn ec() -> Jwk {
    published(include_str!(
        "../../lunarlight-crypto/fixtures/rfc7515-a3.json"
    ))
}

/// The PEM of `jwk`'s public key, as an actor publishes it.
pub(crate) fn pem(jwk: &Jwk) -> String {
    jwk.public().unwrap().to_pem()
}
