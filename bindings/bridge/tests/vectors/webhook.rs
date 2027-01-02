//! `vectors/webhook/`, through the surface's `webhook` module.
//!
//! A delivery is verified as a binding hands it over: the request as JSON
//! and the body as bytes. Where a vector lists what was seen, the delivery
//! is accepted once through the question loop, of a store this test keeps.
//! In a build without `webhook-id-token` the vectors of an ID token and of
//! the Bot Framework's are passed over, as a package then checks a token
//! with its own code. An ID token is checked through the surface's `openid`
//! module and taken once as the delivery its `verified` makes; one whose
//! vector says `screen` is screened first, with no keys, and refused by the
//! screen where it would be. The Bot
//! Framework's key set of an `endorsement` vector is sorted by the channel
//! its keys are endorsed for, and answers the ids of each kind.
//! In a build with `webhook-sign`, every delivery a vector accepts as
//! signed is signed again through the bridge, with each of its keys at the
//! time it carries, and verified back to the same answer; the two schemes
//! signed with Ed25519, whose vectors hold public keys alone, are signed
//! with the key of the first example of RFC 8032. The vectors under `sign/`
//! are signed through the bridge and answer its headers, or the kind of its
//! refusal; a build without `webhook-sign` passes over them.
//!
//! Every credential a vector writes as text, a key, a token or what a token
//! is held to, and every `Authorization` header, is lent as a secret
//! handle, and the request names its place, as a binding hands it over.

#![cfg(feature = "webhook")]

use std::collections::BTreeSet;

#[cfg(feature = "webhook-id-token")]
use crate::surface::openid;
use crate::surface::secret::Secret;
use crate::surface::webhook::{Verified, verify, verify_token};
#[cfg(feature = "webhook-id-token")]
use crate::surface::webhook::{bot_framework_endorsement, check_bot_framework};
use crate::surface::{Failure, Step};
use crate::time;
use lunarlight_testkit::vectors::{answer_every, described};
use serde_json::{Map, Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/webhook");

fn vector(text: &str) -> Value {
    serde_json::from_str(&text.replace("<>", "")).unwrap()
}

/// The secrets lent to a call, each named by its place.
#[derive(Default)]
struct Lent(Vec<Secret>);

impl Lent {
    /// The place of the text `value` writes, lent as a handle.
    fn place(&mut self, value: &Value) -> Value {
        let place = self.0.len();
        self.0
            .push(Secret::new(value.as_str().unwrap().as_bytes(), None));
        json!(place)
    }

    /// Lends the text at `field` of `given`, where it has one, and names its
    /// place there instead.
    fn field(&mut self, given: &mut Value, field: &str) {
        let Some(value) = given.get(field).filter(|value| value.is_string()).cloned() else {
            return;
        };
        given[field] = self.place(&value);
    }

    /// `headers`, each `Authorization` header's value lent as a handle and
    /// written as the piece that names its place.
    fn headers(&mut self, headers: &Value) -> Value {
        let mut headers = headers.clone();
        for header in headers.as_array_mut().into_iter().flatten() {
            let named = header[0].as_str().unwrap_or_default();
            if named.eq_ignore_ascii_case("authorization") && header[1].is_string() {
                header[1] = json!([{ "secret": self.place(&header[1]) }]);
            }
        }
        headers
    }

    /// `keys`, each key's secret lent as a handle.
    fn keys(&mut self, keys: &Value) -> Value {
        let mut keys = keys.clone();
        for key in keys.as_array_mut().into_iter().flatten() {
            self.field(key, "secret");
        }
        keys
    }

    /// The handles, as a call is lent them.
    fn handles(&self) -> Vec<&Secret> {
        self.0.iter().collect()
    }
}

/// `input` with only the keys the bridge reads of a delivery, each
/// credential in it lent to `lent`.
fn delivery(input: &Value, lent: &mut Lent) -> String {
    let fields = [
        "vendor",
        "scheme",
        "tolerance",
        "most_signatures",
        "method",
        "url",
    ];
    let mut kept: Map<String, Value> = fields
        .iter()
        .filter_map(|field| Some(((*field).to_owned(), input.get(*field)?.clone())))
        .collect();
    if let Some(now) = input.get("now") {
        kept.insert("now".to_owned(), time::json(time::instant(now)));
    }
    if let Some(headers) = input.get("headers") {
        kept.insert("headers".to_owned(), lent.headers(headers));
    }
    if let Some(keys) = input.get("keys") {
        kept.insert("keys".to_owned(), lent.keys(keys));
    }
    Value::Object(kept).to_string()
}

/// A store of the deliveries that were accepted, which answers the
/// bridge's questions.
struct Store(BTreeSet<String>);

impl Store {
    fn answer(&mut self, question: &str) -> &'static str {
        let question: Value = serde_json::from_str(question).unwrap();
        assert_eq!(
            (&question["port"], &question["call"]),
            (&json!("seen"), &json!("insert"))
        );
        if self.0.insert(question["id"].as_str().unwrap().to_owned()) {
            r#"{ "ok": true }"#
        } else {
            r#"{ "ok": false }"#
        }
    }
}

/// The delivery, accepted once where the input lists what was seen.
fn once(input: &Value, verified: Verified) -> Result<Verified, Failure> {
    let Some(listed) = input.get("seen") else {
        return Ok(verified);
    };
    let ids = listed.as_array().unwrap().iter();
    let mut store = Store(ids.map(|id| id.as_str().unwrap().to_owned()).collect());
    let mut step = verified.once(time::instant(&input["now"]));
    loop {
        match step {
            Step::Done(done) => return done,
            Step::Asks(task) => {
                let answer = store.answer(task.question());
                step = task.answer(answer);
            }
        }
    }
}

fn answer(input: &Value) -> Result<Verified, Failure> {
    let mut lent = Lent::default();
    if let Some(given) = input.get("openid") {
        let pushed = json!({
            "headers": lent.headers(&input["headers"]),
            "jwks": given["jwks"],
            "audience": given["audience"],
            "email": given["email"],
            "now": time::json(time::instant(&input["now"])),
        });
        return verify_token(&pushed.to_string(), &lent.handles());
    }
    #[cfg(feature = "webhook-id-token")]
    if let Some(given) = input.get("id_token") {
        let mut presented = given.clone();
        presented["now"] = time::json(time::instant(&input["now"]));
        for field in ["token", "nonce", "access_token", "code"] {
            lent.field(&mut presented, field);
        }
        let fields = presented.as_object_mut().unwrap();
        if fields.remove("screen") == Some(json!(true)) {
            let mut keyless = fields.clone();
            keyless.remove("jwks");
            openid::screen(&Value::Object(keyless).to_string(), &lent.handles())?;
        }
        let token = openid::check(&presented.to_string(), &lent.handles())?;
        return once(input, token.verified());
    }
    #[cfg(feature = "webhook-id-token")]
    if let Some(given) = input.get("bot_framework") {
        let mut framed = given.clone();
        framed["headers"] = lent.headers(&input["headers"]);
        framed["now"] = time::json(time::instant(&input["now"]));
        let token = check_bot_framework(&framed.to_string(), &lent.handles())?;
        return once(input, token.verified());
    }
    let request = delivery(input, &mut lent);
    let body = described::bytes(input, "body").unwrap();
    once(input, verify(&request, &body, &lent.handles())?)
}

/// The ids of the keys of an `endorsement` vector's set endorsed for its
/// channel and passed over, or the kind of the refusal.
#[cfg(feature = "webhook-id-token")]
fn endorsement(given: &Value) -> Value {
    let jwks = given["jwks"].to_string();
    let channel = given["channel"].as_str().unwrap();
    match bot_framework_endorsement(jwks.as_bytes(), channel) {
        Ok(named) => json!({ "ok": serde_json::from_str::<Value>(&named).unwrap() }),
        Err(failure) => json!({ "error": failure.kind }),
    }
}

fn proven(verified: &Verified) -> Value {
    let proven: Value = serde_json::from_str(&verified.proven()).unwrap();
    json!({
        "proof": proven["proof"],
        "id": proven["id"],
        "key": proven["key"],
        "digest": proven["digest"],
    })
}

/// Every vector the build answers: without `webhook-id-token`, none of an
/// ID token or of the Bot Framework's, and without `webhook-sign`, none of
/// signing.
fn held() -> Vec<(String, String)> {
    lunarlight_testkit::vectors::read(VECTORS)
        .unwrap()
        .into_iter()
        .filter(|(case, _)| {
            let token = case.starts_with("id-token/") || case.starts_with("bot-framework/");
            (cfg!(feature = "webhook-id-token") || !token)
                && (cfg!(feature = "webhook-sign") || !case.starts_with("sign/"))
        })
        .collect()
}

#[test]
fn every_webhook_vector_is_answered_through_the_bridge() {
    let ran = answer_every(held(), |text| {
        let mut vector = vector(&text);
        #[cfg(feature = "webhook-sign")]
        if let Some(given) = vector["input"].get("sign") {
            let answer = match signed::signing(given) {
                Ok(written) => json!({ "ok": signed::json(&written) }),
                Err(failure) => json!({ "error": failure.kind }),
            };
            return (vector["expect"].take(), answer);
        }
        #[cfg(feature = "webhook-id-token")]
        if let Some(given) = vector["input"].get("endorsement") {
            let answer = endorsement(given);
            return (vector["expect"].take(), answer);
        }
        let answer = match answer(&vector["input"]) {
            Ok(verified) => json!({ "ok": proven(&verified) }),
            Err(failure) => match failure.detail.get("timing") {
                Some(timing) => json!({ "error": failure.kind, "timing": timing }),
                None => json!({ "error": failure.kind }),
            },
        };
        (vector["expect"].take(), answer)
    })
    .unwrap();
    assert!(ran > 0, "vectors/webhook holds no vector");
}

/// The sending side, held by the vectors that verify.
#[cfg(feature = "webhook-sign")]
mod signed {
    use std::collections::BTreeMap;

    use crate::surface::Instant;
    use crate::surface::webhook::{sign, vendors};
    use lunarlight_encoding::{decode_hex_lower, encode_base64};

    use super::*;

    /// RFC 8032's first key, as PKCS#8 from crypto's fixtures, and its public
    /// half.
    const PEM: &str = concat!(
        "-----BEGIN PRIVATE KEY-----\n",
        include_str!("../../../../crates/lunarlight-crypto/fixtures/rfc8037-a-pkcs8.b64"),
        "-----END PRIVATE KEY-----\n",
    );
    const PUBLIC: &str = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";

    /// The schemes signed with Ed25519, whose vectors hold public keys.
    const ED25519: [&str; 2] = ["discord", "standard_webhooks_asymmetric"];

    /// The time a delivery's headers carry, as Unix seconds or, where it is
    /// too large to be seconds, milliseconds: in a header of its own, as a
    /// `t=` entry, or before a `;`.
    fn signed_at(headers: &[(String, String)]) -> Option<Instant> {
        let digits = |text: &str| -> Option<i64> {
            (!text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()))
                .then(|| text.parse().ok())
                .flatten()
        };
        let found = headers.iter().find_map(|(name, value)| {
            if name.to_ascii_lowercase().contains("timestamp") {
                return digits(value);
            }
            value
                .split(',')
                .find_map(|entry| entry.trim().strip_prefix("t=").and_then(digits))
                .or_else(|| value.split_once(';').and_then(|(time, _)| digits(time)))
        })?;
        let milliseconds = if found > 100_000_000_000 {
            found
        } else {
            found * 1000
        };
        Instant::of(milliseconds).ok()
    }

    fn headers(input: &Value) -> Vec<(String, String)> {
        serde_json::from_value(input["headers"].clone()).unwrap()
    }

    /// The name of the scheme `input` verifies with.
    fn scheme(input: &Value) -> Option<&str> {
        input["vendor"].as_str()
    }

    /// `key` with the id `id`, or without one where it has none.
    fn keyed(mut key: Value, id: Option<&str>) -> Value {
        if let Some(id) = id {
            key["id"] = json!(id);
        }
        key
    }

    /// The delivery of `input` signed again through the bridge, each time
    /// with a key it is to be verified with, and those keys.
    fn signed_again(case: &str, input: &Value) -> Vec<(Value, Value)> {
        let carried = headers(input);
        let mut signing = json!({
            "at": time::json(signed_at(&carried).unwrap_or_else(|| time::instant(&input["now"]))),
        });
        for field in ["vendor", "scheme", "method", "url"] {
            if let Some(given) = input.get(field) {
                signing[field] = given.clone();
            }
        }
        if let Some((_, id)) = carried
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("webhook-id"))
        {
            signing["id"] = json!(id);
        }
        let body = described::bytes(input, "body").unwrap();
        let keys = input["keys"].as_array().unwrap();
        if scheme(input).is_some_and(|name| ED25519.contains(&name)) {
            let id = keys.iter().find_map(|key| key["id"].as_str());
            signing["key"] = keyed(json!({ "pem": 0 }), id);
            let public = if scheme(input) == Some("discord") {
                PUBLIC.to_owned()
            } else {
                let bytes = decode_hex_lower(PUBLIC).unwrap();
                format!("whpk_{}", encode_base64(&bytes))
            };
            let pem = Secret::new(PEM.as_bytes(), None);
            let written = sign(&signing.to_string(), &body, &[&pem]).unwrap();
            return vec![(
                json(&written),
                json!([keyed(json!({ "secret": public }), id)]),
            )];
        }
        keys.iter()
            .filter_map(|key| {
                let mut lent = Lent::default();
                let secret = lent.place(&key["secret"]);
                signing["key"] = keyed(json!({ "secret": secret }), key["id"].as_str());
                match sign(&signing.to_string(), &body, &lent.handles()) {
                    Ok(written) => Some((json(&written), input["keys"].clone())),
                    Err(failure) if failure.kind == "unusable_key" => None,
                    Err(failure) => panic!("{case}: {failure}"),
                }
            })
            .collect()
    }

    /// The headers the bridge signs the delivery a vector of `sign/`
    /// describes with, as it writes them, or its refusal.
    pub(super) fn signing(given: &Value) -> Result<String, Failure> {
        let body = described::bytes(given, "body").unwrap();
        let mut request = given.clone();
        time::placed(&mut request, "at");
        let fields = request.as_object_mut().unwrap();
        fields.remove("body");
        fields.remove("body_base64");
        let mut lent = Lent::default();
        if let Some(key) = request.get_mut("key") {
            lent.field(key, "secret");
            lent.field(key, "pem");
        }
        sign(&request.to_string(), &body, &lent.handles())
    }

    pub(super) fn json(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn every_signed_delivery_is_signed_again_through_the_bridge_to_the_same_answer() {
        let mut signed: BTreeMap<String, usize> = BTreeMap::new();
        let mut reproduced: BTreeMap<String, usize> = BTreeMap::new();
        for (case, text) in lunarlight_testkit::vectors::read(VECTORS).unwrap() {
            let vector = vector(&text);
            let input = &vector["input"];
            let by_key = input.get("openid").is_none() && input.get("id_token").is_none();
            if vector["expect"]["ok"]["proof"] != "signed" || !by_key {
                continue;
            }
            let name = scheme(input).unwrap_or("own").to_owned();
            let carried = headers(input);
            let again = signed_again(&case, input);
            assert!(!again.is_empty(), "{case}: no key signs it");
            for (written, keys) in again {
                let mut sent = input.clone();
                sent["headers"] = written.clone();
                sent["keys"] = keys;
                let verified = answer(&sent).unwrap_or_else(|failure| panic!("{case}: {failure}"));
                // The keys it is signed again with are this test's own, so
                // the key that held is not the vector's to say.
                let mut answered = proven(&verified);
                answered.as_object_mut().unwrap().remove("key");
                let mut expected = vector["expect"].clone();
                expected["ok"].as_object_mut().unwrap().remove("key");
                assert_eq!(json!({ "ok": answered }), expected, "{case}");
                *signed.entry(name.clone()).or_default() += 1;
                let written: Vec<(String, String)> = serde_json::from_value(written).unwrap();
                let same = written.iter().all(|(name, value)| {
                    carried
                        .iter()
                        .any(|(own, its)| own.eq_ignore_ascii_case(name) && its == value)
                });
                if same {
                    *reproduced.entry(name.clone()).or_default() += 1;
                }
            }
        }
        let names: Vec<String> = serde_json::from_str(&vendors()).unwrap();
        for name in names {
            let presented =
                json!({ "vendor": name, "key": { "secret": 0 }, "at": { "milliseconds": 0 } });
            let key = Secret::new(b"x", None);
            let refused = sign(&presented.to_string(), b"", &[&key]);
            if refused.is_err_and(|failure| failure.kind == "presented") {
                continue;
            }
            assert!(signed.contains_key(&name), "{name} is signed by no vector");
            let exact = ED25519.contains(&name.as_str()) || reproduced.contains_key(&name);
            assert!(exact, "{name} is signed as no vector carries it");
        }
    }
}
