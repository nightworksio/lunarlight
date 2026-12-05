//! Values as a binding takes and gives them.

use js_sys::{Array, Error, Uint8Array};
use wasm_bindgen::{JsCast as _, JsValue};

use super::{integer, number};
use crate::error::StoreError;
use crate::sql::Value;

/// `values` as they are bound to a statement.
///
/// # Errors
///
/// When one is an integer that JavaScript rounds.
pub fn bound(values: &[Value]) -> Result<Array, StoreError> {
    let bound = values.iter().map(|value| match value {
        Value::Null => Ok(JsValue::NULL),
        Value::Integer(integer) => number(*integer).map(JsValue::from),
        Value::Text(text) => Ok(JsValue::from_str(text)),
        Value::Bytes(bytes) => Ok(Uint8Array::from(bytes.as_slice()).into()),
    });
    bound.collect()
}

/// The value that a column holds.
///
/// Bytes are a list of numbers from one binding and a buffer from another, and
/// either makes an array of bytes.
///
/// # Errors
///
/// When it is a number that is no integer, or one that JavaScript rounds.
pub fn read(column: &JsValue) -> Result<Value, StoreError> {
    if column.is_null() {
        Ok(Value::Null)
    } else if let Some(text) = column.as_string() {
        Ok(Value::Text(text))
    } else if let Some(column) = column.as_f64() {
        integer(column).map(Value::Integer)
    } else {
        Ok(Value::Bytes(Uint8Array::new(column).to_vec()))
    }
}

/// What was thrown, in its own words. What is no error has none, and may be
/// anything, so nothing of it is told.
#[must_use]
pub fn message(thrown: &JsValue) -> String {
    match thrown.dyn_ref::<Error>() {
        Some(error) => error.message().into(),
        None => "the binding threw no error".to_owned(),
    }
}
