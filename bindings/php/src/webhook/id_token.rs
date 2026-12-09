//! An ID token of `OpenID` Connect, checked against the rules of the party that
//! asked for it.

use std::time::Duration;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_secret::Secret;
use lunarlight_webhook::Refused;
use lunarlight_webhook::openid::{self, Algorithm};

use super::{Jwks, Verified, at_once, refusal, time, verifier};
use crate::failure;

/// What a token is called where it is refused as malformed.
const WHAT: &str = "id_token";

/// The moment a token is checked at: the one the caller gave, or the one
/// PHP's clock told when the check began.
struct At(Timestamp);

impl Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}

/// What an ID token is held to.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\IdTokenRules")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct IdTokenRules(openid::Rules);

#[php_impl]
impl IdTokenRules {
    /// The rules, as the package's `IdTokenRules` holds them: a token of one
    /// of `issuers`, for `audiences`, signed with one of `algorithms`, and
    /// each of `claims` a pattern by the name of the claim it holds. `within`
    /// holds the durations, in seconds: `leeway`, and `maxAge` and `lifetime`
    /// where there is one.
    ///
    /// # Errors
    ///
    /// A `ValueError` where no issuer or no audience is given, where an
    /// algorithm is not one a token is signed with, and where a duration is
    /// below zero; a `TypeError` where a duration is no whole number, or a
    /// pattern no text.
    #[php(sensitive(nonce, claims))]
    pub fn __construct(
        issuers: Vec<String>,
        audiences: Vec<String>,
        party: Option<String>,
        nonce: Option<String>,
        algorithms: Vec<String>,
        within: &ZendHashTable,
        claims: &ZendHashTable,
    ) -> PhpResult<Self> {
        let mut issuers = issuers.into_iter();
        let mut audiences = audiences.into_iter();
        let (Some(issuer), Some(audience)) = (issuers.next(), audiences.next()) else {
            return Err(value_error(
                "an ID token is held to one issuer and one audience at least",
            ));
        };
        let mut rules = openid::Rules::new(issuer, audience);
        for issuer in issuers {
            rules = rules.with_issuer(issuer);
        }
        for audience in audiences {
            rules = rules.with_audience(audience);
        }
        if let Some(party) = party {
            rules = rules.party(party);
        }
        if let Some(nonce) = nonce {
            rules = rules.nonce(Secret::new(nonce));
        }
        let algorithms = algorithms
            .into_iter()
            .map(|name| Algorithm::named(&name))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| value_error("a token is signed with RS256 or EdDSA"))?;
        rules = rules.algorithms(&algorithms);
        if let Some(leeway) = seconds(within, "leeway")? {
            rules = rules.leeway(leeway);
        }
        if let Some(max_age) = seconds(within, "maxAge")? {
            rules = rules.max_age(max_age);
        }
        if let Some(lifetime) = seconds(within, "lifetime")? {
            rules = rules.lifetime(lifetime);
        }
        for (name, pattern) in claims {
            let pattern = pattern.str().ok_or_else(|| {
                failure::type_error("a claim is held to a pattern that is a text")
            })?;
            rules = rules.claim(name.to_string(), pattern);
        }
        Ok(Self(rules))
    }

    /// What `token` says, where it is signed by one of `keys` and keeps to
    /// the rules at `now`: this moment, where that is left out.
    ///
    /// # Errors
    ///
    /// The package's `Refused`, of why the token is refused.
    #[php(sensitive(token))]
    pub fn check(
        &self,
        token: BinarySlice<u8>,
        keys: &Jwks,
        now: Option<&Zval>,
    ) -> PhpResult<IdToken> {
        let now = time::instant(now)?;
        // A token is base64url and two dots, so one that is not UTF-8 is not
        // a token, and is refused as the engine refuses any other that is
        // not.
        let token = std::str::from_utf8(token.into()).map_err(|_| {
            refusal(
                &Refused::Malformed {
                    what: WHAT.to_owned(),
                },
                None,
            )
        })?;
        let (verifier, clock) = (verifier(), At(now));
        at_once(self.0.check(&verifier, token, &keys.0, &clock))?
            .map(IdToken)
            .map_err(|refused| refusal(&refused, None))
    }
}

/// The duration `name` of `within`, in seconds, where it holds one.
fn seconds(within: &ZendHashTable, name: &str) -> PhpResult<Option<Duration>> {
    let Some(seconds) = within.get(name).filter(|seconds| !seconds.is_null()) else {
        return Ok(None);
    };
    let seconds = seconds
        .long()
        .ok_or_else(|| failure::type_error("a duration is a whole number of seconds"))?;
    u64::try_from(seconds)
        .map(|seconds| Some(Duration::from_secs(seconds)))
        .map_err(|_| value_error("a duration is a number of seconds, from zero"))
}

fn value_error(message: &str) -> PhpException {
    PhpException::new(message.to_owned(), 0, ext_php_rs::zend::ce::value_error())
}

/// What a checked ID token says. Nothing shows who it is about.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\IdToken")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct IdToken(openid::IdToken);

#[php_impl]
impl IdToken {
    /// Who issued it.
    #[php(getter)]
    pub fn get_issuer(&self) -> String {
        self.0.issuer().to_owned()
    }

    /// That it was presented, which token it is, and until when it holds.
    #[php(getter)]
    pub fn get_verified(&self) -> Verified {
        Verified::from(self.0.verified().clone())
    }

    /// Who it is about, at its issuer.
    pub fn subject(&self) -> String {
        self.0.subject().to_owned()
    }

    /// The claim `name` as text: a text as it is, and a number or a boolean
    /// as JSON writes it. Nothing where it is left out or is anything else.
    pub fn claim(&self, name: &str) -> Option<String> {
        self.0.claim(name)
    }
}
