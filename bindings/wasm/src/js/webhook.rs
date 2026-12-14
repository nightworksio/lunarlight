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
    let secrets = held(secrets, &[]);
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
    let secrets = held(secrets, &[]);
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
    let secrets = held(secrets, &[]);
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
    let secrets = held(secrets, &[]);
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
    let secrets = held(secrets, &[]);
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
    let secrets = held(secrets, &[]);
    let token = webhook::check_bot_framework(request, &lent(&secrets));
    Ok(IdToken(token.map_err(thrown)?))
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
    /// `{ "scheme", "proof", "id", "until" }`, as JSON.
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
    let mut step = verified.0.once(until);
    wasm_bindgen_futures::future_to_promise(async move {
        // The bridge asks the store through its question loop, and each
        // question is put to `seen` here, where its promise is awaited.
        loop {
            match step {
                Step::Done(done) => {
                    return done.map(|kept| Verified(kept).into()).map_err(thrown);
                }
                Step::Asks(task) => {
                    let answer = asked(&seen, task.question()).await;
                    step = task.answer(answer);
                }
            }
        }
    })
}

/// What the host's store answers the question `{ "id", "until" }`, as
/// the bridge reads an answer. Only a store that says that a delivery is
/// new makes it one, and what the store threw is not kept: the bridge
/// says nothing of it.
async fn asked(seen: &JsValue, question: &str) -> &'static str {
    let Ok(promise) = insert(seen, question) else {
        return UNANSWERED;
    };
    match JsFuture::from(promise).await {
        Ok(answer) if answer == JsValue::TRUE => r#"{"ok":true}"#,
        Ok(_) => r#"{"ok":false}"#,
        Err(_) => UNANSWERED,
    }
}

/// The answer of a store that did not answer.
const UNANSWERED: &str = r#"{"error":"unkept"}"#;

/// `seen.insert(id, until)`, with `until` a `Date`, as a promise. A
/// Worker runs one thread, so the promise is awaited on the one it was
/// made on.
fn insert(seen: &JsValue, question: &str) -> Result<Promise, JsValue> {
    let question = JSON::parse(question)?;
    let id = Reflect::get(&question, &"id".into())?;
    let until = Date::new(&Reflect::get(&question, &"until".into())?);
    let insert: Function = Reflect::get(seen, &"insert".into())?.dyn_into()?;
    let answer = insert.call2(seen, &id, &until)?;
    Ok(Promise::resolve(&answer))
}
