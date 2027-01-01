//! Layer 2, engines: an `OpenID` Connect ID token, or a bearer token of
//! RFC 7519, checked against the [`Rules`] a caller states: who may issue
//! it, who it is for, when it holds, and what its claims have to say.
//!
//! A sign-in with a provider, a CI run or a service presents one to say who
//! it is, and it proves that and nothing of the request it came with. Its
//! signature is checked before anything it says is believed, so a forged
//! token is never told apart from another by what it claims. The checks
//! are in [`Rules::check`], and [`Rules::screen`] holds a token to what
//! needs no key before keys are fetched for it.
//!
//! ```
//! use lunarlight_openid::Rules;
//! use lunarlight_secret::Secret;
//!
//! let rules = Rules::new("https://accounts.example", "my-client")
//!     .nonce(Secret::new("n-0S6_WzA2Mj".to_owned()))
//!     .claim("hd", "example.org");
//! # let _ = rules;
//! ```
//!
//! The issuer's keys are the caller's to fetch and keep. They change every
//! few weeks, so [`Refused::UnknownKey`] is the sign to fetch them again, and
//! not more than once in a while: anyone can name a key that does not exist.
//!
//! The keys are a [`JwkSet`] of `crypto`, which passes over a key it cannot
//! read, as RFC 7517 allows, so an issuer that publishes one of a new kind
//! still has its others found; a token that names such a key is refused as
//! [`Refused::UnusableKey`]. A token is read, its algorithm checked and its
//! key looked up by `crypto::jws`.
//!
//! A token is signed with RS256, RS384, RS512 or RSASSA-PSS, by an RSA key
//! whose modulus is from [`FEWEST_RSA_BITS`] to 8192 bits, counted without
//! leading zero bytes, and whose exponent is at most 2^33 - 1; with ES256 and
//! ES384, by a key of type `EC` on the curve `P-256` or `P-384`; or with
//! Ed25519, by a key of type `OKP` on the curve `Ed25519`: [`ALGORITHMS`].
//!
//! Every implementation refuses a key outside those bounds, as
//! [`Refused::UnusableKey`], and a key of another type than the algorithm the
//! token names, or one that says it is for another algorithm or use, as
//! [`Refused::UnfitKey`].
//!
//! A header that marks a member as critical is [`Refused::Critical`]: each
//! refusal of `crypto::jws` is one of its own here.
//!
//! A time a token says is a whole number of seconds from 1970, read by its
//! value, so `1.0` and `1e9` are times and `-1` is not: a token issued
//! before 1970 is one nobody issued. Each time that is not accepted is
//! [`Refused::OutsideTolerance`] with the [`Timing`] that says which.
//!
//! A signature is checked through the `Verifier` of `crypto` the caller
//! hands over, which takes RSA keys from [`FEWEST_RSA_BITS`] up, as
//! `RustCrypto::verifying().taking_rsa_from(FEWEST_RSA_BITS)` of
//! `lunarlight-crypto-rustcrypto` does. A verifier that takes fewer bits
//! takes no key here that would be refused, and one that takes more refuses
//! the keys between as [`Refused::UnusableKey`].
//!
//! A token's claims are read as one JSON document none of whose objects
//! names a key twice: of two members with one key, some readers keep the
//! first and others the last, so such a token is [`Refused::Malformed`].
//!
//! The token and its claims are credentials: [`IdToken`] shows neither, and
//! no refusal quotes a claim.
//!
//! A delivery that carries a token, such as a bot's activity, is
//! `lunarlight-webhook`'s, which checks it under these rules; a sign-in
//! with a provider is `lunarlight-signin`'s.
//!
//! With the `problem` feature, which is off by default, a [`Refused`]
//! explains itself as a `lunarlight_problem::Problem`.
//!
//! The answers are shared with any other implementation in
//! `vectors/openid/`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

use lunarlight_crypto::jws::{Compact, JwsError};
use lunarlight_crypto::{JwkSet, Verifier};
use serde_json::Value;

pub use refused::{Refused, Timing};
pub use rules::{ALGORITHMS, IdToken, LEEWAY, Rules, Screened};

// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod pattern;
#[cfg(feature = "problem")]
mod problem;
mod refused;
mod rules;
#[cfg(test)]
mod tables;
mod unique;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts a
/// refused token into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

/// The fewest bits of an RSA key a token is checked with: a modulus of 256
/// bytes without its leading zeros, which is what every implementation
/// measures.
pub const FEWEST_RSA_BITS: usize = 8 * 255 + 1;

/// The most bytes a token is read from: sixteen KiB, which no issuer's
/// token comes near.
pub const MOST_TOKEN_BYTES: usize = 16 * 1024;

/// What the id of a token starts with.
const ID: &str = "openid";
/// The most seconds a claim may say either way of 1970: 2^53 - 1, the most
/// that every language reads exactly.
const EXACT: u64 = (1 << 53) - 1;

/// The refusal of a token `crypto::jws` refused, its form named `what`:
/// each of its refusals is one of its own here. A refusal `crypto` adds
/// later is a token not in its form until it is named here.
fn refused(error: JwsError, what: &str) -> Refused {
    let malformed = || Refused::Malformed {
        what: what.to_owned(),
    };
    match error {
        JwsError::Algorithm => Refused::Algorithm,
        JwsError::Critical => Refused::Critical,
        JwsError::UnknownKey => Refused::UnknownKey,
        JwsError::UnfitKey => Refused::UnfitKey,
        JwsError::UnusableKey | JwsError::Chain(_) => Refused::UnusableKey,
        JwsError::WrongSignature => Refused::WrongSignature,
        // `JwsError::Malformed`, and any refusal `crypto` adds.
        _ => malformed(),
    }
}

/// Whether one of `keys` signed `token` under `algorithm`, as `verifier`
/// checks it: the key the token names, which fits the algorithm, and is one
/// worth checking with, an RSA key from [`FEWEST_RSA_BITS`] up, and from
/// `fewest` up where the caller asks for more.
///
/// Leading zero bytes add no bits, and the key is measured without them: a
/// short key padded with zeros is still short. A key below the floor every
/// implementation keeps cannot be used at all; one between it and the
/// caller's is a key the caller does not take for this, and is unfit.
/// Whether an Ed25519 key's bytes are a point worth checking with is the
/// signature check's to say, which refuses one that fits more than one
/// message. A signature that is no signature names the token's place,
/// `what`.
async fn signed(
    verifier: &impl Verifier,
    token: &Compact<'_>,
    keys: &JwkSet,
    (algorithm, fewest): (lunarlight_crypto::Algorithm, usize),
    what: &str,
) -> Result<(), Refused> {
    let key = token
        .key(keys, algorithm)
        .map_err(|error| refused(error, what))?;
    let public = key.public();
    if !public.is_some_and(|key| key.takes_from(FEWEST_RSA_BITS)) {
        return Err(Refused::UnusableKey);
    }
    if !public.is_some_and(|key| key.takes_from(fewest)) {
        return Err(Refused::UnfitKey);
    }
    token
        .verify(verifier, algorithm, key)
        .await
        .map_err(|error| refused(error, what))
}

/// The time `claim` says, as [`instant`] reads it: `missing` where it is
/// not there, and [`Timing::NotWhole`] where it is and is no time.
fn time(claim: Option<&Value>, missing: Timing) -> Result<i64, Timing> {
    instant(claim.ok_or(missing)?).ok_or(Timing::NotWhole)
}

/// The whole number of seconds from 1970 `value` says, as [`whole`] reads
/// it: none before 1970, which is no time a token is issued at.
fn instant(value: &Value) -> Option<i64> {
    whole(value).filter(|seconds| *seconds >= 0)
}

/// The whole number `value` is, judged by its value and not by how it is
/// written: `1.0` and `1e9` are whole, and `-0` is zero. Within [`EXACT`] a
/// number is read as the same one in every language.
fn whole(value: &Value) -> Option<i64> {
    value
        .as_f64()?
        // A whole number is written without a fraction, and those digits read
        // as an integer; a fraction does not, and neither does one past i64.
        .to_string()
        .parse::<i64>()
        .ok()
        .filter(|seconds| seconds.unsigned_abs() <= EXACT)
}
