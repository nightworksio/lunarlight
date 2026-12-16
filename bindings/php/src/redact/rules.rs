//! What a redactor's rules are written of: its shapes, and the values it
//! knows and hands, each lent to the bridge as a secret.

use std::borrow::Cow;

use ext_php_rs::prelude::*;
use ext_php_rs::types::{ArrayKey, ZendHashTable, Zval};
use lunarlight_bridge::secret::Secret as Known;
use serde_json::{Map, Value, json};

use super::{Keys, Shape};
use crate::bridged::Lent;
use crate::php;

/// The rules of a redactor, as the bridge reads them, and the values they
/// name by their places: what a `Redactor` is made of, and a `Learned`
/// beside what it learns. Each known value and each value handed is lent
/// to the bridge as a secret, and no value is written into the rules.
///
/// # Errors
///
/// A `TypeError` where a shape, a known value or a value handed is not
/// one, or where a known value, its name or a value handed is not UTF-8.
pub(super) fn written(
    marker: &str,
    keys: Option<&Keys>,
    shapes: Option<&ZendHashTable>,
    known: Option<&ZendHashTable>,
    named_known: bool,
    references: Option<&Keys>,
    handed: Option<&ZendHashTable>,
) -> PhpResult<(String, Lent<'static>)> {
    let mut rules = Map::new();
    rules.insert("marker".to_owned(), json!(marker));
    rules.insert("named_known".to_owned(), json!(named_known));
    if let Some(keys) = keys {
        rules.insert("keys".to_owned(), json!(keys.0));
    }
    if let Some(shapes) = shapes {
        rules.insert("shapes".to_owned(), self::shapes(shapes)?);
    }
    let mut lent = Lent::default();
    rules.insert("known".to_owned(), json!(self::known(known, &mut lent)?));
    if let Some(references) = references {
        rules.insert("references".to_owned(), json!(references.0));
    }
    rules.insert("handed".to_owned(), json!(self::handed(handed, &mut lent)?));
    Ok((Value::Object(rules).to_string(), lent))
}

/// The rules of `shapes`, as the bridge reads them.
///
/// # Errors
///
/// A `TypeError` where one is no `Shape`.
fn shapes(shapes: &ZendHashTable) -> PhpResult<Value> {
    let mut given = Vec::new();
    for shape in shapes.values() {
        let shape = shape
            .extract::<ClassRef<Shape>>()
            .ok_or_else(|| crate::failure::type_error("a shape was expected"))?;
        given.push(shape.rule.clone());
    }
    Ok(Value::Array(given))
}

/// The place in `lent` of each value of `known`, with its name. A value is
/// named by its key where that is text, a list of them by its key whatever
/// that is, and an empty one is left out.
///
/// # Errors
///
/// A `TypeError` where a value or a name is not UTF-8, or a value has no
/// text.
fn known(known: Option<&ZendHashTable>, lent: &mut Lent<'_>) -> PhpResult<Vec<usize>> {
    let mut places = Vec::new();
    for (key, given) in known.into_iter().flat_map(ZendHashTable::iter) {
        // A list is every value of one name, and the key is that name
        // whatever it is: PHP keys an array by `7` where it is given the
        // name `'7'`.
        if let Some(values) = given.array() {
            let name = String::from_utf8(super::value::key_bytes(&key))
                .map_err(|_| not_text("the name of a known value"))?;
            for value in values.values() {
                if let Some(value) = text(value, "a known value")? {
                    places.push(lent.hand(Known::new(&value, Some(&name))));
                }
            }
        } else if let Some(value) = text(given, "a known value")? {
            let name = match key {
                ArrayKey::Long(_) => None,
                name => Some(
                    String::from_utf8(super::value::key_bytes(&name))
                        .map_err(|_| not_text("the name of a known value"))?,
                ),
            };
            places.push(lent.hand(Known::new(&value, name.as_deref())));
        }
    }
    Ok(places)
}

/// The place in `lent` of each value of `handed`, lent as a known one is,
/// with no name. An empty one is left out.
///
/// # Errors
///
/// A `TypeError` where one is not UTF-8, or has no text.
fn handed(handed: Option<&ZendHashTable>, lent: &mut Lent<'_>) -> PhpResult<Vec<usize>> {
    let mut places = Vec::new();
    for given in handed.into_iter().flat_map(ZendHashTable::values) {
        if let Some(value) = text(given, "a value handed")? {
            places.push(lent.hand(Known::new(&value, None)));
        }
    }
    Ok(places)
}

/// The text of one value, `what`, or nothing where it is empty. A string is
/// read where it is, so the value is copied only into the secret that
/// holds it.
///
/// # Errors
///
/// A `TypeError` where it is not UTF-8, or has no text.
fn text<'v>(value: &'v Zval, what: &str) -> PhpResult<Option<Cow<'v, [u8]>>> {
    let value = match php::bytes(value) {
        Some(bytes) => Cow::Borrowed(bytes),
        None => Cow::Owned(php::text(value)?),
    };
    if value.is_empty() {
        return Ok(None);
    }
    // The engine looks for text. Read lossily, a value that is not UTF-8
    // would be looked for as another value and never found, and the
    // credential would stay in every line, so such a value is refused.
    if std::str::from_utf8(&value).is_err() {
        return Err(not_text(what));
    }
    Ok(Some(value))
}

/// That `what` is not UTF-8, which is all the engine's rules are made of.
pub(super) fn not_text(what: &str) -> PhpException {
    crate::failure::type_error(format!(
        "{what} is not UTF-8, which the engine's rules cannot look for"
    ))
}
