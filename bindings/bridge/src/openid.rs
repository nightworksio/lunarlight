//! Checking an `OpenID` Connect ID token, or a bearer token, against the
//! rules a caller states, described as JSON.
//!
//! ```text
//! { "token": 0, "jwks": { "keys": […] },
//!   "issuers": ["https://token.actions.example"], "audiences": ["https://hooks.example"],
//!   "profile": "id_token", "party": "client", "nonce": 1,
//!   "access_token": 2, "code": 3, "require_hashes": true,
//!   "algorithms": ["RS256", "ES256", "EdDSA"], "leeway": 60, "max_age": 600, "lifetime": 3600,
//!   "fewest_rsa_bits": 3072, "claims": { "repository": "org/*" },
//!   "now": "2026-01-01T00:00:00Z" }
//! ```
//!
//! `token`, `nonce`, `access_token` and `code` are each the place of a
//! secret handle among those the call is handed, as the `secret` module
//! says: the token, and what was issued with it, are credentials, which
//! cross as text nowhere. `issuers` and `audiences` name one or more each,
//! and everything after them may be left out. `profile` is `id_token`, or
//! `jwt` for a bearer token that need not name `sub` or `iat`.
//! `require_hashes` refuses a token that lacks the `at_hash` of the access
//! token or the `c_hash` of the code named, and is `false` where it is left
//! out. The durations are whole seconds, and `fewest_rsa_bits` only raises
//! the floor: a number past what this machine counts in is past every key,
//! and refuses every RSA key as one. The issuer's keys are as it publishes
//! them, and keys left out, or `null`, are none. `now` is the instant the
//! token is held to its rules at, in RFC 3339.
//!
//! [`screen`] holds a token to its rules with no key, for a host that
//! fetches the issuer's keys for each token: the same request, with no
//! `jwks`.
//!
//! A token that was checked is an [`IdToken`]. A token is presented again
//! and again until it expires, so a host that takes one once keeps its
//! [`IdToken::id`] until its [`IdToken::until`]; in a build with
//! `webhook-id-token`, its `verified` is the delivery webhook's
//! `Verified::once` takes once.
//!
//! A refusal is a [`Failure`] of the refusal's kind, said in the engine's
//! words, and one that names what it is about, the token or the claim that
//! is malformed or wrong, carries it as `what` in its detail; one for a
//! time that is not accepted carries which, as `timing`. [`refused`] makes
//! one by its kind, for a host whose package lets a caller make one itself.
//!
//! The engine takes the ports of `crypto`, and the bridge hands it the pure
//! implementation of them, which answers at once: the check's future is
//! polled once, and is ready.

use std::collections::BTreeMap;
use std::time::Duration;

use lunarlight_crypto::{Algorithm, JwkSet};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_openid::{ALGORITHMS, FEWEST_RSA_BITS, Rules, Timing, TokenError};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::failure::{Failure, at_once, read, written};
use crate::given::never_null;
use crate::rfc3339::At;
use crate::secret::{Secret, whole};

/// An ID token and the rules it is held to, as JSON describes them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Presented {
    token: usize,
    jwks: Option<Value>,
    issuers: Vec<String>,
    audiences: Vec<String>,
    #[serde(default, deserialize_with = "never_null")]
    profile: Option<Profile>,
    #[serde(default, deserialize_with = "never_null")]
    party: Option<String>,
    #[serde(default, deserialize_with = "never_null")]
    nonce: Option<usize>,
    #[serde(default, deserialize_with = "never_null")]
    access_token: Option<usize>,
    #[serde(default, deserialize_with = "never_null")]
    code: Option<usize>,
    #[serde(default)]
    require_hashes: bool,
    #[serde(default, deserialize_with = "never_null")]
    algorithms: Option<Vec<String>>,
    #[serde(default, deserialize_with = "never_null")]
    leeway: Option<u64>,
    #[serde(default, deserialize_with = "never_null")]
    max_age: Option<u64>,
    #[serde(default, deserialize_with = "never_null")]
    lifetime: Option<u64>,
    #[serde(default, deserialize_with = "never_null")]
    fewest_rsa_bits: Option<u64>,
    #[serde(default)]
    claims: BTreeMap<String, String>,
    now: At,
}

/// Which claims a token has to carry, as the rules' constructors say.
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Profile {
    /// An ID token, with `sub` and `iat`.
    IdToken,
    /// A bearer token, which need carry neither.
    Jwt,
}

/// What every signature is checked with: the pure implementation of the
/// ports, taking an RSA key from the size every implementation of the
/// engine takes one.
fn verifier() -> RustCrypto<()> {
    RustCrypto::verifying().taking_rsa_from(FEWEST_RSA_BITS)
}

/// Whether `name` names an algorithm an ID token is checked with, as JWS
/// names it: a host that reads its rules from values of its own refuses
/// another where it reads them.
#[must_use]
pub fn is_algorithm(name: &str) -> bool {
    Algorithm::from_jws(name).is_some_and(|named| ALGORITHMS.contains(&named))
}

/// What a request states, read: the token, its issuer's keys, the rules it
/// is held to, and the instant it is held to them at.
struct Stated {
    token: lunarlight_secret::Secret<String>,
    jwks: Option<Value>,
    rules: Rules,
    clock: At,
}

/// The token and the rules `request` states, each secret it names taken
/// from `secrets`.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where `request` cannot be read, names no
/// issuer or no audience, names an algorithm no token is checked with, or
/// names a secret it was not handed or one whose value is not UTF-8.
fn stated(request: &str, secrets: &[&Secret]) -> Result<Stated, Failure> {
    let presented: Presented = read(request)?;
    let token = whole(secrets, presented.token)?;
    let mut issuers = presented.issuers.into_iter();
    let mut audiences = presented.audiences.into_iter();
    let (Some(issuer), Some(audience)) = (issuers.next(), audiences.next()) else {
        return Err(Failure::new(
            Failure::REQUEST,
            "an ID token is held to an issuer and an audience at least",
        ));
    };
    let mut rules = match presented.profile.unwrap_or(Profile::IdToken) {
        Profile::IdToken => Rules::new(issuer, audience),
        Profile::Jwt => Rules::jwt(issuer, audience),
    };
    rules = issuers.fold(rules, Rules::with_issuer);
    rules = audiences.fold(rules, Rules::with_audience);
    if let Some(party) = presented.party {
        rules = rules.party(party);
    }
    if let Some(nonce) = presented.nonce {
        rules = rules.nonce(whole(secrets, nonce)?);
    }
    if let Some(access_token) = presented.access_token {
        rules = rules.access_token(whole(secrets, access_token)?);
    }
    if let Some(code) = presented.code {
        rules = rules.code(whole(secrets, code)?);
    }
    if presented.require_hashes {
        rules = rules.require_hashes();
    }
    if let Some(names) = presented.algorithms {
        let algorithms = names
            .iter()
            .map(|name| {
                Algorithm::from_jws(name)
                    .filter(|named| ALGORITHMS.contains(named))
                    .ok_or_else(|| {
                        Failure::new(
                            Failure::REQUEST,
                            format_args!("no algorithm is named {name:?}"),
                        )
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        rules = rules.algorithms(&algorithms);
    }
    if let Some(leeway) = presented.leeway {
        rules = rules.leeway(Duration::from_secs(leeway));
    }
    if let Some(max_age) = presented.max_age {
        rules = rules.max_age(Duration::from_secs(max_age));
    }
    if let Some(lifetime) = presented.lifetime {
        rules = rules.lifetime(Duration::from_secs(lifetime));
    }
    if let Some(bits) = presented.fewest_rsa_bits {
        // Every language reads the floor as a whole number to 2^53 - 1, and
        // a machine of 32 bits counts to 2^32 - 1: a floor past that is
        // past every key there is, as the floor it is read as.
        rules = rules.fewest_rsa_bits(usize::try_from(bits).unwrap_or(usize::MAX));
    }
    rules = presented
        .claims
        .into_iter()
        .fold(rules, |rules, (name, pattern)| rules.claim(name, pattern));
    Ok(Stated {
        token,
        jwks: presented.jwks,
        rules,
        clock: presented.now,
    })
}

/// Checks the ID token `request` presents against the rules it states,
/// each secret it names the one at its place in `secrets`.
///
/// # Errors
///
/// A [`Failure`] of the kind of the refusal, `unusable_key` where the keys
/// are not a key set, or of kind `request` where `request` cannot be read,
/// names no issuer or no audience, names an algorithm no token is checked
/// with, or names a secret it was not handed.
pub fn check(request: &str, secrets: &[&Secret]) -> Result<IdToken, Failure> {
    let Stated {
        token,
        jwks,
        rules,
        clock,
    } = stated(request, secrets)?;
    let keys = JwkSet::read(jwks.unwrap_or_default().to_string().as_bytes())
        .map_err(|_| refusal(&TokenError::UnusableKey))?;
    let verifier = verifier();
    let checked = rules.check(&verifier, token.expose(), &keys, &clock);
    at_once(checked, |refused| refusal(&refused)).map(IdToken)
}

/// The ID token `request` presents held to the rules it states with no
/// key, each secret it names the one at its place in `secrets`, as
/// [`Rules::screen`] holds it, for a host that fetches the issuer's keys
/// for each token: `{ "issuer", "key_id" }`, as JSON, with the keys that
/// check it, and `key_id` null where the token names no key.
///
/// Nothing is proven: a token the screen passes is checked whole with
/// [`check`], its signature first.
///
/// # Errors
///
/// A [`Failure`] of the kind of the refusal, or of kind `request` where
/// [`check`] would refuse it as one, or it holds keys, which a screen does
/// not read.
pub fn screen(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let Stated {
        token,
        jwks,
        rules,
        clock,
    } = stated(request, secrets)?;
    if jwks.is_some() {
        return Err(Failure::new(
            Failure::REQUEST,
            "a token is screened with no keys, and these are read where it is checked",
        ));
    }
    let screened = rules
        .screen(token.expose(), &clock)
        .map_err(|refused| refusal(&refused))?;
    Ok(written(
        &json!({ "issuer": screened.issuer(), "key_id": screened.key_id() }),
    ))
}

/// An ID token that was checked. What it says is asked for, and never
/// shown.
#[derive(Debug, Clone)]
pub struct IdToken(pub(crate) lunarlight_openid::IdToken);

impl IdToken {
    /// What it says, as JSON: `{ "issuer", "subject" }`, with `subject`
    /// null where a bearer token names none. Its other claims are asked for
    /// one at a time, by name.
    #[must_use]
    pub fn said(&self) -> String {
        written(&json!({ "issuer": self.0.issuer(), "subject": self.0.subject() }))
    }

    /// Its claim `name` as text, where it carries one a pattern reads.
    #[must_use]
    pub fn claim(&self, name: &str) -> Option<String> {
        self.0.claim(name)
    }

    /// Which token it is: `openid:` and the SHA-256 of what it signs, in
    /// hex, which a host that takes a token once keeps.
    #[must_use]
    pub fn id(&self) -> String {
        self.0.id().to_owned()
    }

    /// The instant it stops being accepted, its `exp` with the leeway, in RFC
    /// 3339 as jiff writes it: a host that takes it once keeps its
    /// [`id`](Self::id) until then.
    #[must_use]
    pub fn until(&self) -> String {
        self.0.until().to_string()
    }

    /// The token as a delivery, presented under `openid`, which webhook's
    /// `Verified::once` accepts once.
    #[cfg(feature = "webhook-id-token")]
    #[must_use]
    pub fn verified(&self) -> crate::webhook::Verified {
        crate::webhook::Verified(lunarlight_webhook::Verified::from(&self.0))
    }
}

/// A refusal, as the host is told it, with what it is about as `what`
/// where it names that, and the time that is not accepted as `timing`. Its
/// message names a claim at most, and never a value the token says.
fn refusal(refused: &TokenError) -> Failure {
    let failure = Failure::new(refused.kind(), refused).said_by(refused);
    match refused {
        TokenError::Malformed { what } | TokenError::WrongClaim { what } => {
            failure.with("what", what.as_str())
        }
        TokenError::OutsideTolerance { timing } => failure.with("timing", timing.name()),
        _ => failure,
    }
}

/// What a refusal a host makes itself is about, as JSON describes it:
/// `{ "what", "timing" }`, each where the refusal names it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct About {
    #[serde(default)]
    what: String,
    timing: Option<String>,
}

/// The refusal of `kind` about what `about` describes, `{ "what", "timing" }`
/// as JSON, as the engine tells it: the same kind, message and detail, for a
/// host that makes a refusal itself, as a PHP caller constructs one.
///
/// A refusal that names what it is about names nothing where it is given
/// nothing. One of a time that names none is of one that expired, as every
/// package makes it.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where the engine has no refusal of
/// `kind`, where `about` is not JSON of that shape, or where it names a
/// time there is none of.
pub fn refused(kind: &str, about: &str) -> Result<Failure, Failure> {
    let About { what, timing } = read(about)?;
    let refused = match kind {
        "malformed" => TokenError::Malformed { what },
        "wrong_signature" => TokenError::WrongSignature,
        "outside_tolerance" => TokenError::OutsideTolerance {
            timing: timing.as_deref().map_or(Ok(Timing::Expired), timed)?,
        },
        "unusable_key" => TokenError::UnusableKey,
        "unknown_key" => TokenError::UnknownKey,
        "algorithm" => TokenError::Algorithm,
        "critical" => TokenError::Critical,
        "unfit_key" => TokenError::UnfitKey,
        "wrong_issuer" => TokenError::WrongIssuer,
        "wrong_audience" => TokenError::WrongAudience,
        "wrong_nonce" => TokenError::WrongNonce,
        "stale_sign_in" => TokenError::StaleSignIn,
        "wrong_claim" => TokenError::WrongClaim { what },
        _ => {
            return Err(Failure::new(
                Failure::REQUEST,
                "the engine refuses a token for no reason of that name",
            ));
        }
    };
    Ok(refusal(&refused))
}

/// What a refusal says of the time `name` names, where it is not accepted:
/// `is not valid yet` of `not_yet`.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where no time has that name.
pub fn timing(name: &str) -> Result<String, Failure> {
    timed(name).map(|timing| timing.to_string())
}

/// The time `name` names.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where no time has that name.
fn timed(name: &str) -> Result<Timing, Failure> {
    Timing::ALL
        .into_iter()
        .find(|timing| timing.name() == name)
        .ok_or_else(|| Failure::new(Failure::REQUEST, "no time of a token has that name"))
}

#[cfg(test)]
mod tests;
