//! Short signed tokens for a purpose, with an expiry, minted and read
//! under a ring of keys, kept as their hash; and one-time codes, minted and
//! held to their kept form.
//!
//! ```text
//! mint        { "signing", "purpose", "lasts", "subject"?, "issuer"?, "audience"?, "now" }, random → { "token": { "secret": 0 }, "hash", "issued", "expires" }
//! read        { "keys", "purpose", "leeway"?, "issuer"?, "audience"?, "now", "token", "written"? } → { "key_id", "purpose", "issued", "expires", "subject", "issuer", "hash", "until" }
//! random      random                                                    → { "token": { "secret": 0 }, "hash" }
//! hash        { "token" }                                               → "sha256:…"
//! holds       { "token", "written" | "hex" }                            → true | false
//! code_mint   { "key", "digits"?, "purpose", "subject" }, random       → { "code": { "secret": 0 }, "kept" }
//! code_kept   { "key", "digits"?, "purpose", "subject", "code" }        → "hmac-sha256:…"
//! code_holds  { "key", "digits"?, "purpose", "subject", "kept", "presented" } → true | false
//! totp_code   { "secret", "digits"?, "step" }                           → a secret, its digits
//! totp_check  { "secret", "digits"?, "now", "presented", "after"? }     → step | null
//!
//! A TOTP `step` or `after` that is no whole number, `null` among them,
//! is a failure of kind `bad_step`, as is one past 2^53 − 1.
//! ```
//!
//! A key is `{ "id", "jwk": { "secret": n } }`: its JWK, an `oct` key, an
//! Ed25519 private key to sign or an Ed25519 public key to read, handed
//! as a secret by its place, as is the key of codes, `{ "secret": n }`, and
//! a TOTP secret, its base32 text. A
//! private key to sign with may be its PKCS #8 PEM instead, `{ "id",
//! "pem": { "secret": n } }`.
//! Every token and code presented or held is a secret by its place too, so
//! no credential crosses into the JSON. A token or a code minted is
//! answered as a secret beside the answer's JSON, which names it by its
//! place, as [`Answer`] says, and a TOTP code as a secret alone: the host
//! sends it, and it never prints there.
//!
//! `now` is a moment in milliseconds since 1970, as a host's date gives
//! it, read to its whole second; `lasts` and `leeway` are seconds, and
//! `issued`, `expires` and `until` whole seconds since 1970. The random
//! bytes a host hands are the `jti`'s 16, a token's 32, or a code's draws
//! of 8 each, up to 4. A TOTP `step` and `after` are steps of 30 seconds
//! since 1970. Each signature is made and checked by the pure
//! implementation of `crypto`'s ports, which answers at once.
//!
//! Each refusal is a [`Failure`] of the kind of `lunarlight_token::Kind`,
//! and a request that cannot be read, or that names a key that is no key
//! of its kind, is one of kind `request`.

use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_crypto::{Jwk, PrivateKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_token::{
    Codes, Error, Expect, Hash, KeptCode, Keys, Kind, Mint, Signing, Token, Totp,
};
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Value, json};

use crate::failure::{Failure, Kinded, at_once, read, written};
use crate::given::never_null;
use crate::handed::Handed;
use crate::secret::{Answer, Secret, whole};

/// A place among the secrets a call is handed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    secret: usize,
}

/// A key by its id, its JWK or, of a private key, its PEM a secret.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Named {
    id: String,
    #[serde(default, deserialize_with = "never_null")]
    jwk: Option<Place>,
    #[serde(default, deserialize_with = "never_null")]
    pem: Option<Place>,
}

/// A token to mint.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Minting {
    signing: Named,
    purpose: String,
    lasts: u64,
    #[serde(default, deserialize_with = "never_null")]
    subject: Option<String>,
    #[serde(default, deserialize_with = "never_null")]
    issuer: Option<String>,
    #[serde(default, deserialize_with = "never_null")]
    audience: Option<String>,
    now: i64,
}

/// A token to read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reading {
    keys: Vec<Named>,
    purpose: String,
    #[serde(default, deserialize_with = "never_null")]
    leeway: Option<u64>,
    #[serde(default, deserialize_with = "never_null")]
    issuer: Option<String>,
    #[serde(default, deserialize_with = "never_null")]
    audience: Option<String>,
    now: i64,
    token: Place,
    #[serde(default, deserialize_with = "never_null")]
    written: Option<bool>,
}

/// A token to hash, or to hold to a hash.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Hashing {
    token: Place,
    #[serde(default, deserialize_with = "never_null")]
    written: Option<String>,
    /// A kept hash's digits alone.
    #[serde(default, deserialize_with = "never_null")]
    hex: Option<String>,
}

/// One-time codes: their key, their digits, and what a code is for.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Coding {
    key: Place,
    #[serde(default, deserialize_with = "never_null")]
    digits: Option<usize>,
    purpose: String,
    subject: String,
    #[serde(default, deserialize_with = "never_null")]
    code: Option<Place>,
    #[serde(default, deserialize_with = "never_null")]
    kept: Option<String>,
    #[serde(default, deserialize_with = "never_null")]
    presented: Option<Place>,
}

/// A TOTP secret, its digits, and a step or a code to check.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Totping {
    secret: Place,
    #[serde(default, deserialize_with = "never_null")]
    digits: Option<usize>,
    #[serde(default, deserialize_with = "never_null")]
    now: Option<i64>,
    #[serde(default, deserialize_with = "never_null")]
    presented: Option<Place>,
    /// Named here so no other field is taken; read by [`step`].
    #[serde(rename = "step")]
    _step: Option<IgnoredAny>,
    /// Named here so no other field is taken; read by [`step`].
    #[serde(rename = "after")]
    _after: Option<IgnoredAny>,
}

/// The instant a host told, as a clock reads it.
struct Told(Timestamp);

impl Clock for Told {
    fn now(&self) -> Timestamp {
        self.0
    }
}

/// The instant `milliseconds` since 1970 names.
fn told(milliseconds: i64) -> Result<Told, Failure> {
    Timestamp::from_millisecond(milliseconds)
        .map(Told)
        .map_err(|_| Failure::new(Failure::REQUEST, "`now` is no moment a time holds"))
}

impl Kinded for Error {
    fn kind(&self) -> &'static str {
        Error::kind(self)
    }
}

/// The JWK at `place` among `secrets`.
fn jwk(secrets: &[&Secret], place: &Place) -> Result<Jwk, Failure> {
    Jwk::read_secret(&whole(secrets, place.secret)?)
        .map_err(|_| Failure::new(Failure::REQUEST, "a key is no JWK"))
}

/// The JWK `named` names among `secrets`.
fn named_jwk(secrets: &[&Secret], named: &Named) -> Result<Jwk, Failure> {
    let place = named.jwk.as_ref().ok_or_else(|| {
        Failure::new(
            Failure::REQUEST,
            format_args!("the key {} names no `jwk`", named.id),
        )
    })?;
    jwk(secrets, place)
}

/// A key is no key of the kind it is used as.
fn unkeyed(id: &str, what: &str) -> Failure {
    Failure::new(
        Failure::REQUEST,
        format_args!("the key {id} is no key that {what}"),
    )
}

/// `at` in whole seconds since 1970.
fn seconds(at: Timestamp) -> i64 {
    at.as_second()
}

/// Mints the token `request` asks for, its `jti` drawn from `random`.
///
/// # Errors
///
/// A [`Failure`] of the kind the engine refuses with, or of kind
/// `request`.
pub fn mint(request: &str, random: &[u8], secrets: &[&Secret]) -> Result<Answer, Failure> {
    let minting: Minting = read(request)?;
    let id = minting.signing.id.as_str();
    let signing = if let Some(place) = &minting.signing.pem {
        let pem = whole(secrets, place.secret)?;
        let private =
            PrivateKey::from_pem(&pem).map_err(|_| unkeyed(id, "is read from its PEM"))?;
        Signing::ed25519(id, private)
    } else {
        let key = named_jwk(secrets, &minting.signing)?;
        match (key.shared(), key.private()) {
            (Some(shared), _) => Signing::hmac(id, shared.clone()),
            (_, Some(private)) => Signing::ed25519(id, private.clone()),
            _ => return Err(unkeyed(id, "signs")),
        }
    }
    .map_err(|error| Failure::of(&error))?;
    let mut asked = Mint::new(&minting.purpose, Duration::from_secs(minting.lasts));
    if let Some(subject) = &minting.subject {
        asked = asked.subject(subject);
    }
    if let Some(issuer) = &minting.issuer {
        asked = asked.issuer(issuer);
    }
    if let Some(audience) = &minting.audience {
        asked = asked.audience(audience);
    }
    let clock = told(minting.now)?;
    let crypto = RustCrypto::new(Handed::new(&[]));
    let minted = at_once(
        signing.mint(&crypto, &Handed::new(random), &clock, &asked),
        |error| Failure::of(&error),
    )?;
    Ok(Answer::of(
        &json!({
            "token": { "secret": 0 },
            "hash": minted.hash().to_string(),
            "issued": seconds(minted.issued()),
            "expires": seconds(minted.expires()),
        }),
        vec![Secret::new(minted.token().expose().as_bytes(), None)],
    ))
}

/// Reads the token `request` presents under the keys it names.
///
/// # Errors
///
/// A [`Failure`] of the kind the engine refuses the token with, or of kind
/// `request`.
pub fn read_token(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let reading: Reading = read(request)?;
    let mut keys = Keys::new();
    for named in &reading.keys {
        let key = named_jwk(secrets, named)?;
        let id = named.id.as_str();
        // A JWK is a shared key, or has a public key: of a private one, its
        // public half, which reads what the private one signed.
        keys = match (key.shared(), key.public()) {
            (Some(shared), _) => keys.hmac(id, shared.clone()),
            (None, public) => {
                let public = public.ok_or_else(|| unkeyed(id, "reads"))?;
                keys.ed25519(id, public.clone())
            }
        }
        .map_err(|error| Failure::of(&error))?;
    }
    let mut expect = Expect::new(&reading.purpose);
    if let Some(leeway) = reading.leeway {
        expect = expect.leeway(Duration::from_secs(leeway));
    }
    if let Some(issuer) = &reading.issuer {
        expect = expect.issuer(issuer);
    }
    if let Some(audience) = &reading.audience {
        expect = expect.audience(audience);
    }
    let clock = told(reading.now)?;
    let token = whole(secrets, reading.token.secret)?;
    let crypto = RustCrypto::verifying();
    let mut claims = at_once(
        keys.read(&crypto, &clock, token.expose(), &expect),
        |error| Failure::of(&error),
    )?;
    if let Some(written) = reading.written {
        claims = claims.once(written).map_err(|error| Failure::of(&error))?;
    }
    Ok(written(&json!({
        "key_id": claims.key_id(),
        "purpose": claims.purpose(),
        "issued": seconds(claims.issued()),
        "expires": seconds(claims.expires()),
        "subject": claims.subject(),
        "issuer": claims.issuer(),
        "hash": claims.hash().to_string(),
        "until": seconds(claims.spend().until()),
    })))
}

/// A token of the random bytes `random` alone, and its hash.
///
/// # Errors
///
/// A [`Failure`] of kind `unrandom` where the host handed fewer than 32.
pub fn random(random: &[u8]) -> Result<Answer, Failure> {
    let token = Token::random(&Handed::new(random)).map_err(|error| Failure::of(&error))?;
    Ok(Answer::of(
        &json!({ "token": { "secret": 0 }, "hash": token.hash().to_string() }),
        vec![Secret::new(token.expose().as_bytes(), None)],
    ))
}

/// The hash of the token `request` names, or whether it is the token a
/// kept hash is of, `written` with its prefix or `hex` without it.
///
/// # Errors
///
/// A [`Failure`] of kind `bad_hash` where a kept hash is not written as
/// one, or of kind `request`.
pub fn hash(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let hashing: Hashing = read(request)?;
    let token = whole(secrets, hashing.token.secret)?;
    let kept = match (hashing.written, hashing.hex) {
        (None, None) => return Ok(written(&Hash::of(token.expose()).to_string())),
        (Some(kept), None) => Hash::read(&kept),
        (None, Some(hex)) => Hash::read_hex(&hex),
        (Some(_), Some(_)) => {
            return Err(Failure::new(
                Failure::REQUEST,
                "a kept hash is named as `written` or as `hex`",
            ));
        }
    };
    let kept = kept.map_err(|error| Failure::of(&error))?;
    Ok(written(&kept.holds(token.expose())))
}

/// The codes `coding` names.
fn codes(coding: &Coding, secrets: &[&Secret]) -> Result<Codes, Failure> {
    let key = jwk(secrets, &coding.key)?;
    let shared = key
        .shared()
        .ok_or_else(|| Failure::new(Failure::REQUEST, "a code is kept under a shared key"))?;
    let codes = Codes::new(shared.clone()).map_err(|error| Failure::of(&error))?;
    match coding.digits {
        Some(digits) => codes.digits(digits).map_err(|error| Failure::of(&error)),
        None => Ok(codes),
    }
}

/// The secret at `place` among `secrets`, where the request names one as
/// `what`.
fn named(
    place: Option<&Place>,
    what: &str,
    secrets: &[&Secret],
) -> Result<lunarlight_secret::Secret<String>, Failure> {
    let place = place.ok_or_else(|| {
        Failure::new(
            Failure::REQUEST,
            format_args!("the request names no `{what}`"),
        )
    })?;
    whole(secrets, place.secret)
}

/// A one-time code minted as `request` asks, drawn from `random`, and its
/// kept form.
///
/// # Errors
///
/// A [`Failure`] of the kind the engine refuses with, or of kind
/// `request`.
pub fn code_mint(request: &str, random: &[u8], secrets: &[&Secret]) -> Result<Answer, Failure> {
    let coding: Coding = read(request)?;
    let codes = codes(&coding, secrets)?;
    let minted = codes
        .mint(&Handed::new(random), &coding.purpose, &coding.subject)
        .map_err(|error| Failure::of(&error))?;
    Ok(Answer::of(
        &json!({ "code": { "secret": 0 }, "kept": minted.kept().to_string() }),
        vec![Secret::new(minted.code().expose().as_bytes(), None)],
    ))
}

/// The kept form of the code `request` names.
///
/// # Errors
///
/// A [`Failure`] of the kind the engine refuses with, or of kind
/// `request`.
pub fn code_kept(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let coding: Coding = read(request)?;
    let codes = codes(&coding, secrets)?;
    let code = named(coding.code.as_ref(), "code", secrets)?;
    let kept = codes
        .kept(&coding.purpose, &coding.subject, code.expose())
        .map_err(|error| Failure::of(&error))?;
    Ok(written(&kept.to_string()))
}

/// Whether the code `request` presents is the one kept.
///
/// # Errors
///
/// A [`Failure`] of the kind the engine refuses with, or of kind
/// `request`.
pub fn code_holds(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let coding: Coding = read(request)?;
    let codes = codes(&coding, secrets)?;
    let kept = coding
        .kept
        .as_deref()
        .ok_or_else(|| Failure::new(Failure::REQUEST, "the request names no `kept`"))?;
    let kept = KeptCode::read(kept).map_err(|error| Failure::of(&error))?;
    let presented = named(coding.presented.as_ref(), "presented", secrets)?;
    let holds = codes
        .holds(&kept, &coding.purpose, &coding.subject, presented.expose())
        .map_err(|error| Failure::of(&error))?;
    Ok(written(&holds))
}

/// The TOTP secret `totping` names, of the digits it names.
fn totp(totping: &Totping, secrets: &[&Secret]) -> Result<Totp, Failure> {
    let secret = whole(secrets, totping.secret.secret)?;
    let totp = Totp::from_base32(secret.expose()).map_err(|error| Failure::of(&error))?;
    match totping.digits {
        Some(digits) => totp.digits(digits).map_err(|error| Failure::of(&error)),
        None => Ok(totp),
    }
}

/// The step `request` names as `name`, read from the request as JSON rather
/// than as a field of [`Totping`]: serde reads a `null` of an `Option` as
/// no value at all, and an `after` of `null` would take every code again.
/// A step is a whole number; any other value the request names, text, a
/// fraction, one below zero or `null`, is refused as `bad_step`, never read
/// as none or as another step.
fn step(request: &str, name: &str) -> Result<Option<u64>, Failure> {
    let named: Value = read(request)?;
    named
        .get(name)
        .map(|value| {
            value
                .as_u64()
                .ok_or_else(|| Failure::new(Kind::BadStep.name(), Kind::BadStep))
        })
        .transpose()
}

/// The TOTP code of the step `request` names.
///
/// # Errors
///
/// A [`Failure`] of the kind the engine refuses with, or of kind
/// `request`.
pub fn totp_code(request: &str, secrets: &[&Secret]) -> Result<Secret, Failure> {
    let totping: Totping = read(request)?;
    let totp = totp(&totping, secrets)?;
    let step = step(request, "step")?
        .ok_or_else(|| Failure::new(Failure::REQUEST, "the request names no `step`"))?;
    let code = totp.code(step).map_err(|error| Failure::of(&error))?;
    Ok(Secret::new(code.expose().as_bytes(), None))
}

/// The step the TOTP code `request` presents holds at, or `null`.
///
/// # Errors
///
/// A [`Failure`] of the kind the engine refuses with, or of kind
/// `request`.
pub fn totp_check(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let totping: Totping = read(request)?;
    let after = step(request, "after")?;
    let totp = totp(&totping, secrets)?;
    let now = totping
        .now
        .ok_or_else(|| Failure::new(Failure::REQUEST, "the request names no `now`"))?;
    let clock = told(now)?;
    let presented = named(totping.presented.as_ref(), "presented", secrets)?;
    let held = totp
        .check(&clock, presented.expose(), after)
        .map_err(|error| Failure::of(&error))?;
    Ok(written(&held))
}

#[cfg(test)]
mod tests;
