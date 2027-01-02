//! How the tests read a value as a type the generator wrote.

use serde::de::DeserializeOwned;
use serde_json::Value;

/// `value` read as a `T`, or what is wrong with it.
pub fn read<T: DeserializeOwned>(value: &Value) -> Result<T, String> {
    serde_json::from_value(value.clone()).map_err(|error| error.to_string())
}
