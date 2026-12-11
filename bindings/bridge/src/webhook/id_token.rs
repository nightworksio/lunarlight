//! Checking an `OpenID` Connect ID token, described as JSON.
//!
//! ```text
//! { "token": "eyJ…", "jwks": { "keys": […] },
//!   "issuers": ["https://token.actions.example"], "audiences": ["https://hooks.example"],
//!   "profile": "id_token", "party": "client", "nonce": "…",
//!   "algorithms": ["RS256", "EdDSA"], "leeway": 60, "max_age": 600, "lifetime": 3600,
//!   "fewest_rsa_bits": 3072, "claims": { "repository": "org/*" }, "screen": true,
//!   "now": "2026-01-01T00:00:00Z" }
//! ```
//!
//! `issuers` and `audiences` name one or more each, and everything after them
//! may be left out. `profile` is `id_token`, or `jwt` for a bearer token that
//! need not name `sub` or `iat`. The durations are whole seconds, and
//! `fewest_rsa_bits` only raises the floor: a number past what this machine
//! counts in is past every key, and refuses every RSA key as one. The
//! issuer's keys are as it publishes them. Where `screen` is true, the token is held to its rules
//! with no key first, and refused there where it would be, so a host that
//! fetches the issuer's keys for each token is told before it does.

use std::collections::BTreeMap;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_crypto::{Algorithm, JwkSet};
use lunarlight_secret::Secret;
use lunarlight_webhook::Refused;
use lunarlight_webhook::openid::{ALGORITHMS, Rules};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Verified, at_once, refusal, verifier};
use crate::failure::{Failure, read, written};

/// An ID token and the rules it is held to, as JSON describes them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Presented {
    token: String,
    jwks: Value,
    issuers: Vec<String>,
    audiences: Vec<String>,
    profile: Option<Profile>,
    party: Option<String>,
    nonce: Option<String>,
    algorithms: Option<Vec<String>>,
    leeway: Option<u64>,
    max_age: Option<u64>,
    lifetime: Option<u64>,
    fewest_rsa_bits: Option<u64>,
    #[serde(default)]
    claims: BTreeMap<String, String>,
    #[serde(default)]
    screen: bool,
    now: Timestamp,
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

/// Whether `name` names an algorithm an ID token is checked with, as JWS
/// names it: a host that reads its rules from values of its own refuses
/// another where it reads them.
#[must_use]
pub fn is_token_algorithm(name: &str) -> bool {
    Algorithm::from_jws(name).is_some_and(|named| ALGORITHMS.contains(&named))
}

/// The instant the request names, as the check reads the time.
struct At(Timestamp);

impl Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}

/// Checks the ID token `request` presents against the rules it states.
///
/// # Errors
///
/// A [`Failure`] of the kind of the refusal, or of kind `request` where
/// `request` cannot be read, names no issuer or no audience, or names an
/// algorithm no token is checked with.
pub fn check_id_token(request: &str) -> Result<IdToken, Failure> {
    let presented: Presented = read(request)?;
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
        rules = rules.nonce(Secret::new(nonce));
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
    let clock = At(presented.now);
    if presented.screen {
        rules
            .screen(&presented.token, &clock)
            .map_err(|refused| refusal(&refused))?;
    }
    let keys = JwkSet::read(presented.jwks.to_string().as_bytes())
        .map_err(|error| refusal(&Refused::from(error)))?;
    let verifier = verifier();
    at_once(
        rules.check(&verifier, &presented.token, &keys, &clock),
        |refused| refusal(&refused),
    )
    .map(IdToken)
}

/// An ID token that was checked. What it says is asked for, and never
/// shown.
#[derive(Debug, Clone)]
pub struct IdToken(lunarlight_webhook::openid::IdToken);

impl IdToken {
    /// What it says, as JSON: `{ "issuer", "subject", "proven" }`, with
    /// `proven` what [`Verified::proven`] writes of it, and `subject` null
    /// where a bearer token names none. Its other claims are
    /// asked for one at a time, by name.
    #[must_use]
    pub fn said(&self) -> String {
        let proven: Value = serde_json::from_str(&self.verified().proven()).unwrap_or_default();
        written(
            &json!({ "issuer": self.0.issuer(), "subject": self.0.subject(), "proven": proven }),
        )
    }

    /// Its claim `name` as text, where it carries one a pattern reads.
    #[must_use]
    pub fn claim(&self, name: &str) -> Option<String> {
        self.0.claim(name)
    }

    /// What was proven, which [`Verified::once`] accepts once.
    #[must_use]
    pub fn verified(&self) -> Verified {
        Verified(self.0.verified().clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: &str = "2027-01-15T08:00:00Z";

    /// A token of the vectors, signed with Ed25519 by a key made for them
    /// alone, and its issuer's keys.
    fn vector() -> Value {
        let text = include_str!("../../../../vectors/webhook/id-token/accepted-with-ed25519.json");
        let vector: Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
        vector["input"]["id_token"].clone()
    }

    fn request(changes: &Value) -> String {
        let mut request = vector();
        request["now"] = json!(NOW);
        for (name, value) in changes.as_object().unwrap() {
            request[name] = value.clone();
        }
        request.to_string()
    }

    fn kind(changes: &Value) -> &'static str {
        check_id_token(&request(changes)).unwrap_err().kind
    }

    #[test]
    fn a_token_is_checked_and_what_it_says_is_written() {
        let token = check_id_token(&request(&json!({}))).unwrap();
        let said: Value = serde_json::from_str(&token.said()).unwrap();
        assert_eq!(said["issuer"], "https://token.actions.example");
        assert_eq!(said["subject"], "repo:org/plugin:ref:refs/heads/main");
        assert_eq!(said["proven"]["proof"], "presented");
        assert!(
            said["proven"]["id"]
                .as_str()
                .unwrap()
                .starts_with("openid:")
        );
        assert_eq!(token.claim("repository").as_deref(), Some("org/plugin"));
    }

    #[test]
    fn every_rule_is_handed_on() {
        let fine = json!({
            "issuers": ["https://other.example", "https://token.actions.example"],
            "audiences": ["https://other.example", "https://hooks.example"],
            "algorithms": ["EdDSA"],
            "leeway": 0,
            "lifetime": 310,
            "fewest_rsa_bits": 4096,
            "claims": { "repository": "org/*" },
            "screen": true,
        });
        assert!(check_id_token(&request(&fine)).is_ok());
        for (changes, refused) in [
            (
                json!({ "issuers": ["https://other.example"] }),
                "wrong_issuer",
            ),
            (
                json!({ "audiences": ["https://other.example"] }),
                "wrong_audience",
            ),
            (json!({ "party": "client" }), "wrong_audience"),
            (json!({ "nonce": "n" }), "wrong_nonce"),
            (json!({ "algorithms": ["RS256"] }), "algorithm"),
            (json!({ "lifetime": 309 }), "outside_tolerance"),
            (
                json!({ "screen": true, "issuers": ["https://other.example"] }),
                "wrong_issuer",
            ),
            (json!({ "max_age": 600 }), "stale_sign_in"),
            (
                json!({ "claims": { "repository": "other/*" } }),
                "wrong_claim",
            ),
            (
                json!({ "now": "2027-01-15T08:06:00Z" }),
                "outside_tolerance",
            ),
            (
                json!({ "now": "2027-01-15T08:05:00Z", "leeway": 0 }),
                "outside_tolerance",
            ),
            (json!({ "jwks": [] }), "unusable_key"),
            (json!({ "token": "a.b" }), "malformed"),
        ] {
            assert_eq!(kind(&changes), refused, "{changes}");
        }
        let early = json!({ "now": "2027-01-15T08:05:59Z" });
        assert!(check_id_token(&request(&early)).is_ok());
    }

    #[test]
    fn a_request_that_cannot_be_read_names_what_it_lacks() {
        for changes in [
            json!({ "issuers": [] }),
            json!({ "audiences": [] }),
            json!({ "algorithms": ["none"] }),
            json!({ "leeway": -1 }),
            json!({ "more": 1 }),
            json!({ "profile": "saml" }),
            json!({ "screen": "yes" }),
            json!({ "fewest_rsa_bits": -1 }),
        ] {
            assert_eq!(kind(&changes), "request", "{changes}");
        }
        let failure = check_id_token(&request(&json!({ "algorithms": ["HS256"] }))).unwrap_err();
        assert!(failure.message.contains("HS256"), "{failure}");
    }

    #[test]
    fn a_floor_of_rsa_bits_past_what_a_machine_counts_in_refuses_every_rsa_key() {
        let text = include_str!(
            "../../../../vectors/webhook/id-token/rsa-of-the-size-the-rules-take.json"
        );
        let vector: Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
        let mut presented = vector["input"]["id_token"].clone();
        presented["now"] = vector["input"]["now"].clone();
        assert!(check_id_token(&presented.to_string()).is_ok());
        for bits in [1_u64 << 32, (1 << 53) - 1, u64::MAX] {
            presented["fewest_rsa_bits"] = json!(bits);
            let refused = check_id_token(&presented.to_string()).unwrap_err();
            assert_eq!(refused.kind, "unfit_key", "{bits}");
        }
    }

    #[test]
    fn the_algorithms_a_token_is_checked_with_are_told() {
        assert!(is_token_algorithm("EdDSA"));
        assert!(is_token_algorithm("RS256"));
        assert!(!is_token_algorithm("HS256"));
        assert!(!is_token_algorithm("none"));
    }

    #[test]
    fn the_token_is_quoted_nowhere() {
        let text = include_str!("../../../../vectors/webhook/id-token/signed-by-another-key.json");
        let vector: Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
        let forged = vector["input"]["id_token"]["token"].as_str().unwrap();
        let failure = check_id_token(&request(&json!({ "token": forged }))).unwrap_err();
        assert_eq!(failure.kind, "wrong_signature");
        let signature = forged.rsplit_once('.').unwrap().1;
        assert!(!failure.message.contains(signature), "{failure}");
        let shown = format!("{:?}", check_id_token(&request(&json!({}))).unwrap());
        assert!(!shown.contains("org/plugin"), "{shown}");
    }
}

#[cfg(test)]
mod profiles {
    use serde_json::{Value, json};

    use super::check_id_token;

    /// A token of the vectors that names no `sub` and no `iat`, and the rules
    /// it is held to.
    fn bare() -> Value {
        let text = include_str!(
            "../../../../vectors/webhook/id-token/jwt-without-a-subject-or-an-issue.json"
        );
        let vector: Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
        let mut request = vector["input"]["id_token"].clone();
        request["now"] = vector["input"]["now"].clone();
        request
    }

    #[test]
    fn a_bearer_token_names_whom_it_is_about_where_it_does() {
        let token = check_id_token(&bare().to_string()).unwrap();
        let said: Value = serde_json::from_str(&token.said()).unwrap();
        assert_eq!(said["subject"], Value::Null);
        let mut held = bare();
        held["profile"] = json!("id_token");
        assert_eq!(
            check_id_token(&held.to_string()).unwrap_err().kind,
            "malformed"
        );
    }

    #[test]
    fn a_time_that_is_not_accepted_says_which() {
        let mut held = bare();
        held["lifetime"] = json!(3600);
        let failure = check_id_token(&held.to_string()).unwrap_err();
        assert_eq!(failure.kind, "outside_tolerance");
        assert_eq!(failure.detail["timing"], "no_issue");
    }
}
