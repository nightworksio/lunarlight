//! `statement`: what the module exports of the reader of the statement
//! files a bank exports, each a thin turn of what the bridge answers.

use lunarlight_bridge::statement;
use wasm_bindgen::prelude::*;

use super::thrown;

/// The name of the format `bytes` are in, if they are in one.
#[wasm_bindgen]
#[must_use]
pub fn detect(bytes: &[u8]) -> Option<String> {
    statement::detect(bytes)
}

/// `{ "format", "statements", "checks" }`, as JSON.
///
/// # Errors
///
/// An `Error` of the reader's kind, or of kind `request`.
#[wasm_bindgen(js_name = readStatements)]
pub fn read_statements(bytes: &[u8], options: &str) -> Result<String, JsValue> {
    statement::read_statements(bytes, options).map_err(thrown)
}
