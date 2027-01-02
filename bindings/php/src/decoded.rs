//! JSON values as PHP writes them when it decodes JSON into arrays: an
//! object is a map, in the order of its fields, and a list is a list. A
//! statement's model, the JSON a redactor answers for a value and the claims
//! a token makes of itself reach PHP through here.

use ext_php_rs::exception::PhpException;
use ext_php_rs::{
    convert::IntoZval,
    types::{ZendHashTable, Zval},
};
use serde_json::Value;

use crate::failure;

/// `value` as `json_decode($json, true)` reads it.
///
/// # Errors
///
/// An `Error` for a number that is neither a whole number PHP holds nor a
/// float, and memory for the arrays.
pub(crate) fn php(value: &Value) -> Result<Zval, PhpException> {
    let mut answer = Zval::new();
    match value {
        Value::Null => answer.set_null(),
        Value::Bool(flag) => answer.set_bool(*flag),
        Value::Number(number) => {
            // A number that is no whole number PHP holds is a float to
            // serde_json, which reads none of arbitrary precision here.
            if let Some(whole) = number.as_i64() {
                answer.set_long(whole);
            } else {
                let float = number
                    .as_f64()
                    .ok_or(("a number cannot be given to PHP", number));
                answer.set_double(float.map_err(failure::unmet)?);
            }
        }
        Value::String(text) => answer.set_string(text, false)?,
        Value::Array(items) => {
            let mut list = ZendHashTable::new();
            for item in items {
                list.push(php(item)?)?;
            }
            return list.into_zval(false).map_err(PhpException::from);
        }
        Value::Object(fields) => {
            let mut map = ZendHashTable::new();
            for (name, field) in fields {
                // A name that is a whole number in decimal, such as `"0"`,
                // is that number's key, as `json_decode` makes it: PHP
                // looks up `$map["0"]` by the number, and would not find
                // a key that is the text.
                map.insert(name.as_str(), php(field)?)?;
            }
            return map.into_zval(false).map_err(PhpException::from);
        }
    }
    Ok(answer)
}
