//! Checking the token Microsoft's Bot Framework sends with an activity a
//! channel posts to a bot, under the framework's rules, described as JSON:
//!
//! ```text
//! { "headers": [["Authorization", [{ "plain": "Bearer " }, { "secret": 0 }]]],
//!   "jwks": { "keys": [… },
//!   "cloud": "public", "app_id": "b07f…", "channel": "msteams",
//!   "now": { "milliseconds": 1767225600000 } }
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
//!
//! The token is answered as `openid`'s [`IdToken`], and a refusal is
//! webhook's, as the engine refuses a delivery: one that carries no
//! `Authorization` is `missing`, which no ID token is.

use lunarlight_webhook::openid::BotFramework;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{arrived, refusal, verifier};
use crate::failure::at_once;
use crate::failure::{Failure, read, written};
use crate::given::never_null;
use crate::instant::Instant;
use crate::openid::IdToken;
use crate::secret::{Secret, Written};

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
    now: Instant,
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
/// names one, as `openid`'s `screen` reads its `key_id`, is `unknown_key`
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

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{bot_framework_cloud, bot_framework_endorsement, check_bot_framework};
    use crate::secret::Secret;
    use crate::testing::instant;

    /// The delivery of the vector `name` of `bot-framework/`, as the bridge
    /// reads one.
    fn request(text: &str) -> Value {
        let vector: Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
        let input = &vector["input"];
        let mut request = input["bot_framework"].clone();
        request["headers"] = input["headers"].clone();
        request["now"] = instant(input["now"].as_str().unwrap());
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
        // Taken once, it is a delivery presented under `openid`.
        let proven: Value = serde_json::from_str(&token.verified().proven()).unwrap();
        assert_eq!(proven["proof"], "presented");
        assert_eq!(proven["scheme"], "openid");
        assert_eq!(proven["id"], token.id());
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
        let late = json!({ "now": instant("2027-01-15T09:05:00Z") });
        assert_eq!(kind(late), Err("outside_tolerance"));
        assert_eq!(
            kind(json!({ "now": instant("2027-01-15T09:04:59Z") })),
            Ok(())
        );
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
