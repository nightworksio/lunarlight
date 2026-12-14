//! A PHP value without what the rules match, read through PHP's own
//! functions.
//!
//! The engine reads JSON, and a PHP value is more than JSON: a list and a
//! map, an array and an object, a date, a case of an enum, an exception. So
//! the value is walked here, with PHP's own functions where PHP has one for
//! it, as for an object written as JSON, and the engine is asked, through
//! the bridge, what it answers for each string and for each field. A field
//! is asked of the engine on its own, as an object of one field, so the
//! engine decides whether its key is a rule, and how its value reads under
//! that key.

use ext_php_rs::convert::IntoZval;
use ext_php_rs::exception::PhpException;
use ext_php_rs::types::{ArrayKey, ZendHashTable, ZendObject, ZendStr, Zval};
use ext_php_rs::zend::{ClassEntry, ExecutorGlobals};
use lunarlight_bridge::redact::{MOST_VALUES, Redactor};
use serde::Deserialize;
use serde_json::{Map, Number, Value};

use super::TooMany;
use super::redactor::{redacted, text};
use super::{Fired, Report};
use crate::{bridged, failure, php};

/// What the bridge answers of a value of one field, `{ "value", "report" }`.
#[derive(Deserialize)]
struct Valued {
    /// The field, as the rules left it.
    value: Map<String, Value>,
    /// What fired.
    report: Fired,
}

/// How deep a value is read. What is deeper is removed.
const DEEPEST: usize = 256;

/// What a report calls a value that could not be read to its end.
const OVERLONG: &str = "overlong";

/// A `TooMany`, for a value of more values than are read.
fn too_many() -> PhpException {
    TooMany::thrown()
}

/// The flags an object is written as JSON with, as one number:
/// `JSON_THROW_ON_ERROR` (`0x40_0000`), errors thrown,
/// `JSON_INVALID_UTF8_SUBSTITUTE` (`0x20_0000`), broken text substituted,
/// and `JSON_PRESERVE_ZERO_FRACTION` (`0x400`), `1.0` kept as a float.
const ENCODED: i64 = 0x60_0400;

/// The flag JSON is read back with: `JSON_THROW_ON_ERROR` (`0x40_0000`),
/// errors thrown.
const DECODED: i64 = 0x40_0000;

/// The values kept as they are, by the class or interface that says so.
const KEPT: [&str; 2] = ["DateTimeInterface", "UnitEnum"];

/// One walk over a value, with what it reports.
pub(super) struct Walk<'a> {
    engine: &'a Redactor,
    marker: &'a str,
    report: &'a mut Report,
    /// How many values were read so far, the value itself included.
    read: usize,
}

impl<'a> Walk<'a> {
    pub(super) fn new(engine: &'a Redactor, marker: &'a str, report: &'a mut Report) -> Self {
        Self {
            engine,
            marker,
            report,
            read: 1,
        }
    }

    /// Counts the next value that is read: an item of a list, or what is
    /// under a field that no key removes.
    ///
    /// # Errors
    ///
    /// A `TooMany` where that is one more than the engine reads
    /// of one value, so that a value refused by the engine is refused here.
    fn another(&mut self) -> Result<(), PhpException> {
        if self.read == MOST_VALUES {
            return Err(too_many());
        }
        self.read = self.read.saturating_add(1);
        Ok(())
    }

    /// `value` without what the rules match, `depth` levels down.
    pub(super) fn redacted(&mut self, value: &Zval, depth: usize) -> Result<Zval, PhpException> {
        if let Some(text) = php::bytes(value) {
            return php::string(redacted(self.engine, text, self.report)?);
        }
        if value.is_null()
            || value.bool().is_some()
            || value.long().is_some()
            || value.double().is_some()
        {
            return Ok(value.shallow_clone());
        }
        if value.object().is_some_and(is_kept) {
            return Ok(value.shallow_clone());
        }
        if depth == DEEPEST {
            return self.overlong();
        }
        let described;
        let decoded;
        let value = match value.object() {
            Some(thrown) if is_throwable(thrown) => {
                described = describe(thrown)?;
                &described
            }
            None if value.array().is_some() => value,
            // An object, or what is neither an object nor an array, such
            // as a resource, which JSON cannot write.
            _ => match json(value) {
                Some(json) => {
                    decoded = json;
                    &decoded
                }
                None => return self.overlong(),
            },
        };
        if let Some(object) = value.object()
            && object.get_class_name().is_ok_and(|name| name == "stdClass")
        {
            let fields = object.get_properties().map_err(PhpException::from)?;
            let fields = self.fields(fields, depth + 1)?;
            return object_of(&fields);
        }
        let Some(array) = value.array() else {
            // JSON wrote it as text, a number or nothing, which is read at
            // any depth.
            return self.redacted(value, depth);
        };
        if array.has_sequential_keys() {
            let mut items = ZendHashTable::new();
            for item in array.values() {
                self.another()?;
                items.push(self.redacted(item, depth + 1)?)?;
            }
            return items.into_zval(false).map_err(PhpException::from);
        }
        self.fields(array, depth + 1)?
            .into_zval(false)
            .map_err(PhpException::from)
    }

    /// The fields of a map or an object. The names are text like any other:
    /// a map may be keyed by the very token it is about. Where two of them
    /// come out the same, what is under them is removed too, since which was
    /// whose cannot be said.
    fn fields(&mut self, fields: &ZendHashTable, depth: usize) -> Result<ZBoxTable, PhpException> {
        let mut answer = ZendHashTable::new();
        for (name, value) in fields {
            let name = key_bytes(&name);
            let shown = redacted(self.engine, &name, self.report)?;
            let value = self.field(&name, value, depth)?;
            let shown = ZendStr::new(shown, false);
            let key = ArrayKey::from(&shown);
            if answer.has_key(&key) {
                answer.insert(key, self.marker)?;
            } else {
                answer.insert(key, value)?;
            }
        }
        Ok(answer)
    }

    /// What is under `name` once the rules have read it there.
    fn field(&mut self, name: &[u8], value: &Zval, depth: usize) -> Result<Zval, PhpException> {
        let name = String::from_utf8_lossy(name).into_owned();
        let scalar = scalar(value);
        // A value that is no JSON scalar is judged by no text at all.
        let asked = scalar
            .clone()
            .unwrap_or_else(|| Value::String(String::new()));
        let (_, alone) = text(self.engine, &name)?;
        let field = Value::Object(Map::from_iter([(name.clone(), asked)]));
        // One field of one value is fewer than the engine reads.
        let (answered, fired) = self.asked(&field)?;
        let marked = answered.as_str() == Some(self.marker);
        let Some(scalar) = scalar else {
            if marked {
                self.report.add_beyond(&fired, &alone);
                return self.marker.into_zval(false).map_err(PhpException::from);
            }
            self.another()?;
            return self.redacted(value, depth);
        };
        if !(marked && self.removed(&name, &scalar)?) {
            self.another()?;
        }
        self.report.add_beyond(&fired, &alone);
        php_of(&answered)
    }

    /// Whether the marker that stands under `name` stands there because a
    /// key removed `value`, which is then not read and does not count, and
    /// not because the rules over text left nothing else of it.
    fn removed(&self, name: &str, value: &Value) -> Result<bool, PhpException> {
        let Value::String(written) = value else {
            // No rule over text writes the marker for a number, a boolean
            // or nothing.
            return Ok(true);
        };
        if text(self.engine, written)?.0 != self.marker {
            return Ok(true);
        }
        // The text is the marker with or without a key, so the key is asked
        // about a value it removes whatever it holds.
        let field = Value::Object(Map::from_iter([(name.to_owned(), Value::Array(vec![]))]));
        Ok(self
            .asked(&field)
            .is_ok_and(|(answered, _)| answered.as_str() == Some(self.marker)))
    }

    /// What the engine answers for `field`, an object of one field: what
    /// stands under it, and what fired.
    ///
    /// # Errors
    ///
    /// An `Error` where the engine refuses it, which it does for no value
    /// of one field: the failure is the bridge's own. It is made before it
    /// is known to be needed, as a closure for it would be code no field
    /// runs.
    fn asked(&self, field: &Value) -> Result<(Value, Fired), PhpException> {
        let refused = failure::failed("a value cannot be redacted", REFUSED);
        let answer = self.engine.value(&field.to_string()).or(Err(refused))?;
        // The engine answers an object of one field for one.
        let Valued { value, report } = bridged::typed(answer)?;
        Ok((value.into_values().next().unwrap_or_default(), report))
    }

    /// The marker of a value that could not be read to its end.
    fn overlong(&mut self) -> Result<Zval, PhpException> {
        *self.report.0.entry(OVERLONG.to_owned()).or_default() += 1;
        self.marker.into_zval(false).map_err(PhpException::from)
    }
}

type ZBoxTable = ext_php_rs::boxed::ZBox<ZendHashTable>;

/// `value` as a JSON scalar, where it is one the engine reads as PHP does:
/// text that is UTF-8, a whole number, a finite float, a boolean or null.
pub(super) fn scalar(value: &Zval) -> Option<Value> {
    if value.is_null() {
        return Some(Value::Null);
    }
    if let Some(text) = value.zend_str() {
        return text
            .as_str()
            .ok()
            .map(|text| Value::String(text.to_owned()));
    }
    if let Some(flag) = value.bool() {
        return Some(Value::Bool(flag));
    }
    if let Some(number) = value.long() {
        return Some(Value::Number(number.into()));
    }
    value.double().and_then(Number::from_f64).map(Value::Number)
}

/// The PHP value of a scalar the engine answered, as `bridged::php` writes one.
/// The engine answers a scalar for a scalar, so a list or a map here is the
/// engine having answered another question, and is an `Error`.
///
/// The `Error` is made before it is known to be needed, as a closure for it
/// would be code no value runs. A list and a map are one pattern rather than
/// two checks: no answer of the engine is either, so none could tell two
/// checks of them apart.
fn php_of(value: &Value) -> Result<Zval, PhpException> {
    let other = failure::failed("a value cannot be redacted", ANOTHER);
    let scalar = Some(value).filter(|value| !matches!(value, Value::Array(_) | Value::Object(_)));
    scalar.ok_or(other).and_then(bridged::php)
}

/// Why a scalar is not redacted where the engine answers a list or a map.
const ANOTHER: &str = "the engine answered a scalar with a list or a map";

/// Why a value of one field was not redacted: the engine refused it, which
/// it does only for a value of more values than it reads.
const REFUSED: &str = "the engine refused a value of one field";

/// The bytes of an array's key, as PHP's `(string)` writes it. A key of
/// PHP's own holds bytes, which may be no text; any other is written as
/// it reads.
pub(super) fn key_bytes(key: &ArrayKey<'_>) -> Vec<u8> {
    match key {
        ArrayKey::ZendString(text) => text.as_bytes().to_vec(),
        other => other.to_string().into_bytes(),
    }
}

/// `fields` as a `stdClass`, as PHP's `(object)` makes one.
fn object_of(fields: &ZendHashTable) -> Result<Zval, PhpException> {
    let mut object = ZendObject::new_stdclass();
    for (name, value) in fields {
        let name = String::from_utf8_lossy(&key_bytes(&name)).into_owned();
        object.set_property(&name, value.shallow_clone())?;
    }
    object.into_zval(false).map_err(PhpException::from)
}

fn is_kept(object: &ZendObject) -> bool {
    KEPT.iter()
        .filter_map(|name| ClassEntry::try_find(name))
        .any(|entry| object.instance_of(entry))
}

fn is_throwable(object: &ZendObject) -> bool {
    object.instance_of(ext_php_rs::zend::ce::throwable())
}

/// What JSON writes of an object, read back, as whoever logs it would write
/// it; nothing where it cannot be written.
fn json(value: &Zval) -> Option<Zval> {
    let written = failure::call("json_encode", vec![value, &ENCODED]);
    let read = written.and_then(|written| {
        let none = Zval::null();
        failure::call("json_decode", vec![&written, &none, &512_i64, &DECODED])
    });
    if read.is_err() {
        drop(ExecutorGlobals::take_exception());
    }
    read.ok()
}

/// An exception as its class, its message and where it was thrown, without
/// the arguments of its trace, and the one before it.
fn describe(object: &ZendObject) -> Result<Zval, PhpException> {
    let call = |method: &str| {
        object
            .try_call_method(method, vec![])
            .map_err(PhpException::from)
    };
    let mut described = ZendHashTable::new();
    described.insert("class", object.get_class_name()?)?;
    described.insert("message", call("getMessage")?)?;
    let file = php::text(&call("getFile")?)?;
    let line = php::text(&call("getLine")?)?;
    let mut at = file;
    at.push(b':');
    at.extend(line);
    described.insert("at", php::string(at)?)?;
    let mut trace = ZendHashTable::new();
    // `getTrace` is final and answers a list.
    let frames = call("getTrace")?;
    for frame in frames.array().into_iter().flat_map(ZendHashTable::values) {
        let part = |name: &str| {
            frame
                .array()
                .and_then(|frame| frame.get(name))
                .map_or(Ok(Vec::new()), php::text)
        };
        let mut written = part("file")?;
        written.push(b':');
        written.extend(part("line")?);
        trace.push(php::string(written)?)?;
    }
    described.insert("trace", trace)?;
    let previous = call("getPrevious")?;
    if !previous.is_null() {
        described.insert("previous", previous)?;
    }
    described.into_zval(false).map_err(PhpException::from)
}
