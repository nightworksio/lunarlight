//! An `OpenID` Connect ID token, checked against the rules a caller states:
//! who may issue it, who it is for, when it holds, and what its claims have
//! to say.
//!
//! A CI run, a sign-in or a service presents one to say who it is, and it
//! proves that and nothing of the request it came with. Its signature is
//! checked before anything it says is believed, so a forged token is never
//! told apart from another by what it claims. Then the claims are held to
//! the rules in the order of the `OpenID` Connect Core 1.0 checks (3.1.3.7):
//! the issuer, the audience and the authorized party, the times, how long
//! ago the user signed in, the nonce, and last the claims the caller
//! states patterns for.
//!
//! The token and its claims are credentials: [`IdToken`] shows neither, and
//! no refusal quotes a claim. A refusal names a claim only by the name the
//! caller gave it a pattern under.

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_crypto::Verifier;
use lunarlight_secret::{REDACTED, Secret};
use serde_json::{Map, Value};
use sha2::{Digest as _, Sha256};

use super::{Jwks, MOST, pattern, whole};
use crate::check::signed_by;
use crate::refused::Refused;
use crate::seen::Seen;
use crate::verified::{ProofKind, Verified};

/// What a refusal of a token that is not in its form names.
const WHAT: &str = "id_token";
/// What the id of a checked token starts with.
const SCHEME: &str = "openid";
/// How far the issuer's clock and this one may differ, unless the caller
/// says otherwise.
const LEEWAY: Duration = Duration::from_secs(60);

/// An algorithm an ID token may be signed with.
///
/// Every one is asymmetric. A token signed with a shared secret could have
/// been made by anyone the secret was shared with, and one signed with
/// `none` by anyone at all, so neither is here to be chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Algorithm {
    /// RSASSA-PKCS1-v1_5 with SHA-256, the one every issuer signs with.
    Rs256,
    /// Ed25519.
    EdDsa,
}

impl Algorithm {
    /// Every algorithm a token is checked with.
    pub const ALL: [Self; 2] = [Self::Rs256, Self::EdDsa];

    /// Its name, as a token's header and a key write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rs256 => "RS256",
            Self::EdDsa => "EdDSA",
        }
    }

    /// The algorithm `name` names, of those a token is checked with.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|algorithm| algorithm.name() == name)
    }

    /// The type of key it is checked with, and that key's curve where the
    /// type has several.
    pub(super) const fn key(self) -> (&'static str, Option<&'static str>) {
        match self {
            Self::Rs256 => ("RSA", None),
            Self::EdDsa => ("OKP", Some("Ed25519")),
        }
    }

    /// The algorithm a signature under it is checked as.
    pub(super) const fn checked(self) -> lunarlight_crypto::Algorithm {
        match self {
            Self::Rs256 => lunarlight_crypto::Algorithm::RsaPkcs1Sha256,
            Self::EdDsa => lunarlight_crypto::Algorithm::Ed25519,
        }
    }
}

/// What an ID token has to say to be accepted.
///
/// It starts from one issuer and one audience, and takes each further rule
/// in a call of its own. What is not stated is not asked: a token without a
/// nonce is accepted where no nonce is stated.
#[derive(Debug, Clone)]
pub struct Rules {
    issuers: Vec<String>,
    audiences: Vec<String>,
    party: Option<String>,
    nonce: Option<Secret<String>>,
    algorithms: Vec<Algorithm>,
    leeway: Duration,
    max_age: Option<Duration>,
    lifetime: Option<Duration>,
    claims: BTreeMap<String, String>,
}

impl Rules {
    /// A token `issuer` issued for `audience`, signed with any of
    /// [`Algorithm::ALL`], held to its times give or take a minute.
    ///
    /// The issuer is compared as it is written, so an issuer that writes
    /// itself two ways is given both, with [`Rules::with_issuer`].
    #[must_use]
    pub fn new(issuer: impl Into<String>, audience: impl Into<String>) -> Self {
        Self {
            issuers: vec![issuer.into()],
            audiences: vec![audience.into()],
            party: None,
            nonce: None,
            algorithms: Algorithm::ALL.to_vec(),
            leeway: LEEWAY,
            max_age: None,
            lifetime: None,
            claims: BTreeMap::new(),
        }
    }

    /// Another name the issuer is known by.
    #[must_use]
    pub fn with_issuer(mut self, issuer: impl Into<String>) -> Self {
        self.issuers.push(issuer.into());
        self
    }

    /// Another audience a token may be for.
    ///
    /// A token for several audiences is accepted only where every one of
    /// them is accepted here, and it names the party it was issued to.
    #[must_use]
    pub fn with_audience(mut self, audience: impl Into<String>) -> Self {
        self.audiences.push(audience.into());
        self
    }

    /// The party the token has to be issued to, its `azp`: the client that
    /// asked for it, where that is not one of the audiences.
    ///
    /// Without it, a token that names a party is accepted where the party
    /// is one of the audiences.
    #[must_use]
    pub fn party(mut self, party: impl Into<String>) -> Self {
        self.party = Some(party.into());
        self
    }

    /// The nonce the sign-in was started with, which the token has to carry.
    /// It is compared in time that says nothing of where the two differ.
    #[must_use]
    pub fn nonce(mut self, nonce: Secret<String>) -> Self {
        self.nonce = Some(nonce);
        self
    }

    /// The algorithms a token may be signed with, of [`Algorithm::ALL`].
    #[must_use]
    pub fn algorithms(mut self, algorithms: &[Algorithm]) -> Self {
        self.algorithms = algorithms.to_vec();
        self
    }

    /// How far the issuer's clock and this one may differ, in whole
    /// seconds.
    #[must_use]
    pub const fn leeway(mut self, leeway: Duration) -> Self {
        self.leeway = leeway;
        self
    }

    /// How long ago the user may have signed in, by the token's
    /// `auth_time`. A token without one is refused once this is stated.
    #[must_use]
    pub const fn max_age(mut self, max_age: Duration) -> Self {
        self.max_age = Some(max_age);
        self
    }

    /// The longest a token may be valid for, from its `iat` to its `exp`.
    /// An issuer that is broken into can sign a token that never expires,
    /// and this bounds what one stolen token is worth.
    #[must_use]
    pub const fn lifetime(mut self, lifetime: Duration) -> Self {
        self.lifetime = Some(lifetime);
        self
    }

    /// The claim `name` has to match `pattern`: cut at each `/` into as
    /// many parts as the pattern, each part matching its own, where `*`
    /// stands for any run of characters and `?` for any one, and case
    /// counts. A pattern longer than `lunarlight_glob::MOST_BYTES` matches
    /// no claim.
    ///
    /// A claim is matched as text: a string as it is, a whole number in
    /// decimal, and `true` or `false`. A claim of any other value, or none,
    /// matches no pattern.
    #[must_use]
    pub fn claim(mut self, name: impl Into<String>, pattern: impl Into<String>) -> Self {
        self.claims.insert(name.into(), pattern.into());
        self
    }

    /// The ID token `token`, where one of `keys` signed it, as `verifier`
    /// checks the signature, and it says what these rules ask, at the time
    /// `clock` tells once the signature holds.
    ///
    /// The proof is [`ProofKind::Presented`]: a token says who presented it, and
    /// nothing of what came with it. Its id is `openid:` and the SHA-256 of
    /// what it signs, in hex, so that [`IdToken::once`] can refuse it a
    /// second time.
    ///
    /// The verifier takes RSA keys from
    /// [`FEWEST_RSA_BITS`](super::FEWEST_RSA_BITS) up, as the module says.
    ///
    /// # Errors
    ///
    /// Why the token is refused, in the order the checks are made: its form,
    /// its algorithm, its key, its signature, and then what it says. A key
    /// the verifier refuses is [`Refused::UnusableKey`].
    pub fn check(
        &self,
        verifier: &impl Verifier,
        token: &str,
        keys: &Jwks,
        clock: &impl Clock,
    ) -> impl Future<Output = Result<IdToken, Refused>> + Send {
        self.checked(verifier, token, keys, clock)
    }

    /// What [`Rules::check`] answers, as a future of a type nobody names,
    /// which `check` promises is `Send`.
    async fn checked(
        &self,
        verifier: &impl Verifier,
        token: &str,
        keys: &Jwks,
        clock: &impl Clock,
    ) -> Result<IdToken, Refused> {
        let malformed = || Refused::Malformed {
            what: WHAT.to_owned(),
        };
        if token.len() > MOST {
            return Err(malformed());
        }
        let (signed, signature) = token.rsplit_once('.').ok_or_else(malformed)?;
        let (head, body) = signed.split_once('.').ok_or_else(malformed)?;
        if body.contains('.') {
            return Err(malformed());
        }
        let object = |part: &str| match URL_SAFE_NO_PAD
            .decode(part)
            .ok()
            .and_then(|json| serde_json::from_slice::<Value>(&json).ok())
        {
            Some(Value::Object(object)) => Ok(object),
            _ => Err(malformed()),
        };
        let (head, claims) = (object(head)?, object(body)?);
        // Before the key is looked for, so no token can choose how it is
        // checked.
        let algorithm = text(&head, "alg")
            .and_then(Algorithm::named)
            .filter(|algorithm| self.algorithms.contains(algorithm) && !head.contains_key("crit"))
            .ok_or(Refused::Algorithm)?;
        let key = keys.typed(text(&head, "kid"), algorithm)?;
        let key = match algorithm {
            Algorithm::Rs256 => super::rsa(key)?,
            Algorithm::EdDsa => super::ed25519(key)?,
        };
        let signature = URL_SAFE_NO_PAD.decode(signature).map_err(|_| malformed())?;
        if !signed_by(
            verifier,
            algorithm.checked(),
            &key,
            signed.as_bytes(),
            &signature,
        )
        .await?
        {
            return Err(Refused::WrongSignature);
        }
        let until = self.believed(&claims, clock.now())?;
        let issuer = text(&claims, "iss").unwrap_or_default().to_owned();
        let subject = text(&claims, "sub").unwrap_or_default().to_owned();
        let digest = base16ct::lower::encode_string(&Sha256::digest(signed));
        Ok(IdToken {
            issuer,
            subject,
            claims,
            verified: Verified {
                proof: ProofKind::Presented,
                id: Some(format!("{SCHEME}:{digest}")),
                until: Some(until),
            },
        })
    }

    /// Whether what the token says is what these rules ask, and if so, when
    /// it stops being accepted.
    fn believed(&self, claims: &Map<String, Value>, now: Timestamp) -> Result<Timestamp, Refused> {
        if !text(claims, "iss").is_some_and(|issuer| self.issuers.iter().any(|ours| ours == issuer))
        {
            return Err(Refused::WrongIssuer);
        }
        // Every ID token names who it is about, and one that does not is
        // not one.
        if text(claims, "sub").is_none_or(str::is_empty) {
            return Err(Refused::Malformed {
                what: WHAT.to_owned(),
            });
        }
        self.meant(claims)?;
        let until = self.timely(claims, now)?;
        if let Some(max_age) = self.max_age {
            let signed_in = claims.get("auth_time").and_then(whole);
            let latest = signed_in.map(|at| {
                at.saturating_add(seconds(max_age))
                    .saturating_add(seconds(self.leeway))
            });
            if latest.is_none_or(|latest| now.as_second() > latest) {
                return Err(Refused::StaleSignIn);
            }
        }
        if let Some(nonce) = &self.nonce {
            let presented = text(claims, "nonce").map(|nonce| Secret::new(nonce.to_owned()));
            if presented.as_ref() != Some(nonce) {
                return Err(Refused::WrongNonce);
            }
        }
        match self.claims.iter().find(|(name, wanted)| {
            !claim(claims, name).is_some_and(|claim| pattern::matches(wanted, &claim))
        }) {
            Some((name, _)) => Err(Refused::WrongClaim { what: name.clone() }),
            None => Ok(until),
        }
    }

    /// Whether the token is meant for an audience accepted here, and for no
    /// other, and issued to the party that is wanted.
    fn meant(&self, claims: &Map<String, Value>) -> Result<(), Refused> {
        let named: Vec<&str> = match claims.get("aud") {
            Some(Value::String(one)) => vec![one],
            Some(Value::Array(several)) => several
                .iter()
                .map(Value::as_str)
                .collect::<Option<_>>()
                .ok_or(Refused::WrongAudience)?,
            _ => return Err(Refused::WrongAudience),
        };
        let accepted = |audience: &str| self.audiences.iter().any(|ours| ours == audience);
        if named.is_empty() || !named.iter().all(|audience| accepted(audience)) {
            return Err(Refused::WrongAudience);
        }
        // A token for several audiences says which of them asked for it, and
        // a party that is wanted has to be the one that did.
        let issued_to = match (claims.get("azp"), &self.party) {
            (None, None) => named.len() == 1,
            (Some(Value::String(party)), Some(wanted)) => party == wanted,
            (Some(Value::String(party)), None) => accepted(party),
            _ => false,
        };
        if issued_to {
            Ok(())
        } else {
            Err(Refused::WrongAudience)
        }
    }

    /// When the token stops being accepted, where it is valid `now`, give
    /// or take the leeway: its `exp` is still ahead, its `iat` and any `nbf`
    /// are not, it expires after it was issued, and it lives no longer than
    /// it may.
    fn timely(&self, claims: &Map<String, Value>, now: Timestamp) -> Result<Timestamp, Refused> {
        let outside = || Refused::OutsideTolerance;
        let leeway = seconds(self.leeway);
        let now = now.as_second();
        let expires = claims.get("exp").and_then(whole).ok_or_else(outside)?;
        let issued = claims.get("iat").and_then(whole).ok_or_else(outside)?;
        let early = claims.get("nbf").is_some_and(|valid| {
            whole(valid).is_none_or(|valid| valid > now.saturating_add(leeway))
        });
        let until = expires.saturating_add(leeway);
        if now >= until
            || early
            || issued > now.saturating_add(leeway)
            || expires < issued
            || self
                .lifetime
                .is_some_and(|lifetime| expires.saturating_sub(issued) > seconds(lifetime))
        {
            return Err(outside());
        }
        // Past the last instant there is, it is accepted for as long as there
        // is time.
        Ok(Timestamp::from_second(until).unwrap_or(Timestamp::MAX))
    }
}

/// An ID token that was checked, and what it says.
///
/// Its claims are credentials, and personal ones: it shows its issuer, and
/// nothing it says of whom.
#[derive(Clone)]
pub struct IdToken {
    issuer: String,
    subject: String,
    claims: Map<String, Value>,
    verified: Verified,
}

impl IdToken {
    /// Who issued it, as the rules name it.
    #[must_use]
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// Whom it is about: its `sub`, unique within its issuer.
    #[must_use]
    pub fn subject(&self) -> &str {
        &self.subject
    }

    /// Its claim `name`, as text the way a pattern reads it: a string as it
    /// is, a whole number in decimal, and `true` or `false`. Nothing where
    /// it carries none, or one of any other value.
    #[must_use]
    pub fn claim(&self, name: &str) -> Option<String> {
        claim(&self.claims, name)
    }

    /// What was proven: that the token was presented, which token it is,
    /// and until when it is accepted.
    #[must_use]
    pub const fn verified(&self) -> &Verified {
        &self.verified
    }

    /// The token, unless `seen` was told of it before: a token that is
    /// taken once is remembered until it stops being accepted, and never
    /// for less long than `until`.
    ///
    /// # Errors
    ///
    /// Where it was taken before, or the store does not answer.
    pub async fn once(self, seen: &impl Seen, until: Timestamp) -> Result<Self, Refused> {
        let verified = self.verified.once(seen, until).await?;
        Ok(Self { verified, ..self })
    }
}

impl fmt::Debug for IdToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IdToken")
            .field("issuer", &self.issuer)
            .field("subject", &format_args!("{REDACTED}"))
            .field("claims", &format_args!("{REDACTED}"))
            .field("verified", &self.verified)
            .finish()
    }
}

/// The claim `name` of `claims`, as text the way a pattern reads it.
fn claim(claims: &Map<String, Value>, name: &str) -> Option<String> {
    match claims.get(name)? {
        Value::String(text) => Some(text.clone()),
        Value::Bool(flag) => Some(flag.to_string()),
        number => whole(number).map(|number| number.to_string()),
    }
}

/// The text `name` holds in `object`.
fn text<'v>(object: &'v Map<String, Value>, name: &str) -> Option<&'v str> {
    object.get(name).and_then(Value::as_str)
}

/// The whole seconds of `duration`, as far as a time can be counted.
fn seconds(duration: Duration) -> i64 {
    i64::try_from(duration.as_secs()).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests;
