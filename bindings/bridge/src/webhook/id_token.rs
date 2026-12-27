//! Checking an `OpenID` Connect ID token, described as JSON.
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
//! and everything after them may be left out. `profile` is `id_token`, or `jwt` for a bearer token that
//! need not name `sub` or `iat`. `require_hashes` refuses a token that
//! lacks the `at_hash` of the access token or the `c_hash` of the code
//! named, and is `false` where it is left out. The durations are whole
//! seconds, and `fewest_rsa_bits` only raises the floor: a number past what
//! this machine counts in is past every key, and refuses every RSA key as
//! one. The issuer's keys are as it publishes them, and keys left out, or
//! `null`, are none.
//!
//! [`screen_id_token`] holds a token to its rules with no key, for a host
//! that fetches the issuer's keys for each token: the same request, with no
//! `jwks`.
//!
//! [`check_bot_framework`] checks the token Microsoft's Bot Framework sends
//! with an activity a channel posts to a bot, under the framework's rules:
//!
//! ```text
//! { "headers": [["Authorization", [{ "plain": "Bearer " }, { "secret": 0 }]]],
//!   "jwks": { "keys": […] },
//!   "cloud": "public", "app_id": "b07f…", "channel": "msteams",
//!   "now": "2026-01-01T00:00:00Z" }
//! ```
//!
//! A header's value is a text, plain or in pieces, and the bearer token in
//! it a secret handle. `cloud` is `public` or `us_government`, and `public`
//! where it is left out; [`bot_framework_cloud`] refuses another in the same words, for a
//! host that refuses it before a delivery comes. The keys are the
//! framework's set as it publishes it, and the token is checked with those
//! endorsed for `channel` alone; keys left out, or `null`, are none.
//! [`bot_framework_endorsement`] names the keys of a set endorsed for a
//! channel and those passed over, so a host tells a token signed by a key
//! the framework does not publish from one signed by a key it publishes for
//! other channels alone.

use std::collections::BTreeMap;
use std::time::Duration;

use lunarlight_crypto::{Algorithm, JwkSet};
use lunarlight_webhook::Refused;
use lunarlight_webhook::openid::{ALGORITHMS, BotFramework, Rules};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{At, Verified, arrived, refusal, verifier};
use crate::failure::at_once;
use crate::failure::{Failure, read, written};
use crate::given::never_null;
use crate::secret::{Secret, Written, whole};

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

/// Whether `name` names an algorithm an ID token is checked with, as JWS
/// names it: a host that reads its rules from values of its own refuses
/// another where it reads them.
#[must_use]
pub fn is_token_algorithm(name: &str) -> bool {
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
/// A [`Failure`] of the kind of the refusal, or of kind `request` where
/// `request` cannot be read, names no issuer or no audience, names an
/// algorithm no token is checked with, or names a secret it was not
/// handed.
pub fn check_id_token(request: &str, secrets: &[&Secret]) -> Result<IdToken, Failure> {
    let Stated {
        token,
        jwks,
        rules,
        clock,
    } = stated(request, secrets)?;
    let keys = JwkSet::read(jwks.unwrap_or_default().to_string().as_bytes())
        .map_err(|error| refusal(&Refused::from(error)))?;
    let verifier = verifier();
    let checked = rules.check(&verifier, token.expose(), &keys, &clock);
    at_once(checked, |refused| refusal(&refused)).map(IdToken)
}

/// The ID token `request` presents held to the rules it states with no
/// key, each secret it names the one at its place in `secrets`, as
/// [`Rules::screen`] holds it, for a host that fetches the
/// issuer's keys for each token: `{ "issuer", "key_id" }`, as JSON, with
/// the keys that check it, and `key_id` null where the token names no key.
///
/// Nothing is proven: a token the screen passes is checked whole with
/// [`check_id_token`], its signature first.
///
/// # Errors
///
/// A [`Failure`] of the kind of the refusal, or of kind `request` where
/// [`check_id_token`] would refuse it as one, or it holds keys, which a
/// screen does not read.
pub fn screen_id_token(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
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

/// A delivery the Bot Framework sent, as JSON describes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Framed {
    #[serde(default)]
    headers: Vec<(String, Written)>,
    jwks: Option<Value>,
    #[serde(default, deserialize_with = "never_null")]
    cloud: Option<String>,
    app_id: String,
    channel: String,
    now: At,
}

/// Checks the token the Bot Framework sent with the delivery `request`
/// describes, each secret of its headers the one at its place in
/// `secrets`, under the rules of its cloud for its bot, with the keys of
/// its set endorsed for its channel.
///
/// # Errors
///
/// A [`Failure`] of the kind of the refusal, or of kind `request` where
/// `request` cannot be read, names a cloud there is none of, or names a
/// secret it was not handed.
pub fn check_bot_framework(request: &str, secrets: &[&Secret]) -> Result<IdToken, Failure> {
    let framed: Framed = read(request)?;
    let cloud = framed
        .cloud
        .as_deref()
        .map_or(Ok(BotFramework::Public), cloud_named)?;
    let set = framed.jwks.unwrap_or_default().to_string();
    let keys = BotFramework::endorsed(set.as_bytes(), &framed.channel)
        .map_err(|refused| refusal(&refused))?;
    let headers = arrived(framed.headers, secrets)?;
    let verifier = verifier();
    let clock = framed.now;
    let checked = cloud.verify(&verifier, &headers, &framed.app_id, &keys, &clock);
    at_once(checked, |refused| refusal(&refused)).map(IdToken)
}

/// The ids of the keys of the Bot Framework's key set `jwks`, as it
/// publishes them, that are endorsed for `channel`, and of those it
/// publishes for other channels alone, as JSON: `{ "endorsed",
/// "passed_over" }`. `endorsed` names each key endorsed for the channel
/// that was read, `null` for one that names none, and `passed_over` each
/// other key's id once, none that an endorsed key names too: a token that
/// names one, as [`screen_id_token`] reads its `key_id`, is `unknown_key`
/// to [`check_bot_framework`], and is not the sign to fetch the set again.
///
/// # Errors
///
/// A [`Failure`] of kind `unusable_key` where the set is not one, as
/// [`check_bot_framework`] refuses it.
pub fn bot_framework_endorsement(jwks: &[u8], channel: &str) -> Result<String, Failure> {
    let endorsement =
        BotFramework::endorsement(jwks, channel).map_err(|refused| refusal(&refused))?;
    let endorsed: Vec<Option<&str>> = endorsement.keys().iter().map(|key| key.id()).collect();
    Ok(written(&json!({
        "endorsed": endorsed,
        "passed_over": endorsement.passed_over(),
    })))
}

/// Whether the Bot Framework has a cloud named `name`, `public` or
/// `us_government`, for a host that refuses a bot of another as it is made,
/// in the words [`check_bot_framework`] refuses a delivery naming it in.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where no cloud is named `name`.
pub fn bot_framework_cloud(name: &str) -> Result<(), Failure> {
    cloud_named(name).map(|_| ())
}

/// The cloud of the Bot Framework named `name`.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where none is.
fn cloud_named(name: &str) -> Result<BotFramework, Failure> {
    BotFramework::named(name).ok_or_else(|| {
        Failure::new(
            Failure::REQUEST,
            format_args!("no cloud of the Bot Framework is named {name:?}"),
        )
    })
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
    use crate::testing::{checked, screened};

    const NOW: &str = "2027-01-15T08:00:00Z";

    /// A token of the vectors, signed with Ed25519 by a key made for them
    /// alone, and its issuer's keys.
    fn vector() -> Value {
        let text = include_str!("../../../../vectors/webhook/id-token/accepted-with-ed25519.json");
        let vector: Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
        vector["input"]["id_token"].clone()
    }

    fn request(changes: &Value) -> Value {
        let mut request = vector();
        request["now"] = json!(NOW);
        for (name, value) in changes.as_object().unwrap() {
            request[name] = value.clone();
        }
        request
    }

    fn kind(changes: &Value) -> &'static str {
        checked(&request(changes)).unwrap_err().kind
    }

    #[test]
    fn a_token_is_checked_and_what_it_says_is_written() {
        let token = checked(&request(&json!({}))).unwrap();
        let said: Value = serde_json::from_str(&token.said()).unwrap();
        assert_eq!(said["issuer"], "https://token.actions.example");
        assert_eq!(said["subject"], "repo:org/plugin:ref:refs/heads/main");
        assert_eq!(said["proven"]["proof"], "presented");
        assert_eq!(said["proven"]["scheme"], "openid");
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
        });
        assert!(checked(&request(&fine)).is_ok());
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
            (
                json!({ "access_token": "a", "require_hashes": true }),
                "wrong_claim",
            ),
            (
                json!({ "code": "c", "require_hashes": true }),
                "wrong_claim",
            ),
            (json!({ "algorithms": ["RS256"] }), "algorithm"),
            (json!({ "lifetime": 309 }), "outside_tolerance"),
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
            (json!({ "jwks": null }), "unusable_key"),
            (json!({ "token": "a.b" }), "malformed"),
        ] {
            assert_eq!(kind(&changes), refused, "{changes}");
        }
        let early = json!({ "now": "2027-01-15T08:05:59Z" });
        assert!(checked(&request(&early)).is_ok());
        // Without the rule, a token need carry neither hash.
        let issued = json!({ "access_token": "a", "code": "c", "require_hashes": false });
        assert!(checked(&request(&issued)).is_ok());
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
            json!({ "fewest_rsa_bits": -1 }),
            json!({ "require_hashes": "yes" }),
        ] {
            assert_eq!(kind(&changes), "request", "{changes}");
        }
        let failure = checked(&request(&json!({ "algorithms": ["HS256"] }))).unwrap_err();
        assert!(failure.message.contains("HS256"), "{failure}");
        // A credential is a handle the call is handed, and never text.
        let written = request(&json!({})).to_string();
        assert_eq!(check_id_token(&written, &[]).unwrap_err().kind, "request");
        let token = Secret::new(forged().as_bytes(), None);
        let mut unhanded = request(&json!({ "nonce": 1 }));
        unhanded["token"] = json!(0);
        let refused = check_id_token(&unhanded.to_string(), &[&token]).unwrap_err();
        assert_eq!(refused.kind, "request");
    }

    #[test]
    fn a_token_is_screened_with_no_key_and_told_which_keys_check_it() {
        let mut keyless = request(&json!({}));
        let keys = keyless["jwks"].take();
        keyless.as_object_mut().unwrap().remove("jwks");
        let answer: Value = serde_json::from_str(&screened(&keyless).unwrap()).unwrap();
        assert_eq!(
            answer,
            json!({ "issuer": "https://token.actions.example", "key_id": "ed-one" })
        );
        // A token signed by another key passes the screen, which proves
        // nothing, and the rules it asks refuse it before any key is read.
        keyless["token"] = json!(forged());
        assert!(screened(&keyless).is_ok());
        keyless["issuers"] = json!(["https://other.example"]);
        let refused = screened(&keyless).unwrap_err();
        assert_eq!(refused.kind, "wrong_issuer");
        // Keys are read where the token is checked, and a screen given them
        // is asked what it does not do.
        keyless["jwks"] = keys;
        assert_eq!(screened(&keyless).unwrap_err().kind, "request");
        keyless["jwks"] = Value::Null;
        assert_eq!(screened(&keyless).unwrap_err().kind, "wrong_issuer");
        assert_eq!(screen_id_token("{}", &[]).unwrap_err().kind, "request");
    }

    #[test]
    fn a_floor_of_rsa_bits_past_what_a_machine_counts_in_refuses_every_rsa_key() {
        let text = include_str!(
            "../../../../vectors/webhook/id-token/rsa-of-the-size-the-rules-take.json"
        );
        let vector: Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
        let mut presented = vector["input"]["id_token"].clone();
        presented["now"] = vector["input"]["now"].clone();
        assert!(checked(&presented).is_ok());
        for bits in [1_u64 << 32, (1 << 53) - 1, u64::MAX] {
            presented["fewest_rsa_bits"] = json!(bits);
            let refused = checked(&presented).unwrap_err();
            assert_eq!(refused.kind, "unfit_key", "{bits}");
        }
    }

    #[test]
    fn the_algorithms_a_token_is_checked_with_are_told() {
        for name in [
            "RS256", "RS384", "RS512", "PS256", "PS384", "PS512", "ES256", "ES384", "EdDSA",
            "Ed25519",
        ] {
            assert!(is_token_algorithm(name), "{name}");
        }
        for name in ["HS256", "ES512", "RS1", "none"] {
            assert!(!is_token_algorithm(name), "{name}");
        }
    }

    /// A token of the vectors signed by a key that is not the issuer's.
    fn forged() -> String {
        let text = include_str!("../../../../vectors/webhook/id-token/signed-by-another-key.json");
        let vector: Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
        vector["input"]["id_token"]["token"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    #[test]
    fn the_token_is_quoted_nowhere() {
        let forged = forged();
        let failure = checked(&request(&json!({ "token": forged }))).unwrap_err();
        assert_eq!(failure.kind, "wrong_signature");
        let signature = forged.rsplit_once('.').unwrap().1;
        assert!(!failure.message.contains(signature), "{failure}");
        let shown = format!("{:?}", checked(&request(&json!({}))).unwrap());
        assert!(!shown.contains("org/plugin"), "{shown}");
    }
}

#[cfg(test)]
mod profiles {
    use serde_json::{Value, json};

    use crate::testing::checked;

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
        let token = checked(&bare()).unwrap();
        let said: Value = serde_json::from_str(&token.said()).unwrap();
        assert_eq!(said["subject"], Value::Null);
        let mut held = bare();
        held["profile"] = json!("id_token");
        assert_eq!(checked(&held).unwrap_err().kind, "malformed");
    }

    #[test]
    fn a_time_that_is_not_accepted_says_which() {
        let mut held = bare();
        held["lifetime"] = json!(3600);
        let failure = checked(&held).unwrap_err();
        assert_eq!(failure.kind, "outside_tolerance");
        assert_eq!(failure.detail["timing"], "no_issue");
    }
}

#[cfg(test)]
mod bot_framework {
    use serde_json::{Value, json};

    use super::{bot_framework_cloud, bot_framework_endorsement, check_bot_framework};
    use crate::secret::Secret;

    /// The delivery of the vector `name` of `bot-framework/`, as the bridge
    /// reads one.
    fn request(text: &str) -> Value {
        let vector: Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
        let input = &vector["input"];
        let mut request = input["bot_framework"].clone();
        request["headers"] = input["headers"].clone();
        request["now"] = input["now"].clone();
        request
    }

    fn accepted() -> Value {
        request(include_str!(
            "../../../../vectors/webhook/bot-framework/accepted.json"
        ))
    }

    #[test]
    fn a_token_is_checked_and_what_it_says_is_written() {
        let token = check_bot_framework(&accepted().to_string(), &[]).unwrap();
        let said: Value = serde_json::from_str(&token.said()).unwrap();
        assert_eq!(said["issuer"], "https://api.botframework.com");
        assert_eq!(said["subject"], Value::Null);
        assert_eq!(said["proven"]["proof"], "presented");
        assert_eq!(said["proven"]["scheme"], "openid");
        assert_eq!(
            token.claim("serviceurl").as_deref(),
            Some("https://smba.trafficmanager.net/emea/")
        );
        let shown = format!("{token:?}");
        assert!(!shown.contains("smba"), "{shown}");
        // The bearer token is lent as a handle, as a binding hands it over.
        let mut lent = accepted();
        let headers = lent["headers"].as_array_mut().unwrap();
        let bearer = headers
            .iter_mut()
            .find(|header| {
                header[0]
                    .as_str()
                    .unwrap()
                    .eq_ignore_ascii_case("authorization")
            })
            .unwrap();
        let value = bearer[1].as_str().unwrap().to_owned();
        let token = Secret::new(value.strip_prefix("Bearer ").unwrap().as_bytes(), None);
        bearer[1] = json!([{ "plain": "Bearer " }, { "secret": 0 }]);
        assert!(check_bot_framework(&lent.to_string(), &[&token]).is_ok());
        let unhanded = check_bot_framework(&lent.to_string(), &[]).unwrap_err();
        assert_eq!(unhanded.kind, "request");
    }

    #[test]
    fn its_cloud_its_bot_and_its_channel_are_handed_on() {
        let kind = |changes: Value| {
            let mut request = accepted();
            for (name, value) in changes.as_object().unwrap() {
                request[name] = value.clone();
            }
            check_bot_framework(&request.to_string(), &[])
                .map(|_| ())
                .map_err(|failure| failure.kind)
        };
        assert_eq!(kind(json!({ "cloud": "public" })), Ok(()));
        assert_eq!(
            kind(json!({ "cloud": "us_government" })),
            Err("wrong_issuer")
        );
        assert_eq!(
            kind(json!({ "app_id": "another-bot" })),
            Err("wrong_audience")
        );
        assert_eq!(kind(json!({ "channel": "webchat" })), Err("unknown_key"));
        assert_eq!(kind(json!({ "jwks": null })), Err("unusable_key"));
        assert_eq!(kind(json!({ "jwks": [] })), Err("unusable_key"));
        assert_eq!(kind(json!({ "headers": [] })), Err("missing"));
        let late = json!({ "now": "2027-01-15T09:05:00Z" });
        assert_eq!(kind(late), Err("outside_tolerance"));
        assert_eq!(kind(json!({ "now": "2027-01-15T09:04:59Z" })), Ok(()));
        for request in [
            json!({ "cloud": "moon" }),
            json!({ "cloud": "Public" }),
            json!({ "more": 1 }),
            json!({ "channel": 1 }),
        ] {
            assert_eq!(kind(request.clone()), Err("request"), "{request}");
        }
        // Keys left out are none.
        let mut bare = accepted();
        bare.as_object_mut().unwrap().remove("jwks");
        let failure = check_bot_framework(&bare.to_string(), &[]).unwrap_err();
        assert_eq!(failure.kind, "unusable_key");
        let failure =
            check_bot_framework(&json!({ "cloud": "moon" }).to_string(), &[]).unwrap_err();
        assert_eq!(failure.kind, "request");
    }

    #[test]
    fn a_cloud_is_refused_as_a_delivery_naming_it_is() {
        assert_eq!(bot_framework_cloud("public"), Ok(()));
        assert_eq!(bot_framework_cloud("us_government"), Ok(()));
        let mut moon = accepted();
        moon["cloud"] = json!("moon");
        let delivered = check_bot_framework(&moon.to_string(), &[]).unwrap_err();
        let made = bot_framework_cloud("moon").unwrap_err();
        assert_eq!(
            (made.kind, &made.message),
            (delivered.kind, &delivered.message)
        );
        assert_eq!(
            made.message,
            r#"no cloud of the Bot Framework is named "moon""#
        );
    }

    #[test]
    fn the_keys_endorsed_for_a_channel_and_those_passed_over_are_named() {
        let vector: Value = serde_json::from_str(include_str!(
            "../../../../vectors/webhook/bot-framework/endorsement-names-the-keys-passed-over-once.json"
        ))
        .unwrap();
        let given = &vector["input"]["endorsement"];
        let set = given["jwks"].to_string();
        let named =
            bot_framework_endorsement(set.as_bytes(), given["channel"].as_str().unwrap()).unwrap();
        let named: Value = serde_json::from_str(&named).unwrap();
        assert_eq!(named, vector["expect"]["ok"]);
        // The keys a delivery is checked with are those endorsed.
        let mut request = accepted();
        let jwks = accepted()["jwks"].to_string();
        let endorsed = bot_framework_endorsement(jwks.as_bytes(), "msteams").unwrap();
        assert_eq!(
            endorsed,
            r#"{"endorsed":["bf-teams"],"passed_over":["bf-web"]}"#
        );
        request["channel"] = json!("webchat");
        assert_eq!(
            check_bot_framework(&request.to_string(), &[])
                .unwrap_err()
                .kind,
            "unknown_key"
        );
        let refused = bot_framework_endorsement(b"[]", "msteams").unwrap_err();
        assert_eq!(refused.kind, "unusable_key");
    }
}
