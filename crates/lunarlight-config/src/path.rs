//! A value at a dotted path, in whichever of the formats a file is in.
//!
//! A program that reads a key another program wrote, or sets one, knows
//! the path to it and the format of the file, and wants one way to ask.
//! A path is a list of steps: [`dotted`] reads one from text such as
//! `server.auth.token`.
//!
//! - In YAML, each step is a key of a mapping, or the index of an item of
//!   a sequence, as `lunarlight-yaml` follows one.
//! - In an INI file, the first step is the section and the rest is the
//!   key, its steps joined by `/` as Qt names a group within a group:
//!   `Preferences.WebUI.Port` is the key `WebUI/Port` of `[Preferences]`,
//!   which the file writes `WebUI\Port`. A path of one step is a key in no
//!   section, which Qt writes under `[General]`.
//! - In a `.env` file, the one step is the key.
//! - In TOML, each step is a key of a table, or the index of an item of an
//!   array or of an array of tables, as [`Toml`] follows one. TOML's empty
//!   key `""` is a step like any other, so that the path of an error about
//!   a setting is one [`get`] reaches it by.
//! - In a PHP file, each step is a key of an array, as [`Php`] follows one,
//!   and `''` is a key like any other too.
//! - In JSON, each step is a key of an object, or the index of an item of
//!   an array, and `""` is a key like any other.
//! - In XML, the first step is the name of the root element and each one
//!   after it that of an element within, as the file writes it. Where there
//!   are several of one name, an index after the name picks one, from 0,
//!   and the first is meant without it. A last step that starts with `@` is
//!   an attribute: `config.server.1.@name`.
//!
//! In every other format an empty step names nothing.

use lunarlight_lines::Ends;
use lunarlight_yaml::{Node, Scalar, Value};

use crate::ini::Value as IniValue;
use crate::lined::within;
use crate::php::Value as PhpValue;
use crate::{Dotenv, Error, Ini, Kind, Limits, Php, Toml, json, xml};
use lunarlight_toml::Value as TomlValue;

/// The format of a file a value is reached in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Format {
    /// YAML, read and edited by `lunarlight-yaml`.
    Yaml,
    /// An INI file, as [`Ini`] reads it.
    Ini,
    /// An environment file, as [`Dotenv`] reads it.
    Dotenv,
    /// TOML, as [`Toml`] reads it.
    Toml,
    /// A PHP file that returns an array, as [`Php`] reads it.
    Php,
    /// JSON, read and edited by `lunarlight-json`.
    Json,
    /// XML, read by `lunarlight-xml`: the text of an element, or the value
    /// of an attribute.
    Xml,
}

/// The steps of the dotted path `path`: parted at each `.`, where `\.`
/// is a `.` within a step and `\\` a `\`.
///
/// # Errors
///
/// [`Kind::Path`] for an empty step, an empty path among them, and for a
/// `\` before anything but `.` and `\`.
pub fn dotted(path: &str) -> Result<Vec<String>, Error> {
    let mut steps = Vec::new();
    let mut step = String::new();
    let mut characters = path.chars();
    while let Some(character) = characters.next() {
        match character {
            '.' => steps.push(std::mem::take(&mut step)),
            '\\' => match characters.next() {
                Some(escaped @ ('.' | '\\')) => step.push(escaped),
                _ => return Err(Error::asked(Kind::Path)),
            },
            other => step.push(other),
        }
    }
    steps.push(step);
    if steps.iter().any(String::is_empty) {
        return Err(Error::asked(Kind::Path));
    }
    Ok(steps)
}

/// The value at `path` of `text`, a file in `format`, as text: a string as
/// it reads; in YAML and TOML an integer in decimal and a boolean as `true`
/// or `false`, and in JSON too, a whole number as it is written; in an INI
/// file a byte array that is UTF-8 as its text; in XML the text of an
/// element, its white space with it, or the value of an attribute.
/// Nothing where the file holds no such value, or holds a null, a float,
/// which has no one spelling in every language, a sequence or a mapping
/// there, in TOML an array, a table, a date or a time, in an INI file a
/// list, a geometry, no value or a binary stream, in PHP an array or
/// any other expression than a string that says a text, or in XML an
/// element that holds elements.
///
/// # Errors
///
/// [`Kind::Path`] for a path with an empty step, but in TOML, PHP and JSON,
/// or with a number of steps the format has no place for, and in XML for an
/// attribute that has no name, is no last step or is in no element; whatever
/// the format's reader refuses the file for, within `limits`. Its bytes and
/// its lines are held to `limits` in every format before it is read, a YAML
/// file's too, on the lines it has, and only then is it read, a YAML file
/// within `limits`' YAML options.
pub fn get(
    format: Format,
    text: &str,
    path: &[&str],
    limits: &Limits,
) -> Result<Option<String>, Error> {
    got(format, text, path, limits).map_err(|error| about(error, path))
}

/// The value [`get`] answers, with an error that names the path only
/// where the setting it is about names its own.
fn got(
    format: Format,
    text: &str,
    path: &[&str],
    limits: &Limits,
) -> Result<Option<String>, Error> {
    checked(format, path)?;
    match format {
        Format::Dotenv => {
            let key = only(path)?;
            let file = Dotenv::read(text, *limits)?;
            // A key alone holds no value in the file: Compose takes it
            // from its environment.
            Ok(file
                .get(key)
                .filter(|value| !value.inherits())
                .map(|value| value.text().to_owned()))
        }
        Format::Ini => {
            let (section, key) = section_and_key(path)?;
            let file = Ini::read(text, *limits)?;
            Ok(file.get(section, &key).and_then(|value| match value {
                IniValue::Text(text) => Some(text.clone()),
                IniValue::Bytes(bytes) => String::from_utf8(bytes.clone()).ok(),
                _ => None,
            }))
        }
        Format::Yaml => {
            within(text, *limits, Ends::All)?;
            let file = lunarlight_yaml::Yaml::read(text, limits.yaml_options())
                .map_err(|error| Error::yaml(&error, text))?;
            Ok(file.get(path).and_then(|node| match node.value() {
                Value::String(text) => Some(text.to_owned()),
                Value::Integer(number) => Some(number.to_string()),
                Value::Bool(value) => Some(value.to_string()),
                _ => None,
            }))
        }
        Format::Toml => {
            let file = Toml::read(text, *limits)?;
            Ok(file.get(path).and_then(|value| match value {
                TomlValue::Text(text) => Some(text),
                TomlValue::Integer(number) => Some(number.to_string()),
                TomlValue::Bool(flag) => Some(flag.to_string()),
                TomlValue::List(_) | TomlValue::Table(_) | TomlValue::Inline(_) => None,
            }))
        }
        Format::Php => {
            let file = Php::read(text, *limits)?;
            Ok(file.get(path).and_then(|value| match value {
                PhpValue::Text(text) => Some(text),
                PhpValue::Array(_) | PhpValue::Expression => None,
            }))
        }
        Format::Json => json::get(text, path, *limits),
        Format::Xml => xml::get(text, path, *limits),
    }
}

/// `text`, a file in `format`, with the value at `path` set to `value`, and
/// every other byte as it was.
///
/// In a `.env` and an INI file the value is written as [`Dotenv::put`] and
/// [`Ini::put`] write it, the key added where the file lacks it. In YAML a
/// value keeps its kind: where the value at the path is an integer or a
/// boolean and `value` is one too, as YAML reads it written plainly, it is
/// written as one, and anything else is written as text; the keys on the
/// way that a block mapping does not have are added, as
/// `lunarlight_yaml::Yaml::put` adds them. In TOML a value
/// keeps its kind the same way, `value` read as a bare value of TOML is,
/// and is set as [`Toml::put`] sets it, the keys on the way added. In PHP
/// it is written as text, as [`Php::put`] writes it, the keys on the way
/// added. In JSON a value keeps its kind as in YAML, and the keys on the way
/// are added in the layout the file has.
///
/// In XML the text of the element, or the value of the attribute, is
/// written over, a CDATA section with it. An attribute the element lacks is
/// added after its last, and the elements on the way after the last one
/// beside them, on lines of their own where that one is.
///
/// # Errors
///
/// As [`get`], and whatever the format's writer refuses the value for. In
/// JSON and XML, [`Kind::NotScalar`] where the value at the path is an array
/// or an object, or an element that holds an element, a comment or an
/// instruction, which would go with it. In XML, [`Kind::NoPath`] where the
/// root element has another name or an index names no element,
/// [`Kind::Mismatch`] where an element would be added beside words, and
/// [`Kind::Key`] where a step is no name XML can write.
pub fn set(
    format: Format,
    text: &str,
    path: &[&str],
    value: &str,
    limits: &Limits,
) -> Result<String, Error> {
    written(format, text, path, value, limits).map_err(|error| about(error, path))
}

/// The steps of `path`, as text: each a key as its format reads it, the
/// empty one among them, which a TOML file may have.
pub(crate) fn steps<S: AsRef<str>>(path: &[S]) -> Vec<&str> {
    path.iter().map(AsRef::as_ref).collect()
}

/// `error`, about the setting at `path` where the path is what it is about:
/// a path the format cannot name, or one a YAML or a JSON edit cannot
/// follow. A file past its bounds or one that does not read is about no one
/// setting.
fn about(error: Error, path: &[&str]) -> Error {
    use lunarlight_json::Kind as Json;
    use lunarlight_yaml::Kind as Yaml;
    match error.reason() {
        Kind::Path
        | Kind::Json(Json::NoPath | Json::Mismatch)
        | Kind::Yaml(
            Yaml::NoPath
            | Yaml::Mismatch
            | Yaml::NotScalar
            | Yaml::Shared
            | Yaml::Flow
            | Yaml::LongKey,
        ) => error.about(path),
        _ => error,
    }
}

/// The text [`set`] answers, with an error that names the path only where
/// the setting it is about names its own.
fn written(
    format: Format,
    text: &str,
    path: &[&str],
    value: &str,
    limits: &Limits,
) -> Result<String, Error> {
    checked(format, path)?;
    match format {
        Format::Dotenv => {
            let key = only(path)?;
            let mut file = Dotenv::read(text, *limits)?;
            file.put(key, value)?;
            Ok(file.text().to_owned())
        }
        Format::Ini => {
            let (section, key) = section_and_key(path)?;
            let mut file = Ini::read(text, *limits)?;
            file.put(section, &key, &IniValue::Text(value.to_owned()))?;
            Ok(file.text().to_owned())
        }
        Format::Yaml => {
            within(text, *limits, Ends::All)?;
            let refused = |error: lunarlight_yaml::Error| Error::yaml(&error, text);
            let mut file =
                lunarlight_yaml::Yaml::read(text, limits.yaml_options()).map_err(refused)?;
            let scalar = kept(&file, path, value);
            file.put(path, scalar).map_err(refused)?;
            let written = file.text().to_owned();
            within(&written, *limits, Ends::All)?;
            Ok(written)
        }
        Format::Toml => {
            let mut file = Toml::read(text, *limits)?;
            let typed = match (file.get(path), lunarlight_toml::bare(value)) {
                (Some(TomlValue::Integer(_)), Some(new @ TomlValue::Integer(_)))
                | (Some(TomlValue::Bool(_)), Some(new @ TomlValue::Bool(_))) => new,
                _ => TomlValue::Text(value.to_owned()),
            };
            file.put(path, &typed)?;
            Ok(file.text().to_owned())
        }
        Format::Php => {
            let mut file = Php::read(text, *limits)?;
            file.put(path, &PhpValue::Text(value.to_owned()))?;
            Ok(file.text().to_owned())
        }
        Format::Json => json::set(text, path, value, *limits),
        Format::Xml => xml::set(text, path, value, *limits),
    }
}

/// Refuses a path with an empty step, but in TOML, PHP and JSON, which read
/// the empty key `""` as a key like any other.
fn checked(format: Format, path: &[&str]) -> Result<(), Error> {
    let empty = matches!(format, Format::Toml | Format::Php | Format::Json);
    if !empty && path.iter().any(|step| step.is_empty()) {
        return Err(Error::asked(Kind::Path));
    }
    Ok(())
}

/// `value` as the scalar it is written as at `path` of the YAML `file`: an
/// integer or a boolean where the value there is one and `value`, read
/// plainly, is one too, and text otherwise.
fn kept<'v>(file: &lunarlight_yaml::Yaml, path: &[&str], value: &'v str) -> Scalar<'v> {
    let old = file.get(path).map(Node::value);
    let new = lunarlight_yaml::read(value, &lunarlight_yaml::Options::new()).ok();
    let new = new.as_ref().map(|document| document.root().value());
    match (old, new) {
        (Some(Value::Integer(_)), Some(Value::Integer(number))) => Scalar::Integer(number),
        (Some(Value::Bool(_)), Some(Value::Bool(flag))) => Scalar::Bool(flag),
        _ => Scalar::Text(value),
    }
}

/// The index `step` names, counted from 0. A number too large to be held is
/// the largest there is, as no list has an item at either.
pub(crate) fn index(step: &str) -> Option<usize> {
    is_count(step).then(|| step.parse().unwrap_or(usize::MAX))
}

/// Whether `text` is a count in decimal digits, without a leading zero.
pub(crate) fn is_count(text: &str) -> bool {
    text == "0"
        || (!text.is_empty()
            && !text.starts_with('0')
            && text.bytes().all(|byte| byte.is_ascii_digit()))
}

/// The one step of a `.env` file's path.
fn only<'p>(path: &[&'p str]) -> Result<&'p str, Error> {
    match path {
        [key] => Ok(key),
        _ => Err(Error::asked(Kind::Path)),
    }
}

/// The section and the key an INI file's path names: the first step and
/// the rest joined by `/`, or no section and the one step.
fn section_and_key<'p>(path: &[&'p str]) -> Result<(Option<&'p str>, String), Error> {
    match path {
        [] => Err(Error::asked(Kind::Path)),
        [key] => Ok((None, (*key).to_owned())),
        [section, key @ ..] => Ok((Some(section), key.join("/"))),
    }
}

#[cfg(test)]
mod tests;
