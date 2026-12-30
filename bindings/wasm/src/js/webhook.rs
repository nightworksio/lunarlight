//! `webhook`: what the module exports of the engine that verifies a webhook
//! came from who it says, each a thin turn of what the bridge answers.

use js_sys::{Date, Function, JSON, Promise, Reflect};
use lunarlight_bridge::{Step, webhook};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

use super::{held, lent, thrown};

/// The names of the vendors in the catalogue, as JSON.
#[wasm_bindgen]
#[must_use]
pub fn vendors() -> String {
    webhook::vendors()
}

/// The delivery `request`, as JSON, with the body `body`, verified,
/// each key and each secret of a header it names the value at its
/// place in `secrets`.
///
/// # Errors
///
/// An `Error` of the kind of the refusal, or of kind `request`.
#[wasm_bindgen]
pub fn verify(request: &str, body: &[u8], secrets: Vec<String>) -> Result<Verified, JsValue> {
    let secrets = held(secrets, Vec::new());
    let verified = webhook::verify(request, body, &lent(&secrets));
    Ok(Verified(verified.map_err(thrown)?))
}

/// The headers that sign the delivery `request`, as JSON, with the body
/// `body`, with the key it names the value at its place in `secrets`,
/// as a list of `[name, value]` in JSON. A build with `webhook` alone
/// has none, so a Worker that only verifies carries no signer.
///
/// # Errors
///
/// An `Error` of the kind of the refusal to sign, or of kind `request`.
#[cfg(feature = "webhook-sign")]
#[wasm_bindgen]
pub fn sign(request: &str, body: &[u8], secrets: Vec<String>) -> Result<String, JsValue> {
    let secrets = held(secrets, Vec::new());
    let signed = webhook::sign(request, body, &lent(&secrets));
    signed.map_err(thrown)
}

/// The token pushed with the delivery `request`, as JSON, verified, each
/// secret of a header it names the value at its place in `secrets`.
///
/// # Errors
///
/// An `Error` of the kind of the refusal, or of kind `request`.
#[wasm_bindgen(js_name = verifyToken)]
pub fn verify_token(request: &str, secrets: Vec<String>) -> Result<Verified, JsValue> {
    let secrets = held(secrets, Vec::new());
    let verified = webhook::verify_token(request, &lent(&secrets));
    Ok(Verified(verified.map_err(thrown)?))
}

/// The ID token `request` presents, as JSON, checked against the rules
/// it states, the token and each value it is held to the value at its
/// place in `secrets`. A build with `webhook` alone has none, so a
/// Worker that verifies vendors' deliveries carries no check of an ID
/// token.
///
/// # Errors
///
/// An `Error` of the kind of the refusal, or of kind `request`.
#[cfg(feature = "webhook-id-token")]
#[wasm_bindgen(js_name = checkIdToken)]
pub fn check_id_token(request: &str, secrets: Vec<String>) -> Result<IdToken, JsValue> {
    let secrets = held(secrets, Vec::new());
    let token = webhook::check_id_token(request, &lent(&secrets));
    Ok(IdToken(token.map_err(thrown)?))
}

/// The ID token `request` presents, as JSON with no keys, held to the
/// rules it states with no key, the token and each value it is held to
/// the value at its place in `secrets`: `{ "issuer", "key_id" }`, as
/// JSON, which says which keys check it. Nothing is proven by it.
///
/// # Errors
///
/// An `Error` of the kind of the refusal, or of kind `request`.
#[cfg(feature = "webhook-id-token")]
#[wasm_bindgen(js_name = screenIdToken)]
pub fn screen_id_token(request: &str, secrets: Vec<String>) -> Result<String, JsValue> {
    let secrets = held(secrets, Vec::new());
    let screened = webhook::screen_id_token(request, &lent(&secrets));
    screened.map_err(thrown)
}

/// Checks the token Microsoft's Bot Framework sent with the delivery
/// `request` describes, as JSON: `{ "headers", "jwks", "cloud",
/// "app_id", "channel", "now" }`, each secret of a header it names the
/// value at its place in `secrets`. It is held to the rules of its
/// cloud for its bot, with the keys of the set endorsed for its channel.
///
/// # Errors
///
/// An `Error` of the kind of the refusal, or of kind `request`.
#[cfg(feature = "webhook-id-token")]
#[wasm_bindgen(js_name = checkBotFramework)]
pub fn check_bot_framework(request: &str, secrets: Vec<String>) -> Result<IdToken, JsValue> {
    let secrets = held(secrets, Vec::new());
    let token = webhook::check_bot_framework(request, &lent(&secrets));
    Ok(IdToken(token.map_err(thrown)?))
}

/// The keys of the Bot Framework's key set `jwks`, as it publishes them,
/// endorsed for the channel `channel`, and the ids of those it publishes
/// for other channels alone: `{ "endorsed", "passed_over" }`, as JSON,
/// with the id of each endorsed key, or `null` for one with none. A token
/// signed with a key passed over is not one the framework has yet to
/// publish, so fetching the set again changes nothing.
///
/// # Errors
///
/// An `Error` of kind `unusable_key` where the set is not one.
#[cfg(feature = "webhook-id-token")]
#[wasm_bindgen(js_name = botFrameworkEndorsement)]
pub fn bot_framework_endorsement(jwks: &str, channel: &str) -> Result<String, JsValue> {
    webhook::bot_framework_endorsement(jwks.as_bytes(), channel).map_err(thrown)
}

/// An ID token that was checked. What it says is asked for, and never
/// shown.
#[cfg(feature = "webhook-id-token")]
#[wasm_bindgen]
pub struct IdToken(webhook::IdToken);

#[cfg(feature = "webhook-id-token")]
#[wasm_bindgen]
impl IdToken {
    /// `{ "issuer", "subject", "proven" }`, as JSON.
    #[must_use]
    pub fn said(&self) -> String {
        self.0.said()
    }

    /// Its claim `name` as text, where it carries one a pattern reads.
    #[must_use]
    pub fn claim(&self, name: &str) -> Option<String> {
        self.0.claim(name)
    }

    /// What was proven, which `once` accepts once.
    #[must_use]
    pub fn verified(&self) -> Verified {
        Verified(self.0.verified())
    }
}

/// A delivery that is its vendor's.
#[wasm_bindgen]
pub struct Verified(webhook::Verified);

#[wasm_bindgen]
impl Verified {
    /// `{ "scheme", "proof", "id", "until", "key", "digest" }`, as JSON.
    #[must_use]
    pub fn proven(&self) -> String {
        self.0.proven()
    }
}

/// A promise of `verified`, unless `seen` was told of it before. `seen` is
/// an object with `insert(id, until)`, which answers `true` for an id it
/// did not hold, and `until` is an instant in RFC 3339.
///
/// `verified` is lent and not given: it is still the caller's after, as
/// a delivery may be accepted once and asked about again.
///
/// # Errors
///
/// The promise is rejected with an `Error` of kind `replayed`,
/// `unidentified` or `unkept`, or of kind `request` where `until` is no
/// instant.
#[wasm_bindgen]
pub fn once(verified: &Verified, seen: JsValue, until: &str) -> Promise {
    settled(verified.0.once(until), seen, |kept| Verified(kept).into())
}

/// A promise that `seen` forgot the delivery `verified`, which `once`
/// remembered, so that its sender's next attempt is accepted: for one
/// whose handling failed. `seen` is an object with `release(id)`, whose
/// promise settles once the id is forgotten. A delivery that names no id
/// was never remembered, and nothing is asked of `seen`.
///
/// # Errors
///
/// The promise is rejected with an `Error` of kind `unkept` where `seen`
/// failed.
#[wasm_bindgen]
pub fn release(verified: &Verified, seen: JsValue) -> Promise {
    settled(verified.0.release(), seen, |()| JsValue::UNDEFINED)
}

/// A promise of what `step` is done with, turned by `done`, each question
/// it asks put to `seen` on the way, where its promise is awaited.
fn settled<T: 'static>(
    mut step: Step<T>,
    seen: JsValue,
    done: impl FnOnce(T) -> JsValue + 'static,
) -> Promise {
    wasm_bindgen_futures::future_to_promise(async move {
        loop {
            match step {
                Step::Done(answered) => return answered.map(done).map_err(thrown),
                Step::Asks(task) => {
                    let answer = asked(&seen, task.question()).await;
                    step = task.answer(answer);
                }
            }
        }
    })
}

/// What the host's store answers the question `{ "call", "id", "until" }`,
/// as the bridge reads an answer. Only a store that says that a delivery
/// is new makes it one, and what the store threw is not kept: the bridge
/// says nothing of it.
async fn asked(seen: &JsValue, question: &str) -> &'static str {
    let Ok((releasing, promise)) = called(seen, question) else {
        return UNANSWERED;
    };
    match JsFuture::from(promise).await {
        Ok(_) if releasing => r#"{"ok":null}"#,
        Ok(answer) if answer == JsValue::TRUE => r#"{"ok":true}"#,
        Ok(_) => r#"{"ok":false}"#,
        Err(_) => UNANSWERED,
    }
}

/// The answer of a store that did not answer.
const UNANSWERED: &str = r#"{"error":"unkept"}"#;

/// `seen.release(id)`, or `seen.insert(id, until)` with `until` a `Date`,
/// as the question calls, as a promise, beside whether it releases. A
/// Worker runs one thread, so the promise is awaited on the one it was
/// made on.
fn called(seen: &JsValue, question: &str) -> Result<(bool, Promise), JsValue> {
    let question = JSON::parse(question)?;
    let id = Reflect::get(&question, &"id".into())?;
    let releasing = Reflect::get(&question, &"call".into())? == "release";
    let answer = if releasing {
        let release: Function = Reflect::get(seen, &"release".into())?.dyn_into()?;
        release.call1(seen, &id)?
    } else {
        let until = Date::new(&Reflect::get(&question, &"until".into())?);
        let insert: Function = Reflect::get(seen, &"insert".into())?.dyn_into()?;
        insert.call2(seen, &id, &until)?
    };
    Ok((releasing, Promise::resolve(&answer)))
}
