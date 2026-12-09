//! What the crate's tests share: keys printed in RFCs, the ports carried
//! out, and a token minted and read in one line.

use std::time::Duration;

use jiff::Timestamp;
use lunarlight_crypto::{Jwk, PrivateKey, PublicKey, SharedKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeClock, FakeRandom, answered};

use crate::{Claims, Error, Expect, Keys, Kind, Mint, Minted, Signing};

/// Every kind, in the order it is declared: the refusals of a presented
/// token first, in the order they are asked.
pub(crate) const KINDS: [Kind; 18] = [
    Kind::Malformed,
    Kind::UnknownVersion,
    Kind::UnknownKey,
    Kind::BadSignature,
    Kind::WrongPurpose,
    Kind::NotYetValid,
    Kind::Expired,
    Kind::AlreadyUsed,
    Kind::BadKeyId,
    Kind::WeakKey,
    Kind::WrongKey,
    Kind::BadPurpose,
    Kind::BadLasts,
    Kind::BadSubject,
    Kind::BadTime,
    Kind::BadHash,
    Kind::Crypto,
    Kind::Unrandom,
];

/// The second the tests mint at: 2027-01-15T08:00:00Z.
pub(crate) const NOW: i64 = 1_800_000_000;

/// The nonce the tests draw: the bytes 0 to 15.
pub(crate) const NONCE: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// The Ed25519 key of RFC 8037's appendix A.1, its private half.
const ED25519: &str = r#"{"kty":"OKP","crv":"Ed25519","d":"nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A","x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"}"#;

/// The P-256 key of RFC 7515's appendix A.3, its private half.
const P256: &str = r#"{"kty":"EC","crv":"P-256","x":"f83OJ3D2xF1Bg8vub9tLe1gHMzV76e8Tus9uPHvRVEU","y":"x_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0","d":"jpsQnnGQmL-YBIffH1136cLdT2MAmA8wt8Y2N9bRVsI"}"#;

/// A shared key of `bytes` bytes, each `byte`.
pub(crate) fn shared(byte: u8, bytes: usize) -> SharedKey {
    SharedKey::new(Secret::named("TOKEN_KEY", vec![byte; bytes])).unwrap()
}

/// The shared key the tests sign with.
pub(crate) fn key() -> SharedKey {
    shared(7, 32)
}

/// The key of `json`, a private JWK.
fn jwk(json: &str) -> Jwk {
    Jwk::read_secret(&Secret::new(json.to_owned())).unwrap()
}

/// RFC 8037's Ed25519 key, its private half.
pub(crate) fn ed25519_private() -> PrivateKey {
    jwk(ED25519).private().unwrap().clone()
}

/// RFC 8037's Ed25519 key, its public half.
pub(crate) fn ed25519_public() -> PublicKey {
    jwk(ED25519).public().unwrap().clone()
}

/// RFC 7515's P-256 key, its private half.
pub(crate) fn p256_private() -> PrivateKey {
    jwk(P256).private().unwrap().clone()
}

/// RFC 7515's P-256 key, its public half.
pub(crate) fn p256_public() -> PublicKey {
    jwk(P256).public().unwrap().clone()
}

/// The ports carried out for real.
pub(crate) fn crypto() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(1))
}

/// A clock at `second`.
pub(crate) fn clock(second: i64) -> FakeClock {
    FakeClock::at(Timestamp::from_second(second).unwrap())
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
