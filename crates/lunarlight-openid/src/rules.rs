//! The rules an `OpenID` Connect ID token is checked against:
//! who may issue it, who it is for, when it holds, and what its claims have
//! to say.
//!
//! A CI run, a sign-in or a service presents one to say who it is, and it
//! proves that and nothing of the request it came with. Its signature is
//! checked before anything it says is believed, so a forged token is never
//! told apart from another by what it claims. Then the claims are held to
//! the rules in the order of the `OpenID` Connect Core 1.0 checks (3.1.3.7):
//! the issuer, the audience and the authorized party, the times, how long
//! ago the user signed in, the nonce, the access token and the code its
//! `at_hash` and `c_hash` name (3.2.2.9 and 3.3.2.10), and last the claims
//! the caller states patterns for. A token need carry neither hash, as Core
//! allows of one from the token endpoint, unless the caller asks for the
//! hash of what it names with [`Rules::require_hashes`].
//!
//! The token and its claims are credentials: [`IdToken`] shows neither, and
//! no refusal quotes a claim. A refusal names a claim only by the name the
//! caller gave it a pattern under.
//!
//! [`Rules::new`] holds a token to `OpenID` Connect Core's ID token, which
//! names whom it is about, `sub`, and when it was issued, `iat`.
//! [`Rules::jwt`] holds it to a bearer token of RFC 7519 that a service
//! presents, which needs neither; `iat` is still asked for once a lifetime
//! is stated, so that bound is never passed over.
//!
//! [`Rules::screen`] is for a caller that fetches keys or reads a store for
//! each token: it holds the token to its form, its algorithm, its issuer,
//! its audience and its times with no key, and says which keys check it, so
//! a token that cannot pass is refused before either is done. It tells
//! whoever presents a forged token which of those pass, and so it is asked
//! for and never done by [`Rules::check`]; it never asks the nonce, which
//! it would tell, nor how long ago the user signed in or the claims'
//! patterns, which are the caller's policy. [`Screened::check`] then checks
//! the whole token, its signature first, as [`Rules::check`] does.

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::{Clock, whole_second, whole_seconds};
use lunarlight_crypto::jws::{Compact, claimed_instant, claimed_whole};
use lunarlight_crypto::{Algorithm, Hash, JwkSet, Verifier};
use lunarlight_encoding::encode_base64url;
use lunarlight_json::strict::{Mark, unique_bounded};
use lunarlight_secret::{REDACTED, Secret};
use serde_json::{Map, Value};

use crate::refused::{Timing, TokenError};
use crate::{FEWEST_RSA_BITS, ID, MOST_TOKEN_BYTES, pattern, refused};

/// What a refusal of a token that is not in its form names.
const WHAT: &str = "id_token";
/// How far the issuer's clock and this one may differ, unless the caller
/// says otherwise: a minute.
pub const LEEWAY: Duration = Duration::from_secs(60);

/// Every algorithm an ID token is checked with: each signature JWS names
/// that `crypto` checks. RSASSA-PKCS1-v1_5 with SHA-256, the one every
/// issuer signs with, and with SHA-384 and SHA-512; RSASSA-PSS with each of
/// the three; ECDSA on P-256 with SHA-256 and on P-384 with SHA-384; and
/// Ed25519.
///
/// Every one is asymmetric. A token signed with a shared secret could have
/// been made by anyone the secret was shared with, and one signed with
/// `none` by anyone at all, so neither is here to be chosen.
pub const ALGORITHMS: [Algorithm; 9] = [
    Algorithm::RsaPkcs1Sha256,
    Algorithm::RsaPkcs1Sha384,
    Algorithm::RsaPkcs1Sha512,
    Algorithm::RsaPssSha256,
    Algorithm::RsaPssSha384,
    Algorithm::RsaPssSha512,
    Algorithm::EcdsaP256Sha256,
    Algorithm::EcdsaP384Sha384,
    Algorithm::Ed25519,
];

/// Which claims a token has to carry besides its issuer, its audience and
/// its expiry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Profile {
    /// An ID token of `OpenID` Connect Core: `sub` and `iat` as well.
    IdToken,
    /// A bearer token of RFC 7519: neither, unless a lifetime is stated.
    Jwt,
}

/// What an ID token has to say to be accepted.
///
/// It starts from one issuer and one audience, and takes each further rule
/// in a call of its own. What is not stated is not asked: a token without a
/// nonce is accepted where no nonce is stated.
#[derive(Debug, Clone)]
pub struct Rules {
    profile: Profile,
    issuers: Vec<String>,
    audiences: Vec<String>,
    party: Option<String>,
    nonce: Option<Secret<String>>,
    access_token: Option<Secret<String>>,
    code: Option<Secret<String>>,
    hashes_required: bool,
    algorithms: Vec<Algorithm>,
    leeway: Duration,
    max_age: Option<Duration>,
    lifetime: Option<Duration>,
    fewest_rsa_bits: usize,
    claims: BTreeMap<String, String>,
}

impl Rules {
    /// A token `issuer` issued for `audience`, signed with any of
    /// [`ALGORITHMS`], held to its times give or take a minute.
    ///
    /// The issuer is compared as it is written, so an issuer that writes
    /// itself two ways is given both, with [`Rules::with_issuer`].
    #[must_use]
    pub fn new(issuer: impl Into<String>, audience: impl Into<String>) -> Self {
        Self::of(Profile::IdToken, issuer.into(), audience.into())
    }

    /// A bearer token of RFC 7519 `issuer` issued for `audience`, held as
    /// [`Rules::new`] holds an ID token but that it need not name whom it
    /// is about, `sub`, nor when it was issued, `iat`: a service presents
    /// one for itself, and some issuers write neither.
    ///
    /// A `sub` it carries is text that is not empty, and an `iat` a time,
    /// as an ID token's are. Once [`Rules::lifetime`] is stated, `iat` is
    /// asked for, since a lifetime is counted from it.
    #[must_use]
    pub fn jwt(issuer: impl Into<String>, audience: impl Into<String>) -> Self {
        Self::of(Profile::Jwt, issuer.into(), audience.into())
    }

    /// The rules of `profile` for a token `issuer` issued for `audience`.
    fn of(profile: Profile, issuer: String, audience: String) -> Self {
        Self {
            profile,
            issuers: vec![issuer],
            audiences: vec![audience],
            party: None,
            nonce: None,
            access_token: None,
            code: None,
            hashes_required: false,
            algorithms: ALGORITHMS.to_vec(),
            leeway: LEEWAY,
            max_age: None,
            lifetime: None,
            fewest_rsa_bits: FEWEST_RSA_BITS,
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

    /// The access token issued with the ID token, which its `at_hash`
    /// names where it carries one (`OpenID` Connect Core 1.0, 3.1.3.8 and
    /// 3.2.2.9): the left half of the hash of the access token, in
    /// base64url, by the hash of the token's algorithm, and SHA-512 for
    /// Ed25519. A token that carries none is accepted, as one from the
    /// token endpoint may, unless [`Rules::require_hashes`] is stated; one
    /// that names another access token is [`TokenError::WrongClaim`] of
    /// `at_hash`. It is compared in time that says nothing of where the two
    /// differ.
    #[must_use]
    pub fn access_token(mut self, access_token: Secret<String>) -> Self {
        self.access_token = Some(access_token);
        self
    }

    /// The authorization code issued with the ID token, which its `c_hash`
    /// names where it carries one (`OpenID` Connect Core 1.0, 3.3.2.11), as
    /// [`Rules::access_token`] holds `at_hash`: a token that names another
    /// code is [`TokenError::WrongClaim`] of `c_hash`.
    #[must_use]
    pub fn code(mut self, code: Secret<String>) -> Self {
        self.code = Some(code);
        self
    }

    /// That a token carries the hash of what these rules name as issued
    /// with it: its `at_hash` where [`Rules::access_token`] is stated, and
    /// its `c_hash` where [`Rules::code`] is. Core asks for each of a token
    /// from the authorization endpoint (3.2.2.10 and 3.3.2.11), and a
    /// caller that knows its tokens come from there takes none that lacks
    /// one. A token without the hash of what is named is
    /// [`TokenError::WrongClaim`] of that hash; a hash of what is not named is
    /// still not asked.
    #[must_use]
    pub const fn require_hashes(mut self) -> Self {
        self.hashes_required = true;
        self
    }

    /// The algorithms a token may be signed with, of [`ALGORITHMS`]. Rules
    /// that name any other cannot be read, and let nothing through: every
    /// token is [`TokenError::Algorithm`], at [`Rules::check`] and
    /// [`Rules::screen`] alike, where its algorithm is asked.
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

    /// The fewest bits an RSA key may have to be checked with, where that
    /// is more than [`FEWEST_RSA_BITS`](crate::FEWEST_RSA_BITS), counted as
    /// the module counts them. It only rises: a number below the bits
    /// already asked for leaves them as they are, and nothing takes a key
    /// below the floor every implementation keeps. A key above that floor
    /// and below this one is [`TokenError::UnfitKey`].
    #[must_use]
    pub fn fewest_rsa_bits(mut self, bits: usize) -> Self {
        self.fewest_rsa_bits = self.fewest_rsa_bits.max(bits);
        self
    }

    /// The claim `name` has to match `pattern`: cut at each `/` into as
    /// many parts as the pattern, each part matching its own, where `*`
    /// stands for any run of characters and `?` for any one, and case
    /// counts. A pattern longer than `lunarlight_glob::BYTES` matches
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
    /// A token says who presented it, and nothing of what came with it. Its
    /// [`id`](IdToken::id) is `openid:` and the SHA-256 of what it signs, in
    /// hex, so that a caller that takes it once can refuse it a second time.
    ///
    /// The verifier takes RSA keys from
    /// [`FEWEST_RSA_BITS`](crate::FEWEST_RSA_BITS) up, as the module says.
    ///
    /// # Errors
    ///
    /// Why the token is refused, in the order the checks are made: its form,
    /// a critical member of its header, its algorithm, its key, its
    /// signature, and then what it says. A key the verifier refuses is
    /// [`TokenError::UnusableKey`].
    pub fn check(
        &self,
        verifier: &impl Verifier,
        token: &str,
        keys: &JwkSet,
        clock: &impl Clock,
    ) -> impl Future<Output = Result<IdToken, TokenError>> + Send {
        self.checked(verifier, token, keys, clock)
    }

    /// What [`Rules::check`] answers, as a future of a type nobody names,
    /// which `check` promises is `Send`.
    async fn checked(
        &self,
        verifier: &impl Verifier,
        token: &str,
        keys: &JwkSet,
        clock: &impl Clock,
    ) -> Result<IdToken, TokenError> {
        let (token, claims, algorithm) = self.read(token)?;
        token
            .verify_among(
                verifier,
                keys,
                algorithm,
                FEWEST_RSA_BITS,
                self.fewest_rsa_bits,
            )
            .await
            .map_err(|error| refused(error, WHAT))?;
        let until = self.believed(&claims, algorithm, clock.now())?;
        let issuer = claims
            .get("iss")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let subject = claims.get("sub").and_then(Value::as_str).map(str::to_owned);
        let digest = lunarlight_crypto::Digest::of(token.signing_input()).hex();
        Ok(IdToken {
            issuer,
            subject,
            claims,
            id: format!("{ID}:{digest}"),
            until,
        })
    }

    /// The token `token` held to these rules with no key: its form, a
    /// critical member of its header, its algorithm, its issuer, its
    /// audience and authorized party, and its times at the time `clock`
    /// tells. It answers which keys check it, for [`Screened::check`].
    ///
    /// Nothing here is proven: a token that passes the screen is checked
    /// whole, its signature first. What it is for is to refuse a token
    /// that cannot pass before keys are fetched or a store is read for it,
    /// and so it tells whoever presents a token which of these rules it
    /// passes, forged or not. It never asks the nonce, which it would tell,
    /// how long ago the user signed in, or the claims' patterns.
    ///
    /// # Errors
    ///
    /// Why the token is refused, in the order [`Rules::check`] asks the
    /// same: its form, a critical member, its algorithm, its issuer, its
    /// audience, and its times.
    pub fn screen<'a>(
        &'a self,
        token: &'a str,
        clock: &impl Clock,
    ) -> Result<Screened<'a>, TokenError> {
        let (read, claims, _) = self.read(token)?;
        self.issued_by(&claims)?;
        self.meant(&claims)?;
        self.timely(&claims, clock.now())?;
        Ok(Screened {
            rules: self,
            token,
            issuer: claims
                .get("iss")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            key_id: read.key_id().map(str::to_owned),
        })
    }

    /// The token read within its bound, its claims, which are a JSON
    /// object, and the algorithm its header names, of those accepted here.
    /// The algorithm is asked before a key is looked for, so no token can
    /// choose how it is checked.
    fn read<'t>(
        &self,
        token: &'t str,
    ) -> Result<(Compact<'t>, Map<String, Value>, Algorithm), TokenError> {
        let token =
            Compact::read_within(token, MOST_TOKEN_BYTES).map_err(|error| refused(error, WHAT))?;
        let Ok(Value::Object(claims)) = unique_bounded(token.payload(), Mark::Refused) else {
            return Err(TokenError::Malformed {
                what: WHAT.to_owned(),
            });
        };
        // Rules that name an algorithm no token is checked with, a shared
        // secret's above all, cannot be read: nothing they say is taken.
        if !self
            .algorithms
            .iter()
            .all(|algorithm| ALGORITHMS.contains(algorithm))
        {
            return Err(TokenError::Algorithm);
        }
        let algorithm = token
            .algorithm(&self.algorithms)
            .map_err(|error| refused(error, WHAT))?;
        Ok((token, claims, algorithm))
    }

    /// Whether one of the issuers named here issued the token.
    fn issued_by(&self, claims: &Map<String, Value>) -> Result<(), TokenError> {
        if claims
            .get("iss")
            .and_then(Value::as_str)
            .is_some_and(|issuer| self.issuers.iter().any(|ours| ours == issuer))
        {
            Ok(())
        } else {
            Err(TokenError::WrongIssuer)
        }
    }

    /// Whether what the token says is what these rules ask, and if so, when
    /// it stops being accepted.
    fn believed(
        &self,
        claims: &Map<String, Value>,
        algorithm: Algorithm,
        now: Timestamp,
    ) -> Result<Timestamp, TokenError> {
        self.issued_by(claims)?;
        // Every ID token names who it is about, and one that does not is
        // not one; a bearer token need not, and one that does names it as
        // an ID token does.
        let about = match claims.get("sub") {
            None => self.profile == Profile::Jwt,
            Some(subject) => subject.as_str().is_some_and(|subject| !subject.is_empty()),
        };
        if !about {
            return Err(TokenError::Malformed {
                what: WHAT.to_owned(),
            });
        }
        self.meant(claims)?;
        let until = self.timely(claims, now)?;
        if let Some(max_age) = self.max_age {
            let signed_in = claims.get("auth_time").and_then(claimed_instant);
            let latest = signed_in.map(|at| {
                at.saturating_add(whole_seconds(max_age))
                    .saturating_add(whole_seconds(self.leeway))
            });
            if latest.is_none_or(|latest| whole_second(now) > latest) {
                return Err(TokenError::StaleSignIn);
            }
        }
        if let Some(nonce) = &self.nonce {
            // A nonce read through the `Secrets` port carries its name, and
            // two secrets are equal only where their names are: the values
            // alone are compared, each as a secret with no name.
            let held: Secret<String> = Secret::new(nonce.expose().clone());
            let presented = claims
                .get("nonce")
                .and_then(Value::as_str)
                .map(|nonce| Secret::new(nonce.to_owned()));
            if presented.as_ref() != Some(&held) {
                return Err(TokenError::WrongNonce);
            }
        }
        for (name, issued) in [("at_hash", &self.access_token), ("c_hash", &self.code)] {
            let Some(issued) = issued else {
                continue;
            };
            let carried = claims.get(name);
            if carried.is_none() && !self.hashes_required {
                continue;
            }
            let named = carried
                .and_then(Value::as_str)
                .map(|carried| Secret::new(carried.to_owned()));
            if named != Some(half_hash(algorithm, issued)) {
                return Err(TokenError::WrongClaim {
                    what: name.to_owned(),
                });
            }
        }
        match self.claims.iter().find(|(name, wanted)| {
            !claim(claims, name).is_some_and(|claim| pattern::matches(wanted, &claim))
        }) {
            Some((name, _)) => Err(TokenError::WrongClaim { what: name.clone() }),
            None => Ok(until),
        }
    }

    /// Whether the token is meant for an audience accepted here, and for no
    /// other, and issued to the party that is wanted.
    fn meant(&self, claims: &Map<String, Value>) -> Result<(), TokenError> {
        let named: Vec<&str> = match claims.get("aud") {
            Some(Value::String(one)) => vec![one],
            Some(Value::Array(several)) => several
                .iter()
                .map(Value::as_str)
                .collect::<Option<_>>()
                .ok_or(TokenError::WrongAudience)?,
            _ => return Err(TokenError::WrongAudience),
        };
        let accepted = |audience: &str| self.audiences.iter().any(|ours| ours == audience);
        if named.is_empty() || !named.iter().all(|audience| accepted(audience)) {
            return Err(TokenError::WrongAudience);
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
            Err(TokenError::WrongAudience)
        }
    }

    /// When the token stops being accepted, where it is valid `now`, give
    /// or take the leeway: it says each time it has to as a time, its
    /// `exp` is still ahead, any `nbf` and its `iat` are not, it expires
    /// after it was issued, and it lives no longer than it may. Each is
    /// asked in that order, and the first that fails is the timing.
    fn timely(&self, claims: &Map<String, Value>, now: Timestamp) -> Result<Timestamp, TokenError> {
        let outside = |timing| TokenError::OutsideTolerance { timing };
        let leeway = whole_seconds(self.leeway);
        let now = whole_second(now);
        let expires = time(claims.get("exp"), Timing::NoExpiry).map_err(outside)?;
        let issued = match claims.get("iat") {
            None if self.profile == Profile::Jwt && self.lifetime.is_none() => None,
            claim => Some(time(claim, Timing::NoIssue).map_err(outside)?),
        };
        let valid = claims
            .get("nbf")
            .map(|valid| claimed_instant(valid).ok_or(outside(Timing::NotWhole)))
            .transpose()?;
        let until = expires.saturating_add(leeway);
        let latest = now.saturating_add(leeway);
        let timing = if now >= until {
            Some(Timing::Expired)
        } else if valid.is_some_and(|valid| valid > latest) {
            Some(Timing::NotYet)
        } else if issued.is_some_and(|issued| issued > latest) {
            Some(Timing::IssuedAhead)
        } else if issued.is_some_and(|issued| expires < issued) {
            Some(Timing::Backward)
        } else if issued.zip(self.lifetime).is_some_and(|(issued, lifetime)| {
            expires.saturating_sub(issued) > whole_seconds(lifetime)
        }) {
            Some(Timing::TooLong)
        } else {
            None
        };
        if let Some(timing) = timing {
            return Err(outside(timing));
        }
        // Past the last instant there is, it is accepted for as long as there
        // is time.
        Ok(Timestamp::from_second(until).unwrap_or(Timestamp::MAX))
    }
}

/// A token that passed [`Rules::screen`], with no key: which keys check it,
/// and the check of the whole token.
///
/// The token is a credential: it shows the issuer and the key it names, and
/// nothing else.
#[derive(Clone)]
pub struct Screened<'a> {
    rules: &'a Rules,
    token: &'a str,
    issuer: String,
    key_id: Option<String>,
}

impl Screened<'_> {
    /// Who issued it, as the rules name it: whose keys check it.
    #[must_use]
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// The key its header names, its `kid`, where it names one: with none,
    /// it is checked by the only key of the issuer's set.
    #[must_use]
    pub fn key_id(&self) -> Option<&str> {
        self.key_id.as_deref()
    }

    /// The token checked whole, as [`Rules::check`] checks it: its
    /// signature first, and then everything it says, the screen's rules
    /// again among them, at the time `clock` tells then.
    ///
    /// # Errors
    ///
    /// As [`Rules::check`].
    pub fn check(
        &self,
        verifier: &impl Verifier,
        keys: &JwkSet,
        clock: &impl Clock,
    ) -> impl Future<Output = Result<IdToken, TokenError>> + Send {
        self.rules.check(verifier, self.token, keys, clock)
    }
}

impl fmt::Debug for Screened<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Screened")
            .field("issuer", &self.issuer)
            .field("key_id", &self.key_id)
            .field("token", &format_args!("{REDACTED}"))
            .finish_non_exhaustive()
    }
}

/// An ID token that was checked, and what it says.
///
/// Its claims are credentials, and personal ones: it shows its issuer, and
/// nothing it says of whom.
#[derive(Clone)]
pub struct IdToken {
    issuer: String,
    subject: Option<String>,
    claims: Map<String, Value>,
    id: String,
    until: Timestamp,
}

impl IdToken {
    /// Who issued it, as the rules name it.
    #[must_use]
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// Whom it is about: its `sub`, unique within its issuer. An ID token
    /// always names one; a bearer token of [`Rules::jwt`] may not.
    #[must_use]
    pub fn subject(&self) -> Option<&str> {
        self.subject.as_deref()
    }

    /// Its claim `name`, as text the way a pattern reads it: a string as it
    /// is, a whole number in decimal, and `true` or `false`. Nothing where
    /// it carries none, or one of any other value.
    #[must_use]
    pub fn claim(&self, name: &str) -> Option<String> {
        claim(&self.claims, name)
    }

    /// Which token it is: `openid:` and the SHA-256 of what it signs, in
    /// hex. A token is presented again and again until it expires, so a
    /// caller that takes one once keeps this until [`until`](Self::until)
    /// and refuses it a second time.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The instant it stops being accepted: its `exp` with the leeway, from
    /// which a check refuses it as expired.
    #[must_use]
    pub const fn until(&self) -> Timestamp {
        self.until
    }
}

impl fmt::Debug for IdToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IdToken")
            .field("issuer", &self.issuer)
            .field("subject", &format_args!("{REDACTED}"))
            .field("claims", &format_args!("{REDACTED}"))
            .field("id", &self.id)
            .field("until", &self.until)
            .finish()
    }
}

/// The left half of the hash of `issued`, in base64url without padding, as
/// a token signed under `algorithm` names it in `at_hash` or `c_hash`: by
/// the hash of the algorithm, and SHA-512 for Ed25519, whose signature
/// hashes with it (the `OpenID` Connect Token Hash Algorithm Implementer's
/// Guide). It is a secret: it names what it was made from.
fn half_hash(algorithm: Algorithm, issued: &Secret<String>) -> Secret<String> {
    let hash = match algorithm {
        Algorithm::RsaPkcs1Sha384 | Algorithm::RsaPssSha384 | Algorithm::EcdsaP384Sha384 => {
            Hash::Sha384
        }
        Algorithm::RsaPkcs1Sha512 | Algorithm::RsaPssSha512 | Algorithm::Ed25519 => Hash::Sha512,
        _ => Hash::Sha256,
    };
    let hash = hash.digest(issued.expose().as_bytes());
    let half = hash.get(..hash.len() / 2).unwrap_or_default();
    Secret::new(encode_base64url(half))
}

/// The time `claim` says, as [`claimed_instant`] reads it: `missing` where
/// it is not there, and [`Timing::NotWhole`] where it is and is no time.
fn time(claim: Option<&Value>, missing: Timing) -> Result<i64, Timing> {
    claimed_instant(claim.ok_or(missing)?).ok_or(Timing::NotWhole)
}

/// The claim `name` of `claims`, as text the way a pattern reads it.
fn claim(claims: &Map<String, Value>, name: &str) -> Option<String> {
    match claims.get(name)? {
        Value::String(text) => Some(text.clone()),
        Value::Bool(flag) => Some(flag.to_string()),
        number => claimed_whole(number).map(|number| number.to_string()),
    }
}

#[cfg(test)]
mod tests;
