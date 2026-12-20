//! `webauthn`: what the module exports of the passkey ceremonies, each a
//! thin turn of what the bridge answers. A relying party's configuration,
//! a ceremony, a record and a response cross as the JSON text the crate
//! reads and writes; the random bytes a challenge is drawn from are the
//! host's, handed beside the request.

use lunarlight_bridge::webauthn;
use wasm_bindgen::prelude::*;

use super::thrown;

/// Whether the configuration's JSON text describes a relying party that
/// can hold.
///
/// # Errors
///
/// An `Error` of the kind of the first setting that cannot hold.
#[wasm_bindgen(js_name = webauthnConfiguration)]
pub fn configuration(configuration: &str) -> Result<(), JsValue> {
    webauthn::configuration(configuration).map_err(thrown)
}

/// The registration `request` describes begun, its challenge drawn from
/// `random`, as `{ "options", "ceremony" }` in JSON.
///
/// # Errors
///
/// An `Error` of the kind of the refusal, or of kind `request`.
#[wasm_bindgen(js_name = webauthnBeginRegistration)]
pub fn begin_registration(request: &str, random: &[u8]) -> Result<String, JsValue> {
    webauthn::begin_registration(request, random).map_err(thrown)
}

/// The authentication `request` describes begun, its challenge drawn from
/// `random`, as `{ "options", "ceremony" }` in JSON.
///
/// # Errors
///
/// An `Error` of the kind of the refusal, or of kind `request`.
#[wasm_bindgen(js_name = webauthnBeginAuthentication)]
pub fn begin_authentication(request: &str, random: &[u8]) -> Result<String, JsValue> {
    webauthn::begin_authentication(request, random).map_err(thrown)
}

/// The browser's response to the registration `request` names, checked, as
/// `{ "record", "user_verified", "extensions" }` in JSON.
///
/// # Errors
///
/// An `Error` of the kind of the first check that fails, or of kind
/// `request`.
#[wasm_bindgen(js_name = webauthnFinishRegistration)]
pub fn finish_registration(request: &str) -> Result<String, JsValue> {
    webauthn::finish_registration(request).map_err(thrown)
}

/// The browser's response to the authentication `request` names, checked,
/// as `{ "record", "user_verified", "counter_regressed", "extensions" }`
/// in JSON.
///
/// # Errors
///
/// An `Error` of the kind of the first check that fails, or of kind
/// `request`.
#[wasm_bindgen(js_name = webauthnFinishAuthentication)]
pub fn finish_authentication(request: &str) -> Result<String, JsValue> {
    webauthn::finish_authentication(request).map_err(thrown)
}

/// The credential record `json` writes, written again as the crate writes
/// it.
///
/// # Errors
///
/// An `Error` of kind `record` where it is not one.
#[wasm_bindgen(js_name = webauthnRecord)]
pub fn record(json: &str) -> Result<String, JsValue> {
    webauthn::record(json).map_err(thrown)
}

/// The ceremony `json` writes, written again as the crate writes it.
///
/// # Errors
///
/// An `Error` of kind `ceremony` where it is not one.
#[wasm_bindgen(js_name = webauthnCeremony)]
pub fn ceremony(json: &str) -> Result<String, JsValue> {
    webauthn::ceremony(json).map_err(thrown)
}
