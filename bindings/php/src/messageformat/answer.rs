//! What an application's own function answered, read field by field from
//! PHP's arrays into what the crate takes, and each field refused by its
//! name.
//!
//! No code of the application's runs here, so an array is read where it is.

use ext_php_rs::exception::PhpException;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_messageformat::{Direction, FunctionErrorKind, Input, Options, Resolved, Selection};

use super::function::kind;
use crate::failure::{type_error, value_error};

/// Why: what a function answered is neither text nor a resolved value.
const UNANSWERED: &str = "a function answers text or what it resolved to";

/// Why: a resolved value has neither its text nor the error that stops it.
const UNWRITTEN: &str = "a function resolves to a text or the error that stops it";

/// Why: an option is not an input.
const NO_OPTION: &str = "an option is a value and its options";

/// Why: what a selector answered is not a selection.
const UNSELECTED: &str = "a function selects with the keys it matches and those it finds bad";

/// The fields of what a function resolved to, of an option of it, and of
/// a selection.
const RESOLVED: [&str; 6] = ["value", "text", "options", "direction", "selects", "errors"];
const OPTION: [&str; 2] = ["value", "options"];
const SELECTION: [&str; 2] = ["matches", "bad"];

/// Refuses a field of `answer` that is none of `known`, so that a field
/// written wrong is not taken for one left out.
fn only(answer: &ZendHashTable, known: &[&str], of: &str) -> Result<(), PhpException> {
    let mut names = answer.iter().map(|(name, _)| name.to_string());
    match names.find(|name| !known.contains(&name.as_str())) {
        Some(other) => Err(type_error(format!("{other} is no field of {of}"))),
        None => Ok(()),
    }
}

/// What a function resolved to, from what it answered: text alone, or
/// `value` and `text` at least. It is read in one order, the names of its
/// fields, `value`, `options`, `text`, `direction`, `selects`, `errors`,
/// then whether the value is one a message takes, so the first thing wrong
/// with it is the one refused, whichever call it is. A `direction` that is
/// null is none, and any other field that is null is refused, as one of
/// another type is.
pub(super) fn resolved(answer: &Zval) -> Result<Resolved, PhpException> {
    if let Some(text) = answer.str() {
        return Ok(Resolved::from(text.to_owned()));
    }
    let answer = answer.array().ok_or_else(|| type_error(UNANSWERED))?;
    only(answer, &RESOLVED, "what a function resolved to")?;
    let value = answer.get("value").filter(|value| !value.is_null());
    let value = value.ok_or_else(|| type_error("a function resolves to a value"))?;
    let options = answer.get("options").map(self::options).transpose()?;
    let text = answer.get("text").ok_or_else(|| type_error(UNWRITTEN))?;
    let text = self::text(text)?;
    let direction = answer.get("direction").filter(|value| !value.is_null());
    let direction = direction.map(self::direction).transpose()?;
    let selects = answer.get("selects").map(|selects| {
        selects
            .bool()
            .ok_or_else(|| type_error("whether a value selects is true or false"))
    });
    let selects = selects.transpose()?.unwrap_or_default();
    let mut errors = Vec::new();
    if let Some(kinds) = answer.get("errors") {
        for name in &keys(kinds)? {
            errors.push(kind(name)?);
        }
    }
    Ok(Resolved {
        value: super::given(value)?,
        options: options.unwrap_or_default(),
        text,
        direction,
        selects,
        errors,
    })
}

/// The direction of a resolved value: `ltr` or `rtl`.
fn direction(direction: &Zval) -> Result<Direction, PhpException> {
    match direction.str() {
        Some("ltr") => Ok(Direction::Ltr),
        Some("rtl") => Ok(Direction::Rtl),
        Some(other) => Err(value_error(format!(
            "{other} is no direction; it is ltr or rtl"
        ))),
        None => Err(type_error("a direction is ltr or rtl")),
    }
}

/// How a resolved value is written: its text, or `['error' => …]`, the
/// kind of the error that stops it.
fn text(text: &Zval) -> Result<Result<String, FunctionErrorKind>, PhpException> {
    if let Some(text) = text.str() {
        return Ok(Ok(text.to_owned()));
    }
    let stopped = text.array().filter(|stopped| stopped.len() == 1);
    let error = stopped
        .and_then(|stopped| stopped.get("error"))
        .and_then(Zval::str);
    let error = error.ok_or_else(|| type_error(UNWRITTEN))?;
    Ok(Err(kind(error)?))
}

/// The options of a resolved value, by name, each an input: its options
/// read before its value.
fn options(options: &Zval) -> Result<Options, PhpException> {
    let options = options
        .array()
        .ok_or_else(|| type_error("the options are an array of values"))?;
    let mut read = Options::new();
    for (name, option) in options {
        let option = option.array().ok_or_else(|| type_error(NO_OPTION))?;
        only(option, &OPTION, "an option")?;
        let value = option.get("value").filter(|value| !value.is_null());
        let value = value.ok_or_else(|| type_error(NO_OPTION))?;
        let options = option.get("options").map(self::options).transpose()?;
        let input = Input {
            value: super::given(value)?,
            options: options.unwrap_or_default(),
        };
        read.insert(name.to_string(), input);
    }
    Ok(read)
}

/// What a selector answered: the keys it matches, best first, and those it
/// finds bad, neither of them null.
pub(super) fn selection(answer: &Zval) -> Result<Selection, PhpException> {
    // `select` is declared to answer an array, so PHP refuses anything
    // else before it gets here; an array without its matches is refused
    // in the same words.
    let unselected = || type_error(UNSELECTED);
    let answer = answer.array().ok_or_else(unselected)?;
    only(answer, &SELECTION, "a selection")?;
    let matches = answer.get("matches").ok_or_else(unselected)?;
    let matches = keys(matches)?;
    let bad = answer.get("bad").map(keys).transpose()?.unwrap_or_default();
    Ok(Selection { matches, bad })
}

/// The strings of `list`, a list of keys or of kinds.
fn keys(list: &Zval) -> Result<Vec<String>, PhpException> {
    let none = || type_error("a list of strings was expected");
    super::texts(list.array().ok_or_else(none)?)
}
