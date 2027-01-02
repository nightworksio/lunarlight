//! A PHP value without what the rules match, read through PHP's own
//! functions.
//!
//! The engine reads JSON, and a PHP value is more than JSON: a list and a
//! map, an array and an object, a date, a case of an enum, an exception. So
//! the value is walked here, with PHP's own functions where PHP has one for
//! it, as for an object written as JSON, and the crate's redactor is asked
//! what it answers for each string and for each field. A field is asked of
//! it once, by `Redactor::field`, so the engine decides how its name is
//! shown, whether its key is a rule, and how its value reads under that key.

use std::borrow::Cow;

use ext_php_rs::convert::IntoZval;
use ext_php_rs::exception::PhpException;
use ext_php_rs::types::{ArrayKey, ZendHashTable, ZendObject, ZendStr, Zval};
use ext_php_rs::zend::ExecutorGlobals;
use lunarlight_redact::{MOST_VALUES, Redactor, Under};
use serde_json::{Number, Value};

use super::Report;
use super::TooMany;
use super::redactor::{redacted, text};
use crate::keys::key_bytes;
use crate::{calling, decoded, failure, php};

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
        // A copy of a reference is the reference: what is answered would
        // write through to the caller's variable.
        let value = value.dereference();
        if let Some(text) = php::bytes(value) {
            return php::string(redacted(self.engine, text, self.report));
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
            None if value.dereference().is_array() => value,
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
            let fields = self.fields(fields, depth.saturating_add(1))?;
            return object_of(&fields);
        }
        let walked = calling::array(value, |array| self.array(array, depth.saturating_add(1)));
        // JSON wrote what is no array as text, a number or nothing, which is
        // read at any depth.
        walked.unwrap_or_else(|| self.redacted(value, depth))
    }

    /// The items of a list, or the fields of a map.
    fn array(&mut self, array: &ZendHashTable, depth: usize) -> Result<Zval, PhpException> {
        if array.has_sequential_keys() {
            let mut items = ZendHashTable::new();
            for item in array.values() {
                self.another()?;
                items.push(self.redacted(item, depth)?)?;
            }
            return items.into_zval(false).map_err(PhpException::from);
        }
        self.fields(array, depth)?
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
            let (shown, value) = self.field(&key_bytes(&name), value, depth)?;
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

    /// The field `name`: the bytes it is shown by, and what is under it once
    /// the rules have read it there.
    ///
    /// Both are of one answer of the engine's. What is no JSON scalar, as a
    /// list, a date or bytes that are no text, is asked about as an empty
    /// list, which a key removes whatever is in it, and is walked here where
    /// no key does.
    fn field(
        &mut self,
        name: &[u8],
        value: &Zval,
        depth: usize,
    ) -> Result<(Vec<u8>, Zval), PhpException> {
        let scalar = scalar(value);
        let walked = scalar.is_none();
        let asked = scalar.unwrap_or_else(|| Value::Array(vec![]));
        let read = String::from_utf8_lossy(name);
        let mut fired = lunarlight_redact::Report::default();
        let field = self.engine.field(&read, asked, &mut fired);
        let shown = if let Cow::Borrowed(_) = read {
            self.report.0.add_all(&fired);
            field.name.into_bytes()
        } else {
            // Bytes that are no text are shown as bytes, which the engine does
            // not answer: they are redacted on their own, and counted so.
            let (_, alone) = text(self.engine, &read);
            self.report.0.add_all(&fired.beyond(&alone));
            redacted(self.engine, name, self.report)
        };
        let under = match field.value {
            Under::Removed(marker) => marker.into_zval(false).map_err(PhpException::from)?,
            Under::Left(left) => {
                self.another()?;
                if walked {
                    self.redacted(value, depth)?
                } else {
                    php_of(&left)?
                }
            }
        };
        Ok((shown, under))
    }

    /// The marker of a value that could not be read to its end.
    fn overlong(&mut self) -> Result<Zval, PhpException> {
        self.report.0.add(OVERLONG);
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

/// The PHP value of a scalar the engine answered, as `decoded::php` writes one.
/// The engine answers a scalar for a scalar, so a list or a map here is the
/// engine having answered another question, and is an `Error`.
///
/// A list and a map are one pattern rather than two checks: no answer of
/// the engine is either, so none could tell two checks of them apart.
fn php_of(value: &Value) -> Result<Zval, PhpException> {
    let scalar = Some(value).filter(|value| !matches!(value, Value::Array(_) | Value::Object(_)));
    let scalar = scalar.ok_or(("a value cannot be redacted", ANOTHER));
    scalar.map_err(failure::unmet).and_then(decoded::php)
}

/// Why a scalar is not redacted where the engine answers a list or a map.
const ANOTHER: &str = "the engine answered a scalar with a list or a map";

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
        .filter_map(|name| calling::class(name))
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

/// Where `frame`, one of an exception's trace, was called: its file and its
/// line, or nothing of either where PHP's own code called it.
fn place(frame: &Zval) -> Result<Zval, PhpException> {
    let place = calling::array(frame, |frame| {
        let part = |name: &str| frame.get(name).map_or(Ok(Vec::new()), php::text);
        let mut written = part("file")?;
        written.push(b':');
        written.extend(part("line")?);
        php::string(written)
    });
    place.transpose().map(Option::unwrap_or_default)
}

/// An exception as its class, its message and where it was thrown, without
/// the arguments of its trace, and the one before it.
fn describe(object: &ZendObject) -> Result<Zval, PhpException> {
    let call = |method: &str| calling::method(object, method, vec![]).map_err(PhpException::from);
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
    let listed = calling::array(&frames, |frames| {
        frames.values().try_for_each(|frame| {
            trace.push(place(frame)?)?;
            Ok::<_, PhpException>(())
        })
    });
    listed.transpose()?;
    described.insert("trace", trace)?;
    let previous = call("getPrevious")?;
    if !previous.is_null() {
        described.insert("previous", previous)?;
    }
    described.into_zval(false).map_err(PhpException::from)
}
