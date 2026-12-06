//! JSON values as PHP writes them when it decodes JSON into arrays: an
//! object is a map and a list is a list.

use ext_php_rs::convert::IntoZval;
use ext_php_rs::exception::PhpException;
use ext_php_rs::types::{ZendHashTable, ZendStr, Zval};
use serde_json::Value;

/// `value` as `json_decode($json, true)` reads it.
///
/// # Errors
///
/// None in practice: memory for the arrays.
pub(crate) fn php(value: &Value) -> Result<Zval, PhpException> {
    let mut answer = Zval::new();
    match value {
        Value::Null => answer.set_null(),
        Value::Bool(flag) => answer.set_bool(*flag),
        Value::Number(number) => match number.as_i64() {
            Some(whole) => answer.set_long(whole),
            None => answer.set_double(number.as_f64().unwrap_or_default()),
        },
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
                let name = ZendStr::new(name, false);
                map.insert(&name, php(field)?)?;
            }
            return map.into_zval(false).map_err(PhpException::from);
        }
    }
    Ok(answer)
}
