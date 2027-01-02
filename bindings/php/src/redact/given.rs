//! What PHP hands a redactor's rules, read as the crate's own: a shape, and
//! each value as the crate's secret.

use std::borrow::Cow;

use ext_php_rs::prelude::*;
use ext_php_rs::types::{ArrayKey, ZendHashTable, Zval};
use lunarlight_secret::Secret;

use super::Shape;
use crate::{calling, php};

/// The values `known` lists as secrets, each named by its key where that is a
/// name, and no empty one.
///
/// # Errors
///
/// A `TypeError` where one is none, or one or its name is not UTF-8.
pub(super) fn knowing(known: &ZendHashTable) -> Result<Vec<Secret<String>>, PhpException> {
    let mut secrets = Vec::new();
    for (key, given) in known {
        // A list is every value of one name, and the key is that name whatever it
        // is: PHP keys an array by `7` where it is given the name `'7'`.
        let listed = calling::array(given, |values| {
            let name = name_of(&key)?;
            values.values().try_for_each(|value| {
                secrets.extend(known_as(Some(&name), value)?);
                Ok::<_, PhpException>(())
            })
        });
        if listed.transpose()?.is_none() {
            let named = !matches!(key, ArrayKey::Long(_));
            let name = named.then(|| name_of(&key)).transpose()?;
            secrets.extend(known_as(name.as_deref(), given)?);
        }
    }
    Ok(secrets)
}

/// The known value `value` as a secret named `name`, or none where it is
/// empty.
fn known_as(name: Option<&str>, value: &Zval) -> Result<Option<Secret<String>>, PhpException> {
    held(&text(value)?, name, "a known value")
}

/// The crate's shape `shape` holds, or a `TypeError` where it is no
/// `Shape`.
pub(super) fn shape(shape: &Zval) -> Result<lunarlight_redact::Shape, PhpException> {
    let shape = shape.extract::<ClassRef<Shape>>();
    let shape = shape.ok_or_else(|| crate::failure::type_error("a shape was expected"))?;
    Ok(shape.engine().clone())
}

/// `value` as a secret named `name`, or none where it is empty, which
/// stands for every place.
///
/// # Errors
///
/// A `TypeError` that names `what` where it is not UTF-8.
pub(super) fn held(
    value: &[u8],
    name: Option<&str>,
    what: &str,
) -> Result<Option<Secret<String>>, PhpException> {
    if value.is_empty() {
        return Ok(None);
    }
    // The bytes are copied only once they are known to be text, straight
    // into the secret that holds them.
    let text = std::str::from_utf8(value).map_err(|_| not_text(what))?;
    Ok(Some(Secret::named_if(name, text)))
}

/// The name of a known value, its key, or a `TypeError` where that is not
/// UTF-8.
fn name_of(key: &ArrayKey<'_>) -> Result<String, PhpException> {
    String::from_utf8(crate::keys::key_bytes(key))
        .map_err(|_| not_text("the name of a known value"))
}

/// The bytes of one value, read where they are, so the value is copied only
/// into the secret that holds it, or a `TypeError` where it has no text.
pub(super) fn text(value: &Zval) -> Result<Cow<'_, [u8]>, PhpException> {
    Ok(match php::bytes(value) {
        Some(bytes) => Cow::Borrowed(bytes),
        None => Cow::Owned(php::text(value)?),
    })
}

/// That `what` is not UTF-8, which is all the engine's rules are made of.
pub(super) fn not_text(what: &str) -> PhpException {
    crate::failure::type_error(format!(
        "{what} is not UTF-8, which the engine's rules cannot look for"
    ))
}
