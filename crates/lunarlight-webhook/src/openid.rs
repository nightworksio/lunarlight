//! Deliveries that carry a signed token instead of a signature: Google
//! Pub/Sub push with [`verify`], and, with the `id-token` feature, any
//! `OpenID` Connect ID token, held to the [`Rules`] a caller states, with
//! [`Rules::check`], and the activities a channel posts to a bot of
//! Microsoft's Bot Framework, under the framework's rules, with
//! [`BotFramework::verify`].
//!
//! A pushed token is the bearer token of the delivery's one
//! `Authorization`, read as `lunarlight-http`'s `Authorization` reads
//! credentials: the scheme in any case, and space around the whole passed
//! over.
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
//! A pushed token is signed with RS256, by an RSA key. Its modulus is from
//! [`FEWEST_RSA_BITS`] to 8192 bits, counted without leading zero bytes, and
//! its exponent at most 2^33 - 1. An ID token may also be signed with RS384,
//! RS512 and RSASSA-PSS, by such a key; with ES256 and ES384, by a key of
//! type `EC` on the curve `P-256` or `P-384`; and with Ed25519, by a key of
//! type `OKP` on the curve `Ed25519`. Every implementation refuses a key outside
//! those bounds, as [`Refused::UnusableKey`], and a key of another type than
//! the algorithm the token names, or one that says it is for another
//! algorithm or use, as [`Refused::UnfitKey`]. A header that marks a member
//! as critical is [`Refused::Critical`]: each refusal of `crypto::jws` is
//! one of its own here.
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

use lunarlight_clock::{Clock, whole_second};
use lunarlight_crypto::jws::{Compact, JwsError};
use lunarlight_crypto::{Algorithm, JwkSet, Verifier};
use lunarlight_http::{Authorization, Headers};
use lunarlight_secret::Secret;
use serde_json::Value;

#[cfg(feature = "id-token")]
pub use bot_framework::{BOT_FRAMEWORK_LEEWAY, BotFramework, Endorsement, SERVICE_URL};
#[cfg(feature = "id-token")]
pub use id_token::{ALGORITHMS, IdToken, Rules, Screened};

use crate::delivery::one;
use crate::refused::{Refused, Timing};
use crate::verified::{ProofKind, Verified};

#[cfg(feature = "id-token")]
mod bot_framework;
#[cfg(feature = "id-token")]
pub(crate) mod id_token;
#[cfg(feature = "id-token")]
mod pattern;

/// The fewest bits of an RSA key a token is checked with: a modulus of 256
/// bytes without its leading zeros, which is what every implementation
/// measures.
pub const FEWEST_RSA_BITS: usize = 8 * 255 + 1;

/// The header the token is in, as a bearer token of any case.
const HEADER: &str = crate::delivery::AUTHORIZATION;
/// The name of the scheme a token is checked under, and what the id of an
/// ID token starts with.
pub(crate) const SCHEME: &str = "openid";
/// The one algorithm that is accepted. A list would let the token choose.
const ALGORITHM: Algorithm = Algorithm::RsaPkcs1Sha256;
/// The most bytes a token is read from.
pub(crate) const MOST: usize = 16 * 1024;
/// How many seconds the issuer's clock and this one may differ.
pub(crate) const SKEW: i64 = 60;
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
    (algorithm, fewest): (Algorithm, usize),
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

/// Whether the token a delivery carries is the one `expected`, signed by one
/// of `keys`, as `verifier` checks the signature.
///
/// The token says who sent the delivery and nothing of its body, so the proof
/// is [`ProofKind::Presented`], and the same token comes with many deliveries. A
/// message is known by the id in its body.
///
/// Its times are judged at the time `clock` tells once the signature holds.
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
    clock: &impl Clock,
) -> impl Future<Output = Result<Verified, Refused>> + Send {
    pushed(verifier, headers, keys, expected, clock)
}

/// What [`verify`] answers, as a future of a type nobody names, which
/// `verify` promises is `Send`.
async fn pushed(
    verifier: &impl Verifier,
    headers: &Headers,
    keys: &JwkSet,
    expected: &Expected<'_>,
    clock: &impl Clock,
) -> Result<Verified, Refused> {
    let malformed = || Refused::Malformed {
        what: HEADER.to_owned(),
    };
    let written = bearer(headers)?;
    let token =
        Compact::read_within(written.expose(), MOST).map_err(|error| refused(error, HEADER))?;
    let claims = crate::unique::read(token.payload()).map_err(|_| malformed())?;
    // Before the key is looked for, so no token can choose how it is checked.
    let algorithm = token
        .algorithm(&[ALGORITHM])
        .map_err(|error| refused(error, HEADER))?;
    if token.key_id().is_none() {
        return Err(Refused::UnknownKey);
    }
    signed(verifier, &token, keys, (algorithm, FEWEST_RSA_BITS), HEADER).await?;
    believed(&claims, expected, clock.now())?;
    Ok(Verified {
        scheme: SCHEME.to_owned(),
        proof: ProofKind::Presented,
        id: None,
        until: None,
        digest: None,
        key: None,
    })
}

/// The bearer token of the delivery's one `Authorization`, read as
/// `lunarlight-http`'s `Authorization` reads credentials: the scheme in any
/// case, and space around the whole passed over. It is a credential, and
/// stays one.
///
/// # Errors
///
/// [`Refused::Missing`] or [`Refused::Repeated`] where the delivery carries
/// no `Authorization` or more than one, and [`Refused::Malformed`] where it
/// carries no bearer token.
fn bearer(headers: &Headers) -> Result<Secret<String>, Refused> {
    let malformed = || Refused::Malformed {
        what: HEADER.to_owned(),
    };
    let credentials = Authorization::parse(&one(headers, HEADER)?).ok_or_else(malformed)?;
    credentials.bearer().cloned().ok_or_else(malformed)
}

/// Whether what the token says is what was expected.
fn believed(claims: &Value, expected: &Expected<'_>, now: jiff::Timestamp) -> Result<(), Refused> {
    if !claims
        .get("iss")
        .and_then(Value::as_str)
        .is_some_and(|issuer| expected.issuers.contains(&issuer))
    {
        return Err(Refused::WrongIssuer);
    }
    if claims.get("aud").and_then(Value::as_str) != Some(expected.audience) {
        return Err(Refused::WrongAudience);
    }
    if claims.get("email").and_then(Value::as_str) != Some(expected.email)
        || claims.get("email_verified") != Some(&Value::Bool(true))
    {
        return Err(Refused::WrongAccount);
    }
    let outside = |timing| Refused::OutsideTolerance { timing };
    let expires = time(claims.get("exp"), Timing::NoExpiry).map_err(outside)?;
    let issued = time(claims.get("iat"), Timing::NoIssue).map_err(outside)?;
    let now = whole_second(now);
    if now >= expires.saturating_add(SKEW) {
        return Err(outside(Timing::Expired));
    }
    if issued > now.saturating_add(SKEW) {
        return Err(outside(Timing::IssuedAhead));
    }
    Ok(())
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
