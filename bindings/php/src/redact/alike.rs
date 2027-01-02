//! Which values are held to their shape alone, where a recorded body is
//! compared with what was taken again, and where two values first differ.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use serde_json::{Map, Value};

use super::value::scalar;
use crate::thrown::made_by_factories;
use crate::{calling, failure};

/// How many lists and objects deep a value is read: as deep as a JSON
/// reader reads a document, so a value is compared only where it could be
/// written as one and read back. Each level is a call, so a deeper value is
/// refused before it is read, with `DEEPER`.
const DEEPEST: usize = 127;
/// What a value deeper than `DEEPEST` is refused with, apart from the rest.
const DEEPER: &str = "the value is nested deeper than the engine reads";

/// Which values are held to their shape alone.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Alike")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Alike(lunarlight_redact::Alike);

#[php_impl]
impl Alike {
    /// Every value held to itself, but a UUID where `uuids`, a text of each
    /// number of hexadecimal digits in `hex`, and an RFC 3339 moment where
    /// `moments`, each held to its shape. A number of digits below zero is
    /// the length of no text.
    pub fn __construct(uuids: bool, hex: Vec<i64>, moments: bool) -> Self {
        let mut alike = lunarlight_redact::Alike::exact();
        if uuids {
            alike = alike.uuids();
        }
        // A number of digits below zero, or past what a length counts, is
        // the length of no text PHP holds, which a shape nothing takes.
        for digits in hex
            .into_iter()
            .filter_map(|digits| usize::try_from(digits).ok())
        {
            alike = alike.hex(digits);
        }
        if moments {
            alike = alike.moments();
        }
        Self(alike)
    }

    /// Where `taken` first differs from `held`, or nothing where they are
    /// alike, as the engine answers it.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a value is no JSON the engine reads: a text that
    /// is not UTF-8, a number that is not finite, an object that is no
    /// `stdClass`, or lists and objects nested deeper than it reads.
    #[php(sensitive(held, taken))]
    pub fn difference(
        &self,
        held: &Zval,
        taken: &Zval,
    ) -> Result<Option<Difference>, PhpException> {
        let held = self::json(held, 0)?;
        let taken = self::json(taken, 0)?;
        let difference = self.0.difference(&held, &taken);
        Ok(difference.map(|difference| Difference(difference.pointers().to_vec())))
    }
}

/// Where two values first differ, as JSON Pointers (RFC 6901): the first
/// into the values, and where the difference is inside a text that holds
/// JSON in both, the next into that document, and so on. It says where and
/// never what, so it is shown wherever the values cannot be: a key the
/// rules that ship would remove from a text is withheld in it. Only an
/// `Alike` makes one.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Difference")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Difference(Vec<String>);

#[php_impl]
impl Difference {
    /// Each pointer, the first into the values and each next one into the
    /// document the text at the one before holds.
    #[php(getter)]
    pub fn get_pointers(&self) -> Vec<String> {
        self.0.clone()
    }

    /// Where in the values: the text that holds a document, where the
    /// difference is inside one.
    #[php(getter)]
    pub fn get_pointer(&self) -> String {
        self.0.first().cloned().unwrap_or_default()
    }

    /// Where they differ, in words, as the engine writes it: `the values
    /// differ at "/a", in the JSON it holds at "/b"`.
    pub fn __to_string(&self) -> String {
        self.0
            .iter()
            .enumerate()
            .map(|(at, pointer)| {
                if at == 0 {
                    format!("the values differ at \"{pointer}\"")
                } else {
                    format!(", in the JSON it holds at \"{pointer}\"")
                }
            })
            .collect()
    }
}

/// `value` as JSON, `depth` lists and objects down.
fn json(value: &Zval, depth: usize) -> Result<Value, PhpException> {
    if let Some(scalar) = scalar(value) {
        return Ok(scalar);
    }
    let fields = match (value.array(), value.object()) {
        _ if depth == DEEPEST => return Err(failure::type_error(DEEPER)),
        (Some(array), _) if array.has_sequential_keys() => {
            return array
                .values()
                .map(|item| json(item, depth.saturating_add(1)))
                .collect::<Result<Vec<_>, PhpException>>()
                .map(Value::Array);
        }
        (Some(array), _) => array,
        (None, Some(object)) if object.get_class_name().is_ok_and(|name| name == "stdClass") => {
            calling::properties(object).map_err(PhpException::from)?
        }
        _ => return Err(unread()),
    };
    object(fields, depth)
}

/// The fields of a map or an object as a JSON object.
fn object(fields: &ZendHashTable, depth: usize) -> Result<Value, PhpException> {
    let mut object = Map::new();
    for (name, value) in fields {
        let name = String::from_utf8(crate::keys::key_bytes(&name)).map_err(|_| unread())?;
        object.insert(name, json(value, depth.saturating_add(1))?);
    }
    Ok(Value::Object(object))
}

/// That a value is no JSON the engine reads.
#[cold]
fn unread() -> PhpException {
    failure::type_error("the value is no JSON the engine reads")
}
