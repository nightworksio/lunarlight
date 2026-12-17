//! `Lunarlight\Redact\Rules`: what a redactor's rules are written of, its
//! shapes, and the values it knows and hands, each lent to the bridge as a
//! secret.

use std::borrow::Cow;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ArrayKey, ZendHashTable, Zval};
use lunarlight_bridge::redact as bridge;
use lunarlight_bridge::secret::Secret as Known;
use serde_json::{Map, Value, json};

use super::{Keys, Shape};
use crate::bridged::Lent;
use crate::php;

/// What stands in place of what is removed, unless another is given: the
/// bridge's, which is the engine's own default.
const MARKER: &str = bridge::MARKER;

/// The rules a `Redactor` is made of, and a `Learned` beside what it
/// learns: one shape for both, as the engine takes one. They are written
/// when they are made, so a rule that is no rule is refused here, and each
/// known value and each value handed is held as a secret the bridge is
/// lent. A dump shows the marker and how many values each holds, and none
/// of them.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Rules")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Rules {
    /// What a redactor of them writes in place of what it removes.
    marker: String,
    /// The rules as the bridge reads them, which name each value by its
    /// place.
    written: String,
    /// The known values and the values handed, in their places.
    lent: Lent<'static>,
    /// How many known values they hold.
    known: usize,
    /// How many values handed they hold.
    handed: usize,
}

#[php_impl]
impl Rules {
    /// The rules of the keys and the shapes given, and of everything that
    /// ships where one is left out. A known value is named by its key where
    /// that is text, a list of them is named by its key whatever that is,
    /// and an empty one is left out. With `named_known`, each known value is
    /// written as `[REDACTED:NAME]` where its name can be shown.
    ///
    /// With `references`, a secret's name under one of those keys is left,
    /// and a marker `[REDACTED:NAME]` that names one, where the name is
    /// words of capitals and digits joined by `_`. Each of `handed`, values
    /// shown to a person on purpose, is left where it stands alone, and an
    /// empty one is left out.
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
        marker: String,
        keys: Option<&Keys>,
        shapes: Option<&ZendHashTable>,
        known: Option<&ZendHashTable>,
        named_known: bool,
        references: Option<&Keys>,
        handed: Option<&ZendHashTable>,
    ) -> PhpResult<Self> {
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
        let known = self::known(known, &mut lent)?;
        let counted = known.len();
        rules.insert("known".to_owned(), json!(known));
        if let Some(references) = references {
            rules.insert("references".to_owned(), json!(references.0));
        }
        let handed = self::handed(handed, &mut lent)?;
        let handed_count = handed.len();
        rules.insert("handed".to_owned(), json!(handed));
        Ok(Self {
            marker,
            written: Value::Object(rules).to_string(),
            lent,
            known: counted,
            handed: handed_count,
        })
    }

    /// What a dump shows of them: the marker, and how many known values
    /// and values handed they hold, and none of those.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> PhpResult<ZBox<ZendHashTable>> {
        let mut shown = ZendHashTable::new();
        shown.insert("marker", self.marker.as_str())?;
        shown.insert("known", crate::number::whole(self.known))?;
        shown.insert("handed", crate::number::whole(self.handed))?;
        Ok(shown)
    }
}

impl Rules {
    /// The rules of everything that ships, writing the engine's marker:
    /// what a redactor made of no rules is made of.
    ///
    /// # Errors
    ///
    /// None in practice: no value is handed to be refused.
    fn shipped() -> PhpResult<Self> {
        Self::__construct(MARKER.to_owned(), None, None, None, false, None, None)
    }

    /// What `make` makes of `rules`, or of the rules of everything that
    /// ships where they are left out.
    ///
    /// # Errors
    ///
    /// What `make` refuses.
    pub(super) fn given<T>(
        rules: Option<&Self>,
        make: impl FnOnce(&Self) -> PhpResult<T>,
    ) -> PhpResult<T> {
        match rules {
            Some(rules) => make(rules),
            None => make(&Self::shipped()?),
        }
    }

    /// What a redactor of them writes in place of what it removes.
    pub(super) fn marker(&self) -> &str {
        &self.marker
    }

    /// The rules as the bridge reads them.
    pub(super) fn written(&self) -> &str {
        &self.written
    }

    /// Each value they hold, in its place, as the bridge is lent them.
    pub(super) fn lent(&self) -> Vec<&Known> {
        self.lent.all()
    }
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
