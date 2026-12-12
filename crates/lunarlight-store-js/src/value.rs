//! Values as a binding takes and gives them.

use js_sys::{Array, Error, Reflect, Uint8Array};
use lunarlight_store::{StoreError, Value};
use wasm_bindgen::{JsCast as _, JsValue};

use crate::{integer, number};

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

/// The value that the column at `index` of a row, called `name`, holds.
///
/// Bytes are a list of numbers from one binding and a buffer from another, and
/// either makes an array of bytes.
///
/// # Errors
///
/// When it is a number that is no integer, or one that JavaScript rounds;
/// the error's [`Said`](lunarlight_store::Said) names the column.
pub fn read(value: &JsValue, index: usize, name: &str) -> Result<Value, StoreError> {
    if value.is_null() {
        Ok(Value::Null)
    } else if let Some(text) = value.as_string() {
        Ok(Value::Text(text))
    } else if let Some(number) = value.as_f64() {
        integer(number, index, name).map(Value::Integer)
    } else {
        Ok(Value::Bytes(Uint8Array::new(value).to_vec()))
    }
}

/// What `object` has under `name`, or `undefined`: what a binding answers
/// with is an object of JavaScript's, read a member at a time.
#[must_use]
pub fn member(object: &JsValue, name: &str) -> JsValue {
    Reflect::get(object, &name.into()).unwrap_or_default()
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
