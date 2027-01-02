//! What an ID token of `OpenID` Connect is held to by the party that asked
//! for it, and a token screened with no key.

use std::collections::BTreeMap;
use std::time::Duration;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_crypto::{Algorithm, JwkSet};
use lunarlight_openid::ALGORITHMS;
use lunarlight_secret::Secret;

use super::{At, IdToken, at_once, dumped, refusal, verifier};
use crate::{failure, time};

/// What a token is called where it is refused as malformed.
const WHAT: &str = "id_token";

/// What an ID token is held to, as the crate's rules hold it.
#[php_class]
#[php(name = "Lunarlight\\OpenId\\Rules")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Rules {
    /// Every rule, and what was issued with the token, each held as a
    /// secret.
    rules: lunarlight_openid::Rules,
    /// Which of the nonce, the access token and the code the rules hold,
    /// which a dump names.
    issued: [bool; 3],
}

/// Where each of what was issued with a token is in `Rules::issued`,
/// by the name a dump shows it under.
const ISSUED: [&str; 3] = ["nonce", "accessToken", "code"];

#[php_impl]
impl Rules {
    /// The rules, as every language's `Rules` holds them: a token of one of
    /// `issuers`, for `audiences`, signed with one of `algorithms`, and each
    /// of `claims` a pattern by the name of the claim it holds. `within`
    /// holds what else it is held within, each where there is one: the
    /// durations, in seconds, `leeway`, `maxAge` and `lifetime`;
    /// `fewestRsaBits`, which raises the fewest bits an RSA key is taken
    /// with; and `profile`, `id_token` where it is left out, or `jwt`, a
    /// bearer token that need name no `sub` or `iat`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where no issuer or no audience is given, where an
    /// algorithm is not one a token is signed with, where a duration or the
    /// bits are below zero, and where the profile is neither; a `TypeError`
    /// where a duration or the bits are no whole number, or a pattern or
    /// the profile no text.
    #[php(sensitive(nonce, claims))]
    pub fn __construct(
        issuers: Vec<String>,
        audiences: Vec<String>,
        party: Option<String>,
        nonce: Option<String>,
        algorithms: Vec<String>,
        within: &ZendHashTable,
        claims: &ZendHashTable,
    ) -> Result<Self, PhpException> {
        let mut issuers = issuers.into_iter();
        let mut audiences = audiences.into_iter();
        let (Some(issuer), Some(audience)) = (issuers.next(), audiences.next()) else {
            return Err(failure::value_error(
                "an ID token is held to one issuer and one audience at least",
            ));
        };
        let signed: Option<Vec<Algorithm>> = algorithms
            .into_iter()
            .map(|name| Algorithm::from_jws(&name).filter(|named| ALGORITHMS.contains(named)))
            .collect();
        let signed = signed.ok_or_else(|| {
            failure::value_error(
                "a token is signed with RS256, RS384, RS512, PS256, PS384, PS512, ES256, ES384 or EdDSA",
            )
        })?;
        let leeway = whole(within, "leeway", DURATION)?;
        let max_age = whole(within, "maxAge", DURATION)?;
        let lifetime = whole(within, "lifetime", DURATION)?;
        let bits = whole(within, "fewestRsaBits", BITS)?;
        let jwt = match within.get("profile").filter(|profile| !profile.is_null()) {
            None => false,
            Some(profile) => {
                let profile = profile
                    .str()
                    .ok_or_else(|| failure::type_error("a profile is a text"))?;
                if !PROFILES.contains(&profile) {
                    return Err(failure::value_error(
                        "a token is held to the profile id_token or jwt",
                    ));
                }
                profile == JWT
            }
        };
        // The claims are held to their patterns in the order of their names,
        // as every language holds them.
        let mut held = BTreeMap::new();
        for (name, pattern) in claims {
            let pattern = pattern.str().ok_or_else(|| {
                failure::type_error("a claim is held to a pattern that is a text")
            })?;
            held.insert(name.to_string(), pattern.to_owned());
        }
        let mut rules = if jwt {
            lunarlight_openid::Rules::jwt(issuer, audience)
        } else {
            lunarlight_openid::Rules::new(issuer, audience)
        };
        rules = issuers.fold(rules, lunarlight_openid::Rules::with_issuer);
        rules = audiences.fold(rules, lunarlight_openid::Rules::with_audience);
        if let Some(party) = party {
            rules = rules.party(party);
        }
        let beside = [nonce.is_some(), false, false];
        if let Some(nonce) = nonce {
            rules = rules.nonce(Secret::new(nonce));
        }
        rules = rules.algorithms(&signed);
        if let Some(leeway) = leeway {
            rules = rules.leeway(Duration::from_secs(leeway));
        }
        if let Some(max_age) = max_age {
            rules = rules.max_age(Duration::from_secs(max_age));
        }
        if let Some(lifetime) = lifetime {
            rules = rules.lifetime(Duration::from_secs(lifetime));
        }
        if let Some(bits) = bits {
            // Every language reads the floor as a whole number to 2^53 - 1,
            // and a machine of 32 bits counts to 2^32 - 1: a floor past that
            // is past every key there is, as the floor it is read as.
            rules = rules.fewest_rsa_bits(usize::try_from(bits).unwrap_or(usize::MAX));
        }
        rules = held
            .into_iter()
            .fold(rules, |rules, (name, pattern)| rules.claim(name, pattern));
        Ok(Self {
            rules,
            issued: beside,
        })
    }

    /// These rules, and the access token issued with the token, which its
    /// `at_hash` has to name where it carries one.
    #[php(sensitive(token))]
    pub fn with_access_token(&self, token: &str) -> Self {
        let [nonce, _, code] = self.issued;
        Self {
            rules: self.rules.clone().access_token(Secret::new(token)),
            issued: [nonce, true, code],
        }
    }

    /// These rules, and the authorization code issued with the token, which
    /// its `c_hash` has to name where it carries one.
    #[php(sensitive(code))]
    pub fn with_code(&self, code: &str) -> Self {
        let [nonce, access_token, _] = self.issued;
        Self {
            rules: self.rules.clone().code(Secret::new(code)),
            issued: [nonce, access_token, true],
        }
    }

    /// These rules, and that the token carries the hash of what they name
    /// as issued with it: its `at_hash` where an access token is given, and
    /// its `c_hash` where a code is. A token that lacks one is refused as
    /// `wrong_claim` of it.
    pub fn with_required_hashes(&self) -> Self {
        Self {
            rules: self.rules.clone().require_hashes(),
            issued: self.issued,
        }
    }

    /// What `token` says, where it is signed by one of the keys of `jwks`,
    /// the issuer's set as it publishes it, and keeps to the rules at the
    /// time `clock`, a `Lunarlight\Clock\Clock` or a PSR-20
    /// `ClockInterface`, tells: PHP's own, where it is left out. The clock is
    /// asked once, before the token is read.
    ///
    /// The set is read as `crypto` reads one: a member it cannot read is
    /// passed over, and the others are found.
    ///
    /// # Errors
    ///
    /// A `Refused`, of why the token is refused, `unusable_key` where the
    /// set is not a JSON object with a list of `keys`; a `TypeError` where
    /// `clock` is neither or its `now()` answers no date; and what its
    /// `now()` throws, as it is.
    #[php(sensitive(token, jwks))]
    pub fn check(
        &self,
        token: BinarySlice<u8>,
        jwks: BinarySlice<u8>,
        clock: Option<&Zval>,
    ) -> Result<IdToken, PhpException> {
        let at = At(time::told(clock)?);
        let token = text(token)?;
        let keys = JwkSet::read(jwks.into())
            .map_err(|_| refusal(lunarlight_openid::TokenError::UnusableKey))?;
        let crypto = verifier();
        let checked = self.rules.check(&crypto, token, &keys, &at);
        at_once(checked, refusal).map(IdToken)
    }

    /// `token` held to the rules with no key at the time `clock` tells, as
    /// `check` asks it: its form, a critical member of its header, its
    /// algorithm, its issuer, its audience and authorized party, and its
    /// times. It answers which keys check it, and `check` then checks the
    /// whole token, its signature first.
    ///
    /// Nothing is proven by it. It refuses a token that cannot pass before
    /// keys are fetched for it, and so tells whoever presents a token which
    /// of these rules it passes, forged or not. It never asks the nonce,
    /// how long ago the user signed in, or the claims' patterns.
    ///
    /// # Errors
    ///
    /// A `Refused`, of why the token is refused, in the order
    /// `check` asks the same, and what `check` throws of `clock`.
    #[php(sensitive(token))]
    pub fn screen(
        &self,
        token: BinarySlice<u8>,
        clock: Option<&Zval>,
    ) -> Result<Screened, PhpException> {
        let at = At(time::told(clock)?);
        let screened = self.rules.screen(text(token)?, &at).map_err(refusal)?;
        Ok(Screened {
            issuer: screened.issuer().to_owned(),
            key_id: screened.key_id().map(str::to_owned),
        })
    }

    /// What a dump shows of it: the redaction of its rules, which hold the
    /// claims a token must carry, and of each of the nonce, the access
    /// token and the code that was issued with the token.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let held: Vec<&str> = std::iter::once("rules")
            .chain(
                ISSUED
                    .iter()
                    .zip(self.issued)
                    .filter(|(_, held)| *held)
                    .map(|(name, _)| *name),
            )
            .collect();
        dumped(&[], &held)
    }
}

/// The profiles a token is held to, as the crate names them.
const PROFILES: [&str; 2] = ["id_token", JWT];

/// The profile of a bearer token that need name no `sub` or `iat`.
const JWT: &str = "jwt";

/// `token`, which is lent to the crate where it is and copied nowhere.
///
/// # Errors
///
/// A `Refused` where it is not UTF-8, as no token is: a token is base64url
/// and two dots, so one that is not is refused as the crate refuses any
/// other that is not in its form.
fn text(token: BinarySlice<'_, u8>) -> Result<&str, PhpException> {
    let token: &[u8] = token.into();
    std::str::from_utf8(token).map_err(|_| {
        refusal(lunarlight_openid::TokenError::Malformed {
            what: WHAT.to_owned(),
        })
    })
}

/// A token that passed the screen: which keys check it. Nothing is proven
/// by it.
#[php_class]
#[php(name = "Lunarlight\\OpenId\\Screened")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Screened {
    issuer: String,
    key_id: Option<String>,
}

#[php_impl]
impl Screened {
    /// Who issued it, as the rules name it: whose keys check it.
    #[php(getter)]
    pub fn get_issuer(&self) -> String {
        self.issuer.clone()
    }

    /// The key its header names, its `kid`, or nothing: the only key of the
    /// issuer's set.
    #[php(getter)]
    pub fn get_key_id(&self) -> Option<String> {
        self.key_id.clone()
    }
}

/// What a duration is refused with: where it is no whole number, and where
/// it is below zero.
const DURATION: [&str; 2] = [
    "a duration is a whole number of seconds",
    "a duration is a number of seconds, from zero",
];

/// What a number of bits is refused with, as a duration is.
const BITS: [&str; 2] = [
    "a number of bits is a whole number",
    "a number of bits is a whole number, from zero",
];

/// The whole number `name` of `within`, from zero, where it holds one,
/// refused with what `said` says.
fn whole(within: &ZendHashTable, name: &str, said: [&str; 2]) -> Result<Option<u64>, PhpException> {
    let [no_whole, below_zero] = said;
    let Some(count) = within.get(name).filter(|count| !count.is_null()) else {
        return Ok(None);
    };
    let count = count.long().ok_or_else(|| failure::type_error(no_whole))?;
    u64::try_from(count)
        .map(Some)
        .map_err(|_| failure::value_error(below_zero))
}
