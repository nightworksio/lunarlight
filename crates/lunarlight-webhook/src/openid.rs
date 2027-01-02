//! Deliveries that carry a signed token instead of a signature: Google
//! Pub/Sub push with [`verify`], and, with the `id-token` feature, the
//! activities a channel posts to a bot of Microsoft's Bot Framework, under
//! the framework's rules, with [`BotFramework::verify`]. Those rules are
//! `lunarlight-openid`'s, which holds any `OpenID` Connect ID token to the
//! rules a caller states.
//!
//! A pushed token is the bearer token of the delivery's one
//! `Authorization`, read as `lunarlight-http`'s `Authorization` reads
//! credentials: the scheme in any case, and space around the whole passed
//! over.
//!
//! The issuer's keys are the caller's to fetch and keep. They change every
//! few weeks, so [`VerifyError::UnknownKey`] is the sign to fetch them again, and
//! not more than once in a while: anyone can name a key that does not exist.
//!
//! The keys are a [`JwkSet`] of `crypto`, which passes over a key it cannot
//! read, as RFC 7517 allows, so an issuer that publishes one of a new kind
//! still has its others found; a token that names such a key is refused as
//! [`VerifyError::UnusableKey`]. A token is read, its algorithm checked and its
//! key looked up by `crypto::jws`.
//!
//! A pushed token is signed with RS256, by an RSA key. Its modulus is from
//! [`FEWEST_RSA_BITS`] to 8192 bits, counted without leading zero bytes, and
//! its exponent at most 2^33 - 1. Every implementation refuses a key outside
//! those bounds, as [`VerifyError::UnusableKey`], and a key of another type than
//! the algorithm the token names, or one that says it is for another
//! algorithm or use, as [`VerifyError::UnfitKey`]. A header that marks a member
//! as critical is [`VerifyError::Critical`]: each refusal of `crypto::jws` is
//! one of its own here.
//!
//! A time a token says is a whole number of seconds from 1970, read by its
//! value, so `1.0` and `1e9` are times and `-1` is not: a token issued
//! before 1970 is one nobody issued. Each time that is not accepted is
//! [`VerifyError::OutsideTolerance`] with the [`Timing`] that says which.
//!
//! A signature is checked through the `Verifier` of `crypto` the caller
//! hands over, which takes RSA keys from [`FEWEST_RSA_BITS`] up, as
//! `RustCrypto::verifying().taking_rsa_from(FEWEST_RSA_BITS)` of
//! `lunarlight-crypto-rustcrypto` does. A verifier that takes fewer bits
//! takes no key here that would be refused, and one that takes more refuses
//! the keys between as [`VerifyError::UnusableKey`].

use lunarlight_clock::{Clock, whole_second};
use lunarlight_crypto::jws::{Compact, JwsError, claimed_instant};
use lunarlight_crypto::{Algorithm, JwkSet, Verifier};
use lunarlight_http::{Authorization, Headers};
use lunarlight_json::strict::{Mark, unique_bounded};
use lunarlight_secret::Secret;
use serde_json::Value;

#[cfg(feature = "id-token")]
pub use bot_framework::{BOT_FRAMEWORK_LEEWAY, BotFramework, Endorsement, SERVICE_URL};

use crate::delivery::one;
use crate::refused::{Timing, VerifyError};
use crate::verified::{ProofKind, Verified};

#[cfg(feature = "id-token")]
mod bot_framework;

/// The fewest bits of an RSA key a token is checked with: a modulus of 256
/// bytes without its leading zeros, which is what every implementation
/// measures.
pub const FEWEST_RSA_BITS: usize = 8 * 255 + 1;

/// The header the token is in, as a bearer token of any case.
const HEADER: &str = crate::delivery::AUTHORIZATION;
/// The name of the scheme a token is checked under, and what the id of an
/// ID token starts with, as `lunarlight-openid` writes it.
pub(crate) const SCHEME: &str = "openid";
/// The one algorithm that is accepted. A list would let the token choose.
const ALGORITHM: Algorithm = Algorithm::RsaPkcs1Sha256;
/// The most bytes a token is read from.
pub(crate) const MOST_TOKEN_BYTES: usize = 16 * 1024;
/// How many seconds the issuer's clock and this one may differ.
pub(crate) const SKEW: i64 = 60;

/// Who a token has to be from, and for.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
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
fn refused(error: JwsError, what: &str) -> VerifyError {
    let malformed = || VerifyError::Malformed {
        what: what.to_owned(),
    };
    match error {
        JwsError::Algorithm => VerifyError::Algorithm,
        JwsError::Critical => VerifyError::Critical,
        JwsError::UnknownKey => VerifyError::UnknownKey,
        JwsError::UnfitKey => VerifyError::UnfitKey,
        JwsError::UnusableKey | JwsError::Chain(_) => VerifyError::UnusableKey,
        JwsError::WrongSignature => VerifyError::WrongSignature,
        // `JwsError::Malformed`, and any refusal `crypto` adds.
        _ => malformed(),
    }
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
/// [`VerifyError::UnusableKey`].
pub fn verify(
    verifier: &impl Verifier,
    headers: &Headers,
    keys: &JwkSet,
    expected: &Expected<'_>,
    clock: &impl Clock,
) -> impl Future<Output = Result<Verified, VerifyError>> + Send {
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
) -> Result<Verified, VerifyError> {
    let malformed = || VerifyError::Malformed {
        what: HEADER.to_owned(),
    };
    let written = bearer(headers)?;
    let token = Compact::read_within(written.expose(), MOST_TOKEN_BYTES)
        .map_err(|error| refused(error, HEADER))?;
    let claims: Value = unique_bounded(token.payload(), Mark::Refused).map_err(|_| malformed())?;
    // Before the key is looked for, so no token can choose how it is checked.
    let algorithm = token
        .algorithm(&[ALGORITHM])
        .map_err(|error| refused(error, HEADER))?;
    if token.key_id().is_none() {
        return Err(VerifyError::UnknownKey);
    }
    token
        .verify_among(verifier, keys, algorithm, FEWEST_RSA_BITS, FEWEST_RSA_BITS)
        .await
        .map_err(|error| refused(error, HEADER))?;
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
/// Nothing of it is checked: it is for a caller that holds the token to
/// rules of its own, such as `lunarlight-openid`'s `Rules`, where no scheme
/// here states them.
///
/// # Errors
///
/// [`VerifyError::Missing`] or [`VerifyError::Repeated`] where the delivery carries
/// no `Authorization` or more than one, and [`VerifyError::Malformed`] where it
/// carries no bearer token.
pub fn bearer(headers: &Headers) -> Result<Secret<String>, VerifyError> {
    let malformed = || VerifyError::Malformed {
        what: HEADER.to_owned(),
    };
    let credentials = Authorization::parse(&one(headers, HEADER)?).ok_or_else(malformed)?;
    credentials.bearer().cloned().ok_or_else(malformed)
}

/// Whether what the token says is what was expected.
fn believed(
    claims: &Value,
    expected: &Expected<'_>,
    now: jiff::Timestamp,
) -> Result<(), VerifyError> {
    if !claims
        .get("iss")
        .and_then(Value::as_str)
        .is_some_and(|issuer| expected.issuers.contains(&issuer))
    {
        return Err(VerifyError::WrongIssuer);
    }
    if claims.get("aud").and_then(Value::as_str) != Some(expected.audience) {
        return Err(VerifyError::WrongAudience);
    }
    if claims.get("email").and_then(Value::as_str) != Some(expected.email)
        || claims.get("email_verified") != Some(&Value::Bool(true))
    {
        return Err(VerifyError::WrongAccount);
    }
    let outside = |timing| VerifyError::OutsideTolerance { timing };
    // The time the claim `name` says, which is `missing` where it is not there.
    let time = |name: &str, missing: Timing| {
        let claim = claims.get(name).ok_or(outside(missing))?;
        claimed_instant(claim).ok_or(outside(Timing::NotWhole))
    };
    let expires = time("exp", Timing::NoExpiry)?;
    let issued = time("iat", Timing::NoIssue)?;
    let now = whole_second(now);
    if now >= expires.saturating_add(SKEW) {
        return Err(outside(Timing::Expired));
    }
    if issued > now.saturating_add(SKEW) {
        return Err(outside(Timing::IssuedAhead));
    }
    Ok(())
}
