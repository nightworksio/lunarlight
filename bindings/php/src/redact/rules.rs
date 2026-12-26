//! `Lunarlight\Redact\Rules`: a redactor's rules, written by the bridge's
//! `Writing` from what PHP hands, each value held as a secret.

use std::borrow::Cow;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ArrayKey, ZendHashTable, Zval};
use lunarlight_bridge::redact::MARKER;
use lunarlight_bridge::redact::written::{Writing, Written};
use serde_json::json;

use super::{Keys, Shape};
use crate::php;

/// The rules a `Redactor` is made of, and a `Learned` beside what it
/// learns: one shape for both. They are written when they are made, so a
/// value that is none is refused here. A dump shows the marker and how many
/// values they hold, and none of them.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Rules")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Rules(Written);

#[php_impl]
impl Rules {
    /// The rules of the keys and the shapes given, and of everything that
    /// ships where one is left out. A known value is named by its key where
    /// that is text, a list of them by its key whatever that is, and an
    /// empty one is left out; with `named_known`, each is written as
    /// `[REDACTED:NAME]` where its name can be shown. A name under a key of
    /// `references` is left, and each of `handed`, shown to a person on
    /// purpose, is left where it stands alone.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a shape, a known value or a value handed is not
    /// one, or where a known value, its name or a value handed is not UTF-8.
    /// A rule the engine cannot make is refused where a redactor is made of
    /// them, as an `InvalidRule`.
    #[php(
        defaults(marker = MARKER, named_known = false),
        sensitive(known, handed)
    )]
    pub fn __construct(
        marker: &str,
        keys: Option<&Keys>,
        shapes: Option<&ZendHashTable>,
        known: Option<&ZendHashTable>,
        named_known: bool,
        references: Option<&Keys>,
        handed: Option<&ZendHashTable>,
    ) -> Result<Self, PhpException> {
        let mut writing = Writing::new(marker, named_known);
        if let Some(keys) = keys {
            writing.keys(json!(keys.0));
        }
        if let Some(shapes) = shapes {
            writing.shapes(shapes.values().map(shape).collect::<Result<_, _>>()?);
        }
        if let Some(keys) = references {
            writing.references(json!(keys.0));
        }
        for (key, given) in known.into_iter().flat_map(ZendHashTable::iter) {
            // A list is every value of one name, and the key is that name
            // whatever it is: PHP keys an array by `7` where it is given the
            // name `'7'`.
            let (values, name) = match given.array() {
                Some(values) => (values.values().collect(), Some(name_of(&key)?)),
                None if matches!(key, ArrayKey::Long(_)) => (vec![given], None),
                None => (vec![given], Some(name_of(&key)?)),
            };
            for value in values {
                writing
                    .known(&text(value)?, name.as_deref())
                    .map_err(|_| not_text("a known value"))?;
            }
        }
        for given in handed.into_iter().flat_map(ZendHashTable::values) {
            writing
                .handed(&text(given)?)
                .map_err(|_| not_text("a value handed"))?;
        }
        Ok(Self(writing.written()))
    }

    /// The same rules, each marker drawn from its value with `key`, of any
    /// bytes, in place of a key they had. One too short is refused where a
    /// redactor is made of them, as an `InvalidRule`.
    #[php(sensitive(key))]
    pub fn with_marker_key(&self, key: BinarySlice<u8>) -> Self {
        Self(self.0.with_marker_key(key.into()))
    }

    /// What a dump shows of them: the marker, and how many known values
    /// and values handed they hold, and none of those.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("marker", self.0.marker())?;
        shown.insert("known", crate::number::whole(self.0.known()))?;
        shown.insert("handed", crate::number::whole(self.0.handed()))?;
        Ok(shown)
    }
}

impl Rules {
    /// What `make` makes of `rules`, or of the rules of everything that
    /// ships where they are left out.
    ///
    /// # Errors
    ///
    /// What `make` refuses.
    pub(super) fn given<T>(
        rules: Option<&Self>,
        make: impl FnOnce(&Written) -> Result<T, PhpException>,
    ) -> Result<T, PhpException> {
        match rules {
            Some(rules) => make(&rules.0),
            None => make(&Written::shipped()),
        }
    }
}

/// The rule `shape` is, or a `TypeError` where it is no `Shape`.
fn shape(shape: &Zval) -> Result<serde_json::Value, PhpException> {
    let shape = shape.extract::<ClassRef<Shape>>();
    let shape = shape.ok_or_else(|| crate::failure::type_error("a shape was expected"))?;
    Ok(shape.rule.clone())
}

/// The name of a known value, its key, or a `TypeError` where that is not
/// UTF-8.
fn name_of(key: &ArrayKey<'_>) -> Result<String, PhpException> {
    String::from_utf8(crate::keys::key_bytes(key))
        .map_err(|_| not_text("the name of a known value"))
}

/// The bytes of one value, read where they are, so the value is copied only
/// into the secret that holds it, or a `TypeError` where it has no text.
fn text(value: &Zval) -> Result<Cow<'_, [u8]>, PhpException> {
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
