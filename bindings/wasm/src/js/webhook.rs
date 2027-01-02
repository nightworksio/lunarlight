//! `webhook`: what the module exports of the engine that verifies a webhook
//! came from who it says, each a thin turn of what the bridge answers.

use lunarlight_bridge::{Step, Task, webhook};
use wasm_bindgen::prelude::*;

#[cfg(feature = "webhook-id-token")]
use super::openid::IdToken;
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

/// Checks the token Microsoft's Bot Framework sent with the delivery
/// `request` describes, as JSON: `{ "headers", "jwks", "cloud",
/// "app_id", "channel", "now" }`, each secret of a header it names the
/// value at its place in `secrets`. It is held to the rules of its
/// cloud for its bot, with the keys of the set endorsed for its channel,
/// and answers the ID token openid's `openidCheck` answers.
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

/// A delivery that is its vendor's.
#[wasm_bindgen]
pub struct Verified(pub(super) webhook::Verified);

#[wasm_bindgen]
impl Verified {
    /// `{ "scheme", "proof", "id", "until", "key", "digest" }`, as JSON.
    #[must_use]
    pub fn proven(&self) -> String {
        self.0.proven()
    }
}

/// What the host's store is asked before the delivery `verified` is
/// accepted: nothing once it is, which a delivery is only where the store
/// says that it is new. It is remembered until `until`, in milliseconds
/// since the Unix epoch, and one past the last instant there is until that.
///
/// `verified` is lent and not given: it is still the caller's after, as
/// a delivery may be accepted once and asked about again.
///
/// # Errors
///
/// An `Error` of kind `unidentified`, or of kind `request` where `until` is
/// no number.
#[wasm_bindgen]
pub fn once(verified: &Verified, until: f64) -> Result<Option<Question>, JsValue> {
    let until = crate::time::until(until).map_err(thrown)?;
    asked(verified.0.once(until), Waiting::Once)
}

/// What the host's store is asked so that it forgets the delivery
/// `verified`, which `once` remembered, and its sender's next attempt is
/// accepted: for one whose handling failed. A delivery that names no id
/// was never remembered, and nothing is asked.
///
/// # Errors
///
/// None that a delivery `verify` answered meets.
#[wasm_bindgen]
pub fn release(verified: &Verified) -> Result<Option<Question>, JsValue> {
    asked(verified.0.release(), Waiting::Release)
}

/// What waits for the store.
enum Waiting {
    Once(Task<webhook::Verified>),
    Release(Task<()>),
}

/// A question to the host's store, and what goes on once it is answered.
///
/// The host asks the store and hands the answer in, so the module makes no
/// promise of its own: a promise of a module that breaks off while it waits
/// is never settled, and every step here is a call that answers or throws.
#[wasm_bindgen]
pub struct Question(Waiting);

#[wasm_bindgen]
impl Question {
    /// `{ "port", "call", "id", "until" }`, as JSON: `call` is `insert`, of
    /// the id until the instant `until`, `{ "milliseconds" }`, or `release` of
    /// the id.
    #[must_use]
    pub fn asks(&self) -> String {
        match &self.0 {
            Waiting::Once(task) => task.question().to_owned(),
            Waiting::Release(task) => task.question().to_owned(),
        }
    }

    /// The next question, or nothing where it is done. The `answer` is
    /// `{ "ok": true }` as JSON where the store inserted an id it did not
    /// hold, `{ "ok": false }` where it held it, `{ "ok": null }` once it
    /// forgot one, and `{ "error": "unkept" }` where it failed, which says
    /// nothing of why.
    ///
    /// # Errors
    ///
    /// An `Error` of kind `replayed` or `unkept`, or of kind `request` for
    /// an answer that is not one.
    pub fn answer(self, answer: &str) -> Result<Option<Question>, JsValue> {
        match self.0 {
            Waiting::Once(task) => asked(task.answer(answer), Waiting::Once),
            Waiting::Release(task) => asked(task.answer(answer), Waiting::Release),
        }
    }
}

/// The question `step` asks, which `waits` holds, or nothing where it is
/// done.
fn asked<T>(step: Step<T>, waits: fn(Task<T>) -> Waiting) -> Result<Option<Question>, JsValue> {
    match step {
        Step::Done(done) => done.map(|_| None).map_err(thrown),
        Step::Asks(task) => Ok(Some(Question(waits(task)))),
    }
}
