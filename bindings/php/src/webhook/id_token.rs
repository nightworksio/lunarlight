//! An ID token of `OpenID` Connect, checked against the rules of the party that
//! asked for it.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_bridge::Failure;
use lunarlight_bridge::webhook as bridge;
use lunarlight_secret::Secret;
use serde_json::{Map, Value, json};

use super::{Jwks, Verified, refusal, time};
use crate::{failure, json};

/// What a token is called where it is refused as malformed.
const WHAT: &str = "id_token";

/// What an ID token is held to, as the bridge reads the rules.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\IdTokenRules")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct IdTokenRules {
    /// Every rule but the nonce, by the bridge's names.
    rules: Map<String, Value>,
    nonce: Option<Secret<String>>,
}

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
        if issuers.is_empty() || audiences.is_empty() {
            return Err(failure::value_error(
                "an ID token is held to one issuer and one audience at least",
            ));
        }
        if !algorithms
            .iter()
            .all(|name| bridge::is_token_algorithm(name))
        {
            return Err(failure::value_error(
                "a token is signed with RS256 or EdDSA",
            ));
        }
        let mut rules = Map::new();
        rules.insert("issuers".to_owned(), Value::from(issuers));
        rules.insert("audiences".to_owned(), Value::from(audiences));
        if let Some(party) = party {
            rules.insert("party".to_owned(), json!(party));
        }
        rules.insert("algorithms".to_owned(), Value::from(algorithms));
        for (given, name) in [
            ("leeway", "leeway"),
            ("maxAge", "max_age"),
            ("lifetime", "lifetime"),
        ] {
            if let Some(seconds) = seconds(within, given)? {
                rules.insert(name.to_owned(), json!(seconds));
            }
        }
        let mut held = Map::new();
        for (name, pattern) in claims {
            let pattern = pattern.str().ok_or_else(|| {
                failure::type_error("a claim is held to a pattern that is a text")
            })?;
            held.insert(name.to_string(), json!(pattern));
        }
        rules.insert("claims".to_owned(), Value::Object(held));
        Ok(Self {
            rules,
            nonce: nonce.map(Secret::new),
        })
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
        let token = std::str::from_utf8(token.into())
            .map_err(|_| refusal(&Failure::new("malformed", WHAT).with("what", WHAT)))?;
        let mut request = self.rules.clone();
        request.insert("token".to_owned(), json!(token));
        request.insert("jwks".to_owned(), keys.0.clone());
        if let Some(nonce) = &self.nonce {
            request.insert("nonce".to_owned(), json!(nonce.expose()));
        }
        request.insert("now".to_owned(), json!(now.to_string()));
        bridge::check_id_token(&Value::Object(request).to_string())
            .map(IdToken)
            .map_err(|failure| refusal(&failure))
    }
}

/// The duration `name` of `within`, in seconds, where it holds one.
fn seconds(within: &ZendHashTable, name: &str) -> PhpResult<Option<u64>> {
    let Some(seconds) = within.get(name).filter(|seconds| !seconds.is_null()) else {
        return Ok(None);
    };
    let seconds = seconds
        .long()
        .ok_or_else(|| failure::type_error("a duration is a whole number of seconds"))?;
    u64::try_from(seconds)
        .map(Some)
        .map_err(|_| failure::value_error("a duration is a number of seconds, from zero"))
}

/// What a checked ID token says. Nothing shows who it is about.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\IdToken")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct IdToken(bridge::IdToken);

impl IdToken {
    /// What the token says by `name`, `issuer` or `subject`.
    fn said(&self, name: &str) -> PhpResult<String> {
        let said = json::read(&self.0.said())?;
        Ok(said
            .get(name)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned())
    }
}

#[php_impl]
impl IdToken {
    /// Who issued it.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers JSON of the shape it writes.
    #[php(getter)]
    pub fn get_issuer(&self) -> PhpResult<String> {
        self.said("issuer")
    }

    /// That it was presented, which token it is, and until when it holds.
    #[php(getter)]
    pub fn get_verified(&self) -> Verified {
        Verified::from(self.0.verified())
    }

    /// Who it is about, at its issuer.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers JSON of the shape it writes.
    pub fn subject(&self) -> PhpResult<String> {
        self.said("subject")
    }

    /// The claim `name` as text: a text as it is, and a number or a boolean
    /// as JSON writes it. Nothing where it is left out or is anything else.
    pub fn claim(&self, name: &str) -> Option<String> {
        self.0.claim(name)
    }
}
