//! Which values are held to their shape alone, where a recorded body is
//! compared with what was taken again, and where two values first differ.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_bridge::redact as bridge;
use serde_json::{Map, Value};

use super::value::{key_bytes, scalar};
use crate::thrown::made_by_factories;
use crate::{bridged, failure};

/// How many lists and objects deep a value is read: as deep as the
/// bridge's JSON reader reads a document, which refuses one more. A value
/// is dropped by a call for each level, so a deeper one is refused before
/// it is read.
const DEEPEST: usize = 127;

/// Which values are held to their shape alone.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Alike")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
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

    /// Where `taken` first differs from `held`, or nothing where they are
    /// alike, as the engine answers it.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a value is no JSON the engine reads: a text that
    /// is not UTF-8, a number that is not finite, an object that is no
    /// `stdClass`, or lists and objects deeper than the engine reads.
    #[php(sensitive(held, taken))]
    pub fn difference(&self, held: &Zval, taken: &Zval) -> PhpResult<Option<Difference>> {
        let held = self::json(held, 0)?.to_string();
        let taken = self::json(taken, 0)?.to_string();
        // What is compared is JSON no deeper than the bridge reads, so it
        // refuses none: the refusal is made before it is known to be needed,
        // as a closure for it would be code no comparison runs.
        let refused = unread();
        let pointers = self.0.difference(&held, &taken).or(Err(refused))?;
        let pointers: Option<Vec<String>> = bridged::typed(pointers)?;
        Ok(pointers.map(|pointers| Difference(withheld(pointers))))
    }
}

thread_local! {
    /// The redactor of the rules that ship, which reads each key a
    /// difference names: made once a thread, where one is first found.
    static STANDARD: Option<bridge::Redactor> = bridge::Redactor::new("{}", &[]).ok();
}

/// `pointers` with each reference token in them that the rules that ship
/// change, as a text, withheld: a map may be keyed by the very token it
/// is about, and a difference is shown wherever the values cannot be.
fn withheld(pointers: Vec<String>) -> Vec<String> {
    STANDARD.with(|standard| {
        pointers
            .into_iter()
            .map(|pointer| {
                pointer
                    .split('/')
                    .map(|token| {
                        if token.is_empty() || standard.as_ref().is_some_and(|it| kept(it, token)) {
                            token
                        } else {
                            bridge::MARKER
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .collect()
    })
}

/// Whether `standard` leaves `token`, a reference token of a pointer, as
/// the key it names is written.
fn kept(standard: &bridge::Redactor, token: &str) -> bool {
    let key = token.replace("~1", "/").replace("~0", "~");
    super::redactor::text(standard, &key).is_ok_and(|(left, _)| left == key)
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
    failure::type_error("the value is no JSON the engine reads")
}
