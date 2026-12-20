//! `token`: what the module exports of short signed tokens, one-time
//! codes and TOTP codes, each a thin turn of what the bridge answers.

use lunarlight_bridge::token;
use wasm_bindgen::prelude::*;

use super::{held, lent, thrown};

/// The token `request` asks for, its nonce drawn from `random`, as JSON,
/// its key the value at its place in `secrets`.
///
/// # Errors
///
/// An `Error` of the kind the engine refuses with, or of kind `request`.
#[wasm_bindgen(js_name = tokenMint)]
pub fn token_mint(request: &str, random: &[u8], secrets: Vec<String>) -> Result<String, JsValue> {
    let secrets = held(secrets, Vec::new());
    token::mint(request, random, &lent(&secrets)).map_err(thrown)
}

/// The claims of the token `request` presents, as JSON, the keys and the
/// token the values at their places in `secrets`.
///
/// # Errors
///
/// An `Error` of the kind the token is refused with, or of kind `request`.
#[wasm_bindgen(js_name = tokenRead)]
pub fn token_read(request: &str, secrets: Vec<String>) -> Result<String, JsValue> {
    let secrets = held(secrets, Vec::new());
    token::read_token(request, &lent(&secrets)).map_err(thrown)
}

/// A token of the bytes `random` alone, and its hash, as JSON.
///
/// # Errors
///
/// An `Error` of kind `unrandom`.
#[wasm_bindgen(js_name = tokenRandom)]
pub fn token_random(random: &[u8]) -> Result<String, JsValue> {
    token::random(random).map_err(thrown)
}

/// The hash of the token `request` names, or whether a kept hash holds it,
/// as JSON, the token the value at its place in `secrets`.
///
/// # Errors
///
/// An `Error` of kind `bad_hash`, or of kind `request`.
#[wasm_bindgen(js_name = tokenHash)]
pub fn token_hash(request: &str, secrets: Vec<String>) -> Result<String, JsValue> {
    let secrets = held(secrets, Vec::new());
    token::hash(request, &lent(&secrets)).map_err(thrown)
}

/// A one-time code minted as `request` asks, drawn from `random`, and its
/// kept form, as JSON, the codes' key the value at its place in `secrets`.
///
/// # Errors
///
/// An `Error` of the kind the engine refuses with, or of kind `request`.
#[wasm_bindgen(js_name = codeMint)]
pub fn code_mint(request: &str, random: &[u8], secrets: Vec<String>) -> Result<String, JsValue> {
    let secrets = held(secrets, Vec::new());
    token::code_mint(request, random, &lent(&secrets)).map_err(thrown)
}

/// The kept form of the code `request` names, as JSON.
///
/// # Errors
///
/// An `Error` of the kind the engine refuses with, or of kind `request`.
#[wasm_bindgen(js_name = codeKept)]
pub fn code_kept(request: &str, secrets: Vec<String>) -> Result<String, JsValue> {
    let secrets = held(secrets, Vec::new());
    token::code_kept(request, &lent(&secrets)).map_err(thrown)
}

/// Whether the code `request` presents is the one kept, as JSON.
///
/// # Errors
///
/// An `Error` of the kind the engine refuses with, or of kind `request`.
#[wasm_bindgen(js_name = codeHolds)]
pub fn code_holds(request: &str, secrets: Vec<String>) -> Result<String, JsValue> {
    let secrets = held(secrets, Vec::new());
    token::code_holds(request, &lent(&secrets)).map_err(thrown)
}

/// The TOTP code of the step `request` names, as JSON, the secret the
/// value at its place in `secrets`.
///
/// # Errors
///
/// An `Error` of the kind the engine refuses with, or of kind `request`.
#[wasm_bindgen(js_name = totpCode)]
pub fn totp_code(request: &str, secrets: Vec<String>) -> Result<String, JsValue> {
    let secrets = held(secrets, Vec::new());
    token::totp_code(request, &lent(&secrets)).map_err(thrown)
}

/// The step the TOTP code `request` presents holds at, or `null`, as JSON.
///
/// # Errors
///
/// An `Error` of the kind the engine refuses with, or of kind `request`.
#[wasm_bindgen(js_name = totpCheck)]
pub fn totp_check(request: &str, secrets: Vec<String>) -> Result<String, JsValue> {
    let secrets = held(secrets, Vec::new());
    token::totp_check(request, &lent(&secrets)).map_err(thrown)
}
