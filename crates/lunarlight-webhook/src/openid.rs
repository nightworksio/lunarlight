//! Deliveries that carry a signed token instead of a signature: Google
//! Pub/Sub push with [`verify`], and any `OpenID` Connect ID token, held to
//! the [`Rules`] a caller states, with [`Rules::check`].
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
//! A key is RSA, for RS256. Its modulus is from [`FEWEST_RSA_BITS`] to 8192
//! bits, counted without leading zero bytes, and its exponent at most
//! 2^33 - 1. An ID token may also be signed with Ed25519, by a key of type
//! `OKP` on the curve `Ed25519`. Every implementation refuses a key outside
//! those bounds, as [`Refused::UnusableKey`], and a key of another type than
//! the algorithm the token names, or one that says it is for another
//! algorithm or use, as [`Refused::Algorithm`].
//!
//! A signature is checked through the `Verifier` of `crypto` the caller
//! hands over, which takes RSA keys from [`FEWEST_RSA_BITS`] up, as
//! `RustCrypto::verifying().taking_rsa_from(FEWEST_RSA_BITS)` of
//! `lunarlight-crypto-rustcrypto` does. A verifier that takes fewer bits
//! takes no key here that would be refused, and one that takes more refuses
//! the keys between as [`Refused::UnusableKey`].

use jiff::Timestamp;
use lunarlight_clock::whole_second;
use lunarlight_crypto::jws::{Compact, JwsError};
use lunarlight_crypto::{Algorithm, JwkSet, Verifier};
use lunarlight_http::Headers;
use serde_json::Value;

pub use id_token::{ALGORITHMS, IdToken, Rules};

use crate::delivery::one;
use crate::refused::Refused;
use crate::verified::{ProofKind, Verified};

mod id_token;
mod pattern;

/// The fewest bits of an RSA key a token is checked with: a modulus of 256
/// bytes without its leading zeros, which is what every implementation
/// measures.
pub const FEWEST_RSA_BITS: usize = 8 * 255 + 1;

/// The header the token is in.
const HEADER: &str = "authorization";
/// The one algorithm that is accepted. A list would let the token choose.
const ALGORITHM: Algorithm = Algorithm::RsaPkcs1Sha256;
/// The most bytes a token is read from.
const MOST: usize = 16 * 1024;
/// How many seconds the issuer's clock and this one may differ.
const SKEW: i64 = 60;
/// The most seconds a claim may say either way of 1970: 2^53 - 1, the most
/// that every language reads exactly.
const EXACT: u64 = (1 << 53) - 1;

/// Who a token has to be from, and for.
#[derive(Debug, Clone, Copy)]
pub struct Expected<'a> {
    /// The names the issuer calls itself by.
    pub issuers: &'a [&'a str],
    /// What the subscription was told to name as the audience.
    pub audience: &'a str,
    /// The account the token has to be issued to. Anyone can have a token
    /// issued for any audience, so without it the sender is anyone.
    pub email: &'a str,
}

impl<'a> Expected<'a> {
    /// A Google Pub/Sub push, of a subscription with this audience and
    /// service account.
    #[must_use]
    pub const fn google(audience: &'a str, email: &'a str) -> Self {
        Self {
            issuers: &["https://accounts.google.com", "accounts.google.com"],
            audience,
            email,
        }
    }
}

/// The refusal of a token `crypto::jws` refused, its form named `what`. A
/// key that does not fit the algorithm is a token signed with an algorithm
/// its key is not for.
fn refused(error: JwsError, what: &str) -> Refused {
    match error {
        JwsError::Malformed => Refused::Malformed {
            what: what.to_owned(),
        },
        JwsError::UnknownKey => Refused::UnknownKey,
        JwsError::UnusableKey => Refused::UnusableKey,
        JwsError::WrongSignature => Refused::WrongSignature,
        _ => Refused::Algorithm,
    }
}

/// Whether one of `keys` signed `token` under `algorithm`, as `verifier`
/// checks it: the key the token names, which fits the algorithm, and is one
/// worth checking with, an RSA key from [`FEWEST_RSA_BITS`] up.
///
/// Leading zero bytes add no bits, and the key is measured without them: a
/// short key padded with zeros is still short. Whether an Ed25519 key's
/// bytes are a point worth checking with is the signature check's to say,
/// which refuses one that fits more than one message. A signature that is
/// no signature names the token's place, `what`.
async fn signed(
    verifier: &impl Verifier,
    token: &Compact<'_>,
    keys: &JwkSet,
    algorithm: Algorithm,
    what: &str,
) -> Result<(), Refused> {
    let key = token
        .key(keys, algorithm)
        .map_err(|error| refused(error, what))?;
    if !key
        .public()
        .is_some_and(|key| key.takes_from(FEWEST_RSA_BITS))
    {
        return Err(Refused::UnusableKey);
    }
    token
        .verify(verifier, algorithm, key)
        .await
        .map_err(|error| refused(error, what))
}

/// Whether the token a delivery carries is the one `expected`, signed by one
/// of `keys`, as `verifier` checks the signature.
///
/// The token says who sent the delivery and nothing of its body, so the proof
/// is [`ProofKind::Presented`], and the same token comes with many deliveries. A
/// message is known by the id in its body.
///
/// # Errors
///
/// Why the delivery is refused. A key the verifier refuses is
/// [`Refused::UnusableKey`].
pub fn verify(
    verifier: &impl Verifier,
    headers: &Headers,
    keys: &JwkSet,
    expected: &Expected<'_>,
    now: Timestamp,
) -> impl Future<Output = Result<Verified, Refused>> + Send {
    pushed(verifier, headers, keys, expected, now)
}

/// What [`verify`] answers, as a future of a type nobody names, which
/// `verify` promises is `Send`.
async fn pushed(
    verifier: &impl Verifier,
    headers: &Headers,
    keys: &JwkSet,
    expected: &Expected<'_>,
    now: Timestamp,
) -> Result<Verified, Refused> {
    let authorization = one(headers, HEADER)?;
    let malformed = || Refused::Malformed {
        what: HEADER.to_owned(),
    };
    let (scheme, written) = authorization.split_once(' ').ok_or_else(malformed)?;
    if !scheme.eq_ignore_ascii_case("bearer") || written.len() > MOST {
        return Err(malformed());
    }
    let token = Compact::read_within(written, MOST).map_err(|error| refused(error, HEADER))?;
    let claims = serde_json::from_slice::<Value>(token.payload()).map_err(|_| malformed())?;
    // Before the key is looked for, so no token can choose how it is checked.
    let algorithm = token
        .algorithm(&[ALGORITHM])
        .map_err(|error| refused(error, HEADER))?;
    if token.key_id().is_none() {
        return Err(Refused::UnknownKey);
    }
    signed(verifier, &token, keys, algorithm, HEADER).await?;
    believed(&claims, expected, now)?;
    Ok(Verified {
        proof: ProofKind::Presented,
        id: None,
        until: None,
    })
}

/// Whether what the token says is what was expected.
fn believed(claims: &Value, expected: &Expected<'_>, now: Timestamp) -> Result<(), Refused> {
    if !text(claims, "iss").is_some_and(|issuer| expected.issuers.contains(&issuer)) {
        return Err(Refused::WrongIssuer);
    }
    if text(claims, "aud") != Some(expected.audience) {
        return Err(Refused::WrongAudience);
    }
    if text(claims, "email") != Some(expected.email)
        || claims.get("email_verified") != Some(&Value::Bool(true))
    {
        return Err(Refused::WrongAccount);
    }
    let seconds = |name| seconds(claims, name);
    let now = whole_second(now);
    let current = seconds("exp").is_some_and(|expires| now < expires.saturating_add(SKEW))
        && seconds("iat").is_some_and(|issued| issued <= now.saturating_add(SKEW));
    if current {
        Ok(())
    } else {
        Err(Refused::OutsideTolerance)
    }
}

/// The whole number of seconds a claim says, as [`whole`] reads it.
fn seconds(claims: &Value, name: &str) -> Option<i64> {
    whole(claims.get(name)?)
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

fn text<'v>(object: &'v Value, name: &str) -> Option<&'v str> {
    object.get(name).and_then(Value::as_str)
}
