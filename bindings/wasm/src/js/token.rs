//! `token`: what the module exports of short signed tokens, one-time
//! codes and TOTP codes, each a thin turn of what the bridge answers.
//!
//! The random bytes a token or a code is made of are as secret as it is, so
//! each is taken whole and held as a secret, which wipes the module's copy.

use js_sys::JsString;
use lunarlight_bridge::token;
use wasm_bindgen::prelude::*;

use super::{Secret, answered, exposed, held, lent, thrown};

/// The token `request` asks for, its `jti` drawn from `random`, as
/// `{ json, secrets }`: its JSON, the token named by its place among the
/// secrets beside it; its key the value at its place in `secrets`.
///
/// # Errors
///
/// An `Error` of the kind the engine refuses with, or of kind `request`.
#[wasm_bindgen(js_name = tokenMint)]
pub fn token_mint(
    request: &str,
    random: Vec<u8>,
    secrets: Vec<String>,
) -> Result<JsValue, JsValue> {
    let random = Secret::owned(random, None);
    let secrets = held(secrets, Vec::new());
    let minted = token::mint(request, random.expose(), &lent(&secrets)).map_err(thrown)?;
    Ok(answered(&minted))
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

/// A token of the bytes `random` alone, and its hash, as
/// `{ json, secrets }`, the token beside the JSON.
///
/// # Errors
///
/// An `Error` of kind `unrandom`.
#[wasm_bindgen(js_name = tokenRandom)]
pub fn token_random(random: Vec<u8>) -> Result<JsValue, JsValue> {
    let random = Secret::owned(random, None);
    let drawn = token::random(random.expose()).map_err(thrown)?;
    Ok(answered(&drawn))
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
/// kept form, as `{ json, secrets }`, the code beside the JSON; the codes'
/// key the value at its place in `secrets`.
///
/// # Errors
///
/// An `Error` of the kind the engine refuses with, or of kind `request`.
#[wasm_bindgen(js_name = codeMint)]
pub fn code_mint(request: &str, random: Vec<u8>, secrets: Vec<String>) -> Result<JsValue, JsValue> {
    let random = Secret::owned(random, None);
    let secrets = held(secrets, Vec::new());
    let minted = token::code_mint(request, random.expose(), &lent(&secrets)).map_err(thrown)?;
    Ok(answered(&minted))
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

/// The TOTP code of the step `request` names, its digits as text, never
/// JSON; the secret the value at its place in `secrets`.
///
/// # Errors
///
/// An `Error` of the kind the engine refuses with, or of kind `request`.
#[wasm_bindgen(js_name = totpCode)]
pub fn totp_code(request: &str, secrets: Vec<String>) -> Result<JsString, JsValue> {
    let secrets = held(secrets, Vec::new());
    let code = token::totp_code(request, &lent(&secrets)).map_err(thrown)?;
    Ok(exposed(&code))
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
