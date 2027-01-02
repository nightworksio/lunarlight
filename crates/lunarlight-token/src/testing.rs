//! What the crate's tests share: keys printed in RFCs, the ports carried
//! out, and a token minted and read in one line.

use std::time::Duration;

use jiff::Timestamp;
use lunarlight_crypto::jws::{self, signing_input};
use lunarlight_crypto::{Algorithm, PrivateKey, PublicKey, SharedKey, SigningKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeRandom, StoppedClock, answered};

use crate::{Claims, Error, Expect, Keys, Kind, Mint, Minted, Signing};

/// Every kind, in the order it is declared: the refusals of a presented
/// token first, in the order they are asked.
pub(crate) const KINDS: [Kind; 28] = [
    Kind::Malformed,
    Kind::UnknownKey,
    Kind::WrongAlgorithm,
    Kind::BadSignature,
    Kind::WrongPurpose,
    Kind::WrongIssuer,
    Kind::WrongAudience,
    Kind::NotYetValid,
    Kind::Expired,
    Kind::AlreadyUsed,
    Kind::BadKeyId,
    Kind::WeakKey,
    Kind::WrongKey,
    Kind::BadPurpose,
    Kind::BadLasts,
    Kind::BadSubject,
    Kind::BadIssuer,
    Kind::BadAudience,
    Kind::BadTime,
    Kind::BadHash,
    Kind::BadDigits,
    Kind::BadCode,
    Kind::BadKept,
    Kind::BadSecret,
    Kind::BadStep,
    Kind::BadLabel,
    Kind::Crypto,
    Kind::Unrandom,
];

/// The second the tests mint at: 2027-01-15T08:00:00Z.
pub(crate) const NOW: i64 = 1_800_000_000;

/// The nonce the tests draw: the bytes 0 to 15.
pub(crate) const NONCE: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

// The keys are read from crypto's fixtures, which keep every published key
// a scanner of secrets would take for a leaked one: a private half as the
// base64 of its PKCS#8, and a public half as a PEM.

/// The Ed25519 key of RFC 8037's appendix A, its private half.
const ED25519: &str = include_str!("../../lunarlight-crypto/fixtures/rfc8037-a-pkcs8.b64");

/// The Ed25519 key of RFC 8037's appendix A, its public half.
const ED25519_PUBLIC: &str = include_str!("../../lunarlight-crypto/fixtures/rfc8037-a-spki.pem");

/// The P-256 key of RFC 7515's appendix A.3, its private half.
const P256: &str = include_str!("../../lunarlight-crypto/fixtures/rfc7515-a3-pkcs8.b64");

/// The P-256 key of RFC 7515's appendix A.3, its public half.
const P256_PUBLIC: &str = include_str!("../../lunarlight-crypto/fixtures/rfc7515-a3-spki.pem");

/// A shared key of `bytes` bytes, each `byte`.
pub(crate) fn shared(byte: u8, bytes: usize) -> SharedKey {
    SharedKey::new(Secret::named("TOKEN_KEY", vec![byte; bytes])).unwrap()
}

/// The shared key the tests sign with.
pub(crate) fn key() -> SharedKey {
    shared(7, 32)
}

/// The private key whose PKCS#8 is the base64 `body`, in the armour the
/// fixture leaves out.
fn private(body: &str) -> PrivateKey {
    let block = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        body.trim()
    );
    PrivateKey::from_pem(&Secret::new(block)).unwrap()
}

/// RFC 8037's Ed25519 key, its private half.
pub(crate) fn ed25519_private() -> PrivateKey {
    private(ED25519)
}

/// RFC 8037's Ed25519 key, its public half.
pub(crate) fn ed25519_public() -> PublicKey {
    PublicKey::from_pem(ED25519_PUBLIC).unwrap()
}

/// RFC 7515's P-256 key, its private half.
pub(crate) fn p256_private() -> PrivateKey {
    private(P256)
}

/// RFC 7515's P-256 key, its public half.
pub(crate) fn p256_public() -> PublicKey {
    PublicKey::from_pem(P256_PUBLIC).unwrap()
}

/// The ports carried out for real.
pub(crate) fn crypto() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(1))
}

/// A clock at `second`.
pub(crate) fn clock(second: i64) -> StoppedClock {
    StoppedClock::at(Timestamp::from_second(second).unwrap())
}

/// What `signing` mints for `mint` at [`NOW`], with [`NONCE`].
pub(crate) fn minted(signing: &Signing, mint: &Mint<'_>) -> Result<Minted, Error> {
    answered(signing.mint(&crypto(), &FakeRandom::of(NONCE), &clock(NOW), mint)).unwrap()
}

/// An invite for a day, signed under [`key`] as `k1`.
pub(crate) fn invite() -> String {
    let signing = Signing::hmac("k1", key()).unwrap();
    let minted = minted(&signing, &Mint::new("invite", Duration::from_hours(24))).unwrap();
    minted.token().expose().to_owned()
}

/// The header of an invite signed under [`key`], as it is written.
pub(crate) const HEADER: &str = r#"{"alg":"HS256","typ":"invite+jwt","kid":"k1"}"#;

/// The claims of [`invite`], as they are written.
pub(crate) const CLAIMS: &str =
    r#"{"exp":1800086400,"iat":1800000000,"jti":"AAECAwQFBgcICQoLDA0ODw"}"#;

/// The token of `header`, `claims` and `signature`, which is written
/// already. A test puts a token together so, as a scanner of secrets takes
/// one that is written whole for somebody's.
pub(crate) fn put(header: &str, claims: &str, signature: &str) -> String {
    let input = signing_input(header.as_bytes(), claims.as_bytes());
    format!("{input}.{signature}")
}

/// The token of `header` and `claims`, whatever they say, signed under
/// [`key`].
pub(crate) fn signed(header: &str, claims: &str) -> String {
    let (crypto, key) = (crypto(), key());
    let signing = SigningKey::Shared(&key);
    let made = jws::sign(
        &crypto,
        Algorithm::HmacSha256,
        signing,
        header.as_bytes(),
        claims.as_bytes(),
    );
    answered(made).unwrap().unwrap().expose().clone()
}

/// The keys the tests read with: [`key`] as `k1`, and RFC 8037's Ed25519
/// key as `e1`.
pub(crate) fn keys() -> Keys {
    Keys::new()
        .hmac("k1", key())
        .unwrap()
        .ed25519("e1", ed25519_public())
        .unwrap()
}

/// What `keys` reads of `token` at `second`, as `expect` says.
pub(crate) fn read_at(
    keys: &Keys,
    token: &str,
    second: i64,
    expect: &Expect<'_>,
) -> Result<Claims, Error> {
    answered(keys.read(&crypto(), &clock(second), token, expect)).unwrap()
}

/// The kind `keys` refuses `token` with at [`NOW`], as an invite.
pub(crate) fn refused(token: &str) -> &'static str {
    read_at(&keys(), token, NOW, &Expect::new("invite"))
        .unwrap_err()
        .kind()
}
