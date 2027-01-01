//! `Lunarlight\Redact\Rules`: a redactor's rules, the crate's keys and
//! shapes and each value from what PHP hands, held as the crate's secret.

use std::borrow::Cow;
use std::num::NonZeroUsize;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ArrayKey, ZendHashTable, Zval};
use lunarlight_redact::{Builder, MarkerKey, RuleError};
use lunarlight_secret::{REDACTED as MARKER, Secret};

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

/// Rules written value by value, as they are read from PHP's arguments: the
/// marker, the keys and the shapes, each known value and value handed, and
/// the key markers are drawn with. An empty value is left out, as it stands
/// for every place; one that is not UTF-8 is refused, as the engine looks
/// for text, and read lossily it would be looked for as another value and
/// never found, so the credential would stay in every line.
#[derive(Clone)]
pub(super) struct Written {
    marker: String,
    named_known: bool,
    keys: Option<lunarlight_redact::Keys>,
    shapes: Option<Vec<lunarlight_redact::Shape>>,
    references: Option<lunarlight_redact::Keys>,
    known: Vec<Secret<String>>,
    /// Each text written in place of some known values, and those.
    replaced: Vec<(String, Vec<Secret<String>>)>,
    /// The fewest characters of a known value that is looked for.
    shortest_known: Option<NonZeroUsize>,
    handed: Vec<Secret<String>>,
    marker_key: Option<Secret<Vec<u8>>>,
}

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
        defaults(marker = MARKER, namedKnown = false),
        sensitive(known, handed)
    )]
    pub fn __construct(
        marker: &str,
        keys: Option<&Keys>,
        shapes: Option<&ZendHashTable>,
        known: Option<&ZendHashTable>,
        namedKnown: bool,
        references: Option<&Keys>,
        handed: Option<&ZendHashTable>,
    ) -> Result<Self, PhpException> {
        let mut writing = Written::new(marker, namedKnown);
        writing.keys = keys.map(|keys| keys.engine().clone());
        if let Some(shapes) = shapes {
            writing.shapes = Some(shapes.values().map(shape).collect::<Result<_, _>>()?);
        }
        writing.references = references.map(|keys| keys.engine().clone());
        if let Some(known) = known {
            writing.known = knowing(known)?;
        }
        for given in handed.into_iter().flat_map(ZendHashTable::values) {
            let value = held(&text(given)?, None, "a value handed")?;
            writing.handed.extend(value);
        }
        Ok(Self(writing))
    }

    /// The same rules, each marker drawn from its value with `key`, of any
    /// bytes, in place of a key they had. One too short is refused where a
    /// redactor is made of them, as an `InvalidRule`.
    #[php(sensitive(key))]
    pub fn with_marker_key(&self, key: BinarySlice<u8>) -> Self {
        let key: &[u8] = key.into();
        Self(Written {
            marker_key: Some(Secret::new(key.to_vec())),
            ..self.0.clone()
        })
    }

    /// The same rules, and each value of `known`, listed as the constructor
    /// takes them, replaced by `replacement` in place of the marker, as
    /// written. A value listed without one too goes as this says. A text no
    /// redactor can write is refused where one is made of them, as an
    /// `InvalidRule`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a known value is none, or one or its name is not
    /// UTF-8.
    #[php(sensitive(known))]
    pub fn with_known_as(
        &self,
        replacement: &str,
        known: &ZendHashTable,
    ) -> Result<Self, PhpException> {
        let mut writing = self.0.clone();
        writing
            .replaced
            .push((replacement.to_owned(), knowing(known)?));
        Ok(Self(writing))
    }

    /// The same rules, looking for no known value of fewer characters than
    /// `shortest`. Such a value is shown wherever it is written: the
    /// redactor's `leftOut()` names each.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `shortest` is below 1.
    pub fn with_shortest_known(&self, shortest: i64) -> Result<Self, PhpException> {
        let least = usize::try_from(shortest).ok().and_then(NonZeroUsize::new);
        let least = least.ok_or_else(|| {
            crate::failure::value_error("the shortest known value is of 1 character or more")
        })?;
        Ok(Self(Written {
            shortest_known: Some(least),
            ..self.0.clone()
        }))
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
        let replaced = self.0.replaced.iter().map(|(_, known)| known.len());
        let known = self.0.known.len().saturating_add(replaced.sum());
        shown.insert("known", crate::number::whole(known))?;
        shown.insert("handed", crate::number::whole(self.0.handed.len()))?;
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
            None => make(&Written::new(MARKER, false)),
        }
    }
}

impl Written {
    /// Rules writing `marker`, each known value by its name where
    /// `named_known` says, and of every key and shape that ships until they
    /// are given.
    fn new(marker: &str, named_known: bool) -> Self {
        Self {
            marker: marker.to_owned(),
            named_known,
            keys: None,
            shapes: None,
            references: None,
            known: Vec::new(),
            replaced: Vec::new(),
            shortest_known: None,
            handed: Vec::new(),
            marker_key: None,
        }
    }

    /// What a redactor of them writes in place of what it removes.
    pub(super) fn marker(&self) -> &str {
        &self.marker
    }

    /// Whether they hand a value, which is a redactor's alone.
    pub(super) const fn hands(&self) -> bool {
        !self.handed.is_empty()
    }

    /// The crate's builder of them, before a redactor is made of it: a
    /// marker it cannot have is refused only then.
    ///
    /// # Errors
    ///
    /// A `RuleError` of kind `marker_key` for a key too short to draw
    /// markers with.
    pub(super) fn builder(&self) -> Result<Builder, RuleError> {
        let mut builder = lunarlight_redact::Redactor::builder()
            .named_known(self.named_known)
            .marker(&self.marker);
        if let Some(keys) = &self.keys {
            builder = builder.keys(keys.clone());
        }
        if let Some(references) = &self.references {
            builder = builder.references(references.clone());
        }
        if let Some(shapes) = &self.shapes {
            builder = builder.shapes(shapes.clone());
        }
        if let Some(key) = &self.marker_key {
            builder = builder.marker_key(MarkerKey::new(key.clone())?);
        }
        if let Some(shortest) = self.shortest_known {
            builder = builder.shortest_known(shortest);
        }
        let builder = builder.known(self.known.clone());
        let replaced = self.replaced.iter().cloned();
        Ok(replaced.fold(builder, |builder, (replacement, known)| {
            builder.known_as(&replacement, known)
        }))
    }

    /// The redactor of them, which leaves each value handed where it
    /// stands alone.
    ///
    /// # Errors
    ///
    /// A `RuleError` of the kind of the rule that cannot be made.
    pub(super) fn redactor(&self) -> Result<lunarlight_redact::Redactor, RuleError> {
        self.builder()?.build()?.handing(&self.handed)
    }
}

/// The values `known` lists as secrets, each named by its key where that is a
/// name, and no empty one.
///
/// # Errors
///
/// A `TypeError` where one is none, or one or its name is not UTF-8.
fn knowing(known: &ZendHashTable) -> Result<Vec<Secret<String>>, PhpException> {
    let mut secrets = Vec::new();
    for (key, given) in known {
        // A list is every value of one name, and the key is that name whatever it
        // is: PHP keys an array by `7` where it is given the name `'7'`.
        let (values, name) = match given.array() {
            Some(values) => (values.values().collect(), Some(name_of(&key)?)),
            None if matches!(key, ArrayKey::Long(_)) => (vec![given], None),
            None => (vec![given], Some(name_of(&key)?)),
        };
        for value in values {
            secrets.extend(held(&text(value)?, name.as_deref(), "a known value")?);
        }
    }
    Ok(secrets)
}

/// The crate's shape `shape` holds, or a `TypeError` where it is no
/// `Shape`.
fn shape(shape: &Zval) -> Result<lunarlight_redact::Shape, PhpException> {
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
fn held(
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
