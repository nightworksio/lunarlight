//! Deliveries that carry a signed token instead of a signature: Google
//! Pub/Sub push with [`verify`], and any `OpenID` Connect ID token, held to
//! the [`Rules`] a caller states, with [`Rules::check`].
//!
//! The issuer's keys are the caller's to fetch and keep. They change every
//! few weeks, so [`Refused::UnknownKey`] is the sign to fetch them again, and
//! not more than once in a while: anyone can name a key that does not exist.
//!
//! A key is RSA, for RS256. Its modulus is from 2048 to 8192 bits, counted
//! without leading zero bytes, and its exponent at most 2^33 - 1. An ID token
//! may also be signed with Ed25519, by a key of type `OKP` on the curve
//! `Ed25519`. Every implementation refuses a key outside those bounds, as
//! [`Refused::UnusableKey`], and a key of another type than the algorithm the
//! token names, or one that says it is for another algorithm or use, as
//! [`Refused::Algorithm`].

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::Timestamp;
use lunarlight_http::Headers;
use rsa::pkcs1v15::{Signature, VerifyingKey};
use rsa::signature::Verifier as _;
use rsa::{BoxedUint, PublicKey};
use serde_json::Value;
use sha2::Sha256;

pub use id_token::{Algorithm, IdToken, Rules};

use crate::delivery::one;
use crate::refused::Refused;
use crate::verified::{Proof, Verified};

mod id_token;
mod pattern;

/// The header the token is in.
const HEADER: &str = "authorization";
/// The one algorithm that is accepted. A list would let the token choose.
const ALGORITHM: &str = "RS256";
/// The most bytes a token is read from.
const MOST: usize = 16 * 1024;
/// The shortest modulus, in bytes without leading zeros, a key may have: 2048
/// bits. The RSA library refuses a modulus over 8192 bits and an exponent
/// over 2^33 - 1 of its own accord.
const SHORTEST: usize = 256;
/// The bytes of an Ed25519 key.
const ED25519: usize = 32;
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

/// An issuer's public keys.
#[derive(Debug, Clone)]
pub struct Jwks(Vec<Value>);

impl Jwks {
    /// The keys in `json`, as the issuer publishes them.
    ///
    /// # Errors
    ///
    /// Where it is not a JSON object with a list of `keys`.
    pub fn read(json: &[u8]) -> Result<Self, Refused> {
        match serde_json::from_slice::<Value>(json)
            .ok()
            .as_mut()
            .and_then(|set| set.get_mut("keys"))
        {
            Some(Value::Array(keys)) => Ok(Self(std::mem::take(keys))),
            _ => Err(Refused::UnusableKey),
        }
    }

    /// The key `id`, where there is one and it is for [`ALGORITHM`].
    fn verifying(&self, id: &str) -> Result<VerifyingKey<Sha256>, Refused> {
        rsa(self.typed(Some(id), Algorithm::Rs256)?)
    }

    /// The key `id` names, or with no id the only key there is, where it is
    /// of the type `algorithm` is checked with, and says it is for no other
    /// algorithm and no other use.
    fn typed(&self, id: Option<&str>, algorithm: Algorithm) -> Result<&Value, Refused> {
        let key = match id {
            Some(id) => self.0.iter().find(|key| text(key, "kid") == Some(id)),
            None => match self.0.as_slice() {
                [only] => Some(only),
                _ => None,
            },
        }
        .ok_or(Refused::UnknownKey)?;
        let is = |name, wanted| text(key, name).is_none_or(|value| value == wanted);
        let (kind, curve) = algorithm.key();
        if text(key, "kty") != Some(kind)
            || curve.is_some_and(|curve| text(key, "crv") != Some(curve))
            || !is("alg", algorithm.name())
            || !is("use", "sig")
        {
            return Err(Refused::Algorithm);
        }
        Ok(key)
    }
}

/// The RSA key `key` writes, where it is one worth checking with.
fn rsa(key: &Value) -> Result<VerifyingKey<Sha256>, Refused> {
    // Leading zero bytes add no bits, so they are taken off before the
    // modulus is measured: a short key padded with zeros is still short.
    let number = |name| {
        text(key, name)
            .and_then(|value| URL_SAFE_NO_PAD.decode(value).ok())
            .map(|bytes| {
                let start = bytes.iter().take_while(|byte| **byte == 0).count();
                bytes.into_iter().skip(start).collect::<Vec<u8>>()
            })
    };
    number("n")
        .filter(|modulus| modulus.len() >= SHORTEST)
        .zip(number("e"))
        .and_then(|(modulus, exponent)| {
            let modulus = BoxedUint::from_be_slice_vartime(&modulus);
            let exponent = BoxedUint::from_be_slice_vartime(&exponent);
            PublicKey::new(modulus, exponent).ok()
        })
        .map(VerifyingKey::new)
        .ok_or(Refused::UnusableKey)
}

/// The Ed25519 key `key` writes: its 32 bytes. Whether they are a point
/// worth checking with is the signature check's to say, which refuses one
/// that fits more than one message.
fn ed25519(key: &Value) -> Result<Vec<u8>, Refused> {
    text(key, "x")
        .and_then(|value| URL_SAFE_NO_PAD.decode(value).ok())
        .filter(|bytes| bytes.len() == ED25519)
        .ok_or(Refused::UnusableKey)
}

/// Whether the token a delivery carries is the one `expected`, signed by one
/// of `keys`.
///
/// The token says who sent the delivery and nothing of its body, so the proof
/// is [`Proof::Presented`], and the same token comes with many deliveries. A
/// message is known by the id in its body.
///
/// # Errors
///
/// Why the delivery is refused.
pub fn verify(
    headers: &Headers,
    keys: &Jwks,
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
    let (signed, signature) = written.rsplit_once('.').ok_or_else(malformed)?;
    let (head, claims) = signed.split_once('.').ok_or_else(malformed)?;
    let object = |part| {
        URL_SAFE_NO_PAD
            .decode(part)
            .ok()
            .and_then(|json| serde_json::from_slice::<Value>(&json).ok())
            .ok_or_else(malformed)
    };
    let (head, claims) = (object(head)?, object(claims)?);
    // Before the key is looked for, so no token can choose how it is checked.
    if text(&head, "alg") != Some(ALGORITHM) || head.get("crit").is_some() {
        return Err(Refused::Algorithm);
    }
    let key = keys.verifying(text(&head, "kid").ok_or(Refused::UnknownKey)?)?;
    let signature = URL_SAFE_NO_PAD
        .decode(signature)
        .ok()
        .and_then(|bytes| Signature::try_from(bytes.as_slice()).ok())
        .ok_or_else(malformed)?;
    key.verify(signed.as_bytes(), &signature)
        .map_err(|_| Refused::WrongSignature)?;
    believed(&claims, expected, now)?;
    Ok(Verified {
        proof: Proof::Presented,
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
    let now = now.as_second();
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
