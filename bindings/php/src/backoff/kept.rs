//! A breaker and a bucket as a store keeps them: the JSON object each is
//! written as in every language, which PHP decodes into an array.
//!
//! The crate reads and writes that JSON itself, so the array is checked
//! here only to say what is wrong with it in words of its own, and then
//! handed to the crate as the JSON it is: what the crate takes is what
//! every language takes.

use ext_php_rs::convert::IntoZval;
use ext_php_rs::exception::PhpException;
use ext_php_rs::types::{ZendHashTable, Zval};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::failure;

/// The members a kept value holds: each name, the most its number is, and
/// whether it may be `null` or left out.
pub(super) struct Members(pub(super) &'static [(&'static str, i64, bool)]);

impl Members {
    /// The value `kept` is, a kept `what`, or why it is none.
    ///
    /// # Errors
    ///
    /// Why it is none, in words: no array that is an object, a member it
    /// does not hold, one it holds left out, or a number out of range.
    pub(super) fn read<T: DeserializeOwned>(&self, what: &str, kept: &Zval) -> Result<T, String> {
        let table = kept
            .array()
            .filter(|table| !table.has_sequential_keys() || table.is_empty())
            .ok_or_else(|| format!("a kept {what} is an object"))?;
        // A member it does not hold is not named: a store's keys are not the
        // breaker's, and may be anything.
        let known = |key: &str| self.0.iter().any(|(name, _, _)| *name == key);
        if !table.into_iter().all(|(key, _)| known(&key.to_string())) {
            return Err(format!("a kept {what} holds {} alone", self.names()));
        }
        let mut read = Map::new();
        for &(name, most, nullable) in self.0 {
            let value = table.get(name).filter(|value| !value.is_null());
            let number = match value {
                None if nullable => Value::Null,
                None => return Err(format!("a kept {what} holds its {name}")),
                Some(value) => value
                    .long()
                    .filter(|number| (0..=most).contains(number))
                    .map(Value::from)
                    .ok_or_else(|| {
                        format!(
                            "a kept {what}'s {name} is a number from 0 to {most}, not {}",
                            shown(value)
                        )
                    })?,
            };
            read.insert(name.to_owned(), number);
        }
        // Each member is read as the crate writes it, so the crate reads
        // what they make.
        let kept = serde_json::from_value(Value::Object(read)).ok();
        kept.ok_or(what).map_err(unread)
    }
}

impl Members {
    /// The names of the members, as a sentence lists them.
    fn names(&self) -> String {
        let names: Vec<&str> = self.0.iter().map(|(name, _, _)| *name).collect();
        match names.split_last() {
            Some((last, before)) if !before.is_empty() => {
                format!("{} and {last}", before.join(", "))
            }
            _ => names.concat(),
        }
    }
}

/// That a kept `what` the members of which each hold is one the crate
/// cannot read, which it always can. It is cold and passed by its name, so
/// a value that is read makes nothing of it.
#[cold]
pub(crate) fn unread(what: &str) -> String {
    format!("a kept {what} is one the crate reads")
}

/// What a refusal says a member was: a number, a truth or `null` as JSON
/// writes it, and of anything else its type alone, so that no text a store
/// held is quoted.
fn shown(value: &Zval) -> String {
    if let Some(number) = value.long() {
        return number.to_string();
    }
    if let Some(number) = value.double() {
        return Value::from(number).to_string();
    }
    if let Some(truth) = value.bool() {
        return truth.to_string();
    }
    let kind = if value.is_string() {
        "text"
    } else {
        "an array"
    };
    kind.to_owned()
}

/// `value` as the array a store keeps, each member as the crate writes it.
///
/// # Errors
///
/// An `Error` where the crate writes no object of numbers, which it never
/// does.
pub(super) fn written(value: &impl Serialize) -> Result<Zval, PhpException> {
    // The crate writes an object of numbers.
    let members = numbers(value).ok_or((
        "a kept value cannot be written",
        "it is no object of numbers",
    ));
    let members = members.map_err(failure::unmet)?;
    let mut table = ZendHashTable::new();
    for (name, member) in members {
        table.insert(name.as_str(), member)?;
    }
    Ok(table.into_zval(false)?)
}

/// The members the crate writes of `value`, each a number or `null`.
fn numbers(value: &impl Serialize) -> Option<Vec<(String, Option<i64>)>> {
    let written = serde_json::to_value(value).ok()?;
    written
        .as_object()?
        .iter()
        .map(|(name, member)| match member {
            Value::Null => Some((name.clone(), None)),
            member => member.as_i64().map(|number| (name.clone(), Some(number))),
        })
        .collect()
}
