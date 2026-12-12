//! Which values are held to their shape alone, where a recorded body is
//! compared with what was taken again.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_bridge::redact as bridge;
use serde_json::{Map, Value};

use super::value::{key_bytes, scalar};
use crate::{failure, json};

/// How many lists and objects deep a value is read: as deep as the
/// bridge's JSON reader reads a document, which refuses one more. A value
/// is dropped by a call for each level, so a deeper one is left to the
/// package, which reads it with a stack of its own.
const DEEPEST: usize = 127;

/// Which values are held to their shape alone.
#[php_class]
#[php(name = "Lunarlight\\Native\\Redact\\Alike")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Alike(bridge::Alike);

#[php_impl]
impl Alike {
    /// Every value held to itself, but a UUID where `uuids`, a text of each
    /// number of hexadecimal digits in `hex`, and an RFC 3339 moment where
    /// `moments`, each held to its shape. A number of digits below zero is
    /// the length of no text.
    pub fn __construct(uuids: bool, hex: Vec<i64>, moments: bool) -> Self {
        // A number of digits past what the bridge counts is, as one below
        // zero, the length of no text PHP holds.
        let hex: Vec<u32> = hex
            .into_iter()
            .filter_map(|digits| u32::try_from(digits).ok())
            .collect();
        Self(bridge::Alike::new(uuids, &hex, moments))
    }

    /// The pointers of the first difference of `taken` from `held`, or
    /// nothing where they are alike, as the package's `Alike::difference`
    /// answers them.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a value is no JSON the engine reads: a text that
    /// is not UTF-8, a number that is not finite, an object that is no
    /// `stdClass`, or lists and objects deeper than the engine reads. The
    /// package compares such a value with its own code.
    #[php(sensitive(held, taken))]
    pub fn difference(&self, held: &Zval, taken: &Zval) -> PhpResult<Option<Vec<String>>> {
        let held = self::json(held, 0)?.to_string();
        let taken = self::json(taken, 0)?.to_string();
        // What is compared is JSON no deeper than the bridge reads, so it
        // refuses none: the refusal is made before it is known to be needed,
        // as a closure for it would be code no comparison runs.
        let refused = unread();
        let pointers = self.0.difference(&held, &taken).or(Err(refused))?;
        json::typed(pointers)
    }
}

/// `value` as JSON, `depth` lists and objects down.
fn json(value: &Zval, depth: usize) -> PhpResult<Value> {
    if let Some(scalar) = scalar(value) {
        return Ok(scalar);
    }
    if depth == DEEPEST {
        return Err(unread());
    }
    let fields = match (value.array(), value.object()) {
        (Some(array), _) if array.has_sequential_keys() => {
            return array
                .values()
                .map(|item| json(item, depth.saturating_add(1)))
                .collect::<PhpResult<Vec<_>>>()
                .map(Value::Array);
        }
        (Some(array), _) => array,
        (None, Some(object)) if object.get_class_name().is_ok_and(|name| name == "stdClass") => {
            object.get_properties().map_err(PhpException::from)?
        }
        _ => return Err(unread()),
    };
    object(fields, depth)
}

/// The fields of a map or an object as a JSON object.
fn object(fields: &ZendHashTable, depth: usize) -> PhpResult<Value> {
    let mut object = Map::new();
    for (name, value) in fields {
        let name = String::from_utf8(key_bytes(&name)).map_err(|_| unread())?;
        object.insert(name, json(value, depth.saturating_add(1))?);
    }
    Ok(Value::Object(object))
}

/// That a value is no JSON the engine reads.
fn unread() -> PhpException {
    failure::type_error(
        "the value is no JSON the engine reads; the package compares it with its own code",
    )
}
