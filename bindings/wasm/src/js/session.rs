//! `session`: what the module exports of a cookie session's core, each a
//! thin turn of what the bridge answers.

use lunarlight_bridge::session;
use wasm_bindgen::prelude::*;

use super::{Secret, answered, held, lent, thrown};

/// A new session's id drawn from `random`, and its key, as
/// `{ json, secrets }`: its JSON, the id named by its place among the
/// secrets beside it. The bytes are the id, so they are held as a secret,
/// which wipes the module's copy.
///
/// # Errors
///
/// An `Error` of kind `unrandom` where `random` holds fewer than 32 bytes.
#[wasm_bindgen(js_name = sessionDraw)]
pub fn session_draw(random: Vec<u8>) -> Result<JsValue, JsValue> {
    let random = Secret::owned(random, None);
    let drawn = session::draw(random.expose()).map_err(thrown)?;
    Ok(answered(&drawn))
}

/// The key of the id `request` names, or of the key it writes, as JSON,
/// each secret the value at its place in `secrets`.
///
/// # Errors
///
/// An `Error` of kind `bad_key`, or of kind `request`.
#[wasm_bindgen(js_name = sessionKey)]
pub fn session_key(request: &str, secrets: Vec<String>) -> Result<String, JsValue> {
    let secrets = held(secrets, Vec::new());
    session::key(request, &lent(&secrets)).map_err(thrown)
}

/// Where the session `request` describes stands, as JSON.
///
/// # Errors
///
/// An `Error` of kind `request`.
#[wasm_bindgen(js_name = sessionStanding)]
pub fn session_standing(request: &str) -> Result<String, JsValue> {
    session::standing(request).map_err(thrown)
}

/// Where the request `request` describes was sent from, as JSON, its
/// form tokens the values at their places in `secrets`.
///
/// # Errors
///
/// An `Error` of kind `cross_origin`, `form_token`, `bad_origin` or
/// `request`.
#[wasm_bindgen(js_name = sessionCheck)]
pub fn session_check(request: &str, secrets: Vec<String>) -> Result<String, JsValue> {
    let secrets = held(secrets, Vec::new());
    session::check(request, &lent(&secrets)).map_err(thrown)
}
