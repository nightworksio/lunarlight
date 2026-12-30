//! `Lunarlight\Redact\…`: the component, over the crate's own types.
//!
//! `Keys`, `Shape`, `Rules`, `Report`, `Redactor`, `Stream`, `Sighting`,
//! `Gate`, `Alike`, `Difference`, `Learned` and `Spelling` take and give
//! what the crate's types of the same names do, and `Reference` what its
//! `reference` module does. A rule that cannot be made is an `InvalidRule`, of the same kind in every
//! language, a value of more values than are read a `TooMany`, and a text
//! the gate finds a secret in a `Leak`; one it finds none in is `Checked`.
//!
//! `Keys` and `Shape` hold the crate's keys and shape, `Rules` hold them and
//! each value a redactor knows as the crate's secret, and a redactor is
//! made of them by the crate's builder: no value is written into JSON on
//! its way there.

mod alike;
mod checked;
mod checksum;
mod gate;
mod learned;
mod redactor;
mod reference;
mod refused;
mod rules;
mod sighting;
mod spelling;
mod value;

use std::collections::BTreeMap;
use std::num::NonZeroU64;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, ZendObject};
use ext_php_rs::zend::ce;
use lunarlight_redact::{Checksum as Sum, RuleError};
#[cfg(feature = "cassette")]
use serde_json::Map;
use serde_json::{Value, json};

use crate::entries::json_serializable;
use crate::failure;
use crate::identity::Classes;

pub(crate) use alike::{Alike, Difference};
pub(crate) use checked::Checked;
pub(crate) use checksum::Checksum;
pub(crate) use gate::Gate;
pub(crate) use learned::Learned;
pub(crate) use redactor::{Redactor, Stream};
pub(crate) use reference::Reference;
pub(crate) use refused::{InvalidRule, Leak, TooMany};
pub(crate) use rules::Rules;
pub(crate) use sighting::Sighting;
pub(crate) use spelling::Spelling;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .identity_class::<TooMany>()
        .identity_class::<InvalidRule>()
        .identity_class::<Leak>()
        .identity_class::<Checked>()
        .enumeration::<Checksum>()
        .identity_class::<Keys>()
        .identity_class::<Shape>()
        .identity_class::<Rules>()
        .identity_class::<Report>()
        .identity_class::<Redactor>()
        .identity_class::<Stream>()
        .identity_class::<Sighting>()
        .identity_class::<Gate>()
        .identity_class::<Alike>()
        .identity_class::<Difference>()
        .identity_class::<Learned>()
        .identity_class::<Spelling>()
        .identity_class::<Reference>()
}

/// The `InvalidRule` for a rule that cannot be made, in the engine's
/// words.
fn invalid(error: RuleError) -> PhpException {
    InvalidRule::thrown(error)
}

/// The words of `words`, as the crate's keys take them.
fn words(words: &[String]) -> Vec<&str> {
    words.iter().map(String::as_str).collect()
}

/// The keys whose value is removed whatever it contains, in the order they
/// were put together: where several hold one key, the first names it in a
/// report.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Keys")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Keys {
    engine: lunarlight_redact::Keys,
    /// The pieces a cassette's scrub writes of them.
    #[cfg(feature = "cassette")]
    pub(crate) written: Vec<Value>,
}

impl Keys {
    /// The crate's keys, which a redactor and a scrub are made with.
    pub(crate) const fn engine(&self) -> &lunarlight_redact::Keys {
        &self.engine
    }
}

/// The keys `engine`, `before` and what `piece` adds to them, which a scrub
/// writes as the pieces of `before` and `piece`.
#[cfg(feature = "cassette")]
fn grown(before: &Keys, engine: lunarlight_redact::Keys, piece: &Value) -> Keys {
    Keys {
        engine,
        written: before.written.iter().chain([piece]).cloned().collect(),
    }
}

/// The keys `engine`: a build with no scrub writes no piece of them.
#[cfg(not(feature = "cassette"))]
const fn grown(_: &Keys, engine: lunarlight_redact::Keys, _: &Value) -> Keys {
    Keys { engine }
}

#[php_impl]
impl Keys {
    /// No keys, for a set of one's own.
    pub fn none() -> Self {
        Self {
            engine: lunarlight_redact::Keys::none(),
            #[cfg(feature = "cassette")]
            written: Vec::new(),
        }
    }

    /// The keys whose value is a credential.
    pub fn credentials() -> Self {
        let keys = lunarlight_redact::Keys::credentials();
        grown(&Self::none(), keys, &json!({ "set": "credentials" }))
    }

    /// The keys whose value is private content rather than a credential.
    pub fn private_content() -> Self {
        let keys = lunarlight_redact::Keys::private_content();
        grown(&Self::none(), keys, &json!({ "set": "private_content" }))
    }

    /// The keys that name a credential in an application's configuration.
    pub fn settings() -> Self {
        let keys = lunarlight_redact::Keys::settings();
        grown(&Self::none(), keys, &json!({ "set": "settings" }))
    }

    /// These keys, and each of `names`.
    pub fn named(&self, names: &[String]) -> Self {
        let keys = self.engine.clone().named(&words(names));
        grown(self, keys, &json!({ "named": names }))
    }

    /// These keys, and every key that has one of `words` anywhere in it.
    pub fn holding(&self, words: &[String]) -> Self {
        let keys = self.engine.clone().holding(&self::words(words));
        grown(self, keys, &json!({ "holding": words }))
    }

    /// These keys, and every key that ends with one of `endings`.
    pub fn ending(&self, endings: &[String]) -> Self {
        let keys = self.engine.clone().ending(&words(endings));
        grown(self, keys, &json!({ "ending": endings }))
    }

    /// These keys and the `others`.
    pub fn and(&self, others: &Keys) -> Self {
        Self {
            engine: self.engine.clone().and(others.engine.clone()),
            #[cfg(feature = "cassette")]
            written: self
                .written
                .iter()
                .chain(&others.written)
                .cloned()
                .collect(),
        }
    }

    /// Whether one of these is `key`: whether that name alone says that what
    /// is under it is to be removed, compared as a redactor of them compares
    /// a key. The value is not asked.
    pub fn holds(&self, key: &str) -> bool {
        self.engine.holds(key)
    }
}

/// Text that only a credential is written as, as a pattern.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Shape")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Shape {
    engine: lunarlight_redact::Shape,
    /// The shape as a cassette's scrub writes it.
    #[cfg(feature = "cassette")]
    pub(crate) written: Value,
}

impl Shape {
    /// The crate's shape, which a redactor and a scrub are made with.
    pub(crate) const fn engine(&self) -> &lunarlight_redact::Shape {
        &self.engine
    }
}

#[php_impl]
impl Shape {
    /// The shape `name`, matched by `pattern`, and with a `proof`, only
    /// where that is found in what would be removed, and with a `checksum`,
    /// the value of a case of `Checksum`, only where what would be
    /// removed starts with a value that holds to it.
    ///
    /// # Errors
    ///
    /// An `InvalidRule` where a pattern cannot be read, and a `ValueError`,
    /// in the engine's words, where `checksum` is the value of no case.
    pub fn __construct(
        name: &str,
        pattern: &str,
        proof: Option<&str>,
        checksum: Option<&str>,
    ) -> Result<Self, PhpException> {
        // A checksum there is none of is refused before the pattern is
        // read, as every language refuses it.
        let sum = checksum
            .map(|named| Sum::named(named).ok_or_else(|| unknown_checksum(named)))
            .transpose()?;
        let shape = lunarlight_redact::Shape::new(name, pattern).map_err(invalid)?;
        let shape = match proof {
            Some(proof) => shape.proven_by(proof).map_err(invalid)?,
            None => shape,
        };
        let engine = match sum {
            Some(sum) => shape.checked_by(sum),
            None => shape,
        };
        #[cfg(feature = "cassette")]
        let written = {
            let given = [("proof", proof), ("checksum", checksum)];
            let given = given
                .into_iter()
                .filter_map(|(field, value)| Some((field.to_owned(), json!(value?))));
            let rule = [("name", name), ("pattern", pattern)]
                .map(|(field, value)| (field.to_owned(), json!(value)));
            Value::Object(Map::from_iter(rule.into_iter().chain(given)))
        };
        Ok(Self {
            engine,
            #[cfg(feature = "cassette")]
            written,
        })
    }

    /// The shape `name`: the segment of a URL's path that follows `prefix`,
    /// for a secret whose place is known and not its value, as the engine's
    /// `Shape::segment_after` says.
    ///
    /// # Errors
    ///
    /// An `InvalidRule` where `prefix` is empty, holds a space, a control or
    /// a character past ASCII, or is too long to read as a pattern is.
    pub fn segment_after(name: &str, prefix: &str) -> Result<Self, PhpException> {
        let engine = lunarlight_redact::Shape::segment_after(name, prefix).map_err(invalid)?;
        Ok(Self {
            engine,
            #[cfg(feature = "cassette")]
            written: json!({ "name": name, "after": prefix }),
        })
    }

    /// The shapes that ship, for a list that adds to them or leaves some out.
    ///
    /// # Errors
    ///
    /// An `InvalidRule`, which none of them is: it is thrown rather than
    /// hidden, because a shape left out in silence is a leak.
    pub fn standard() -> Result<Vec<Self>, PhpException> {
        let shapes = lunarlight_redact::Shape::standard().map_err(invalid)?;
        // A scrub names a shape that ships by its place among them.
        #[cfg(feature = "cassette")]
        let made = |(standard, engine): (usize, lunarlight_redact::Shape)| Self {
            engine,
            written: json!({ "standard": standard }),
        };
        #[cfg(not(feature = "cassette"))]
        let made = |(_, engine): (usize, lunarlight_redact::Shape)| Self { engine };
        Ok(shapes.into_iter().enumerate().map(made).collect())
    }

    /// What a report calls it.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.engine.name().to_owned()
    }
}

/// That there is no checksum `name`, naming the one it most likely meant
/// where one is near it, in the words every language refuses it in.
fn unknown_checksum(name: &str) -> PhpException {
    failure::value_error(match Sum::nearest(name) {
        Some(meant) => format!(
            "there is no checksum {name}; the nearest is {}",
            meant.name()
        ),
        None => format!("there is no checksum {name}"),
    })
}

/// Which rule fired, and how often.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Report")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(implements(ce = ce::countable, stub = "\\Countable"))]
#[php(implements(ce = json_serializable, stub = "\\JsonSerializable"))]
pub struct Report(BTreeMap<String, u64>);

/// An empty report, as its constructor makes one.
impl Default for Report {
    fn default() -> Self {
        Self::__construct()
    }
}

#[php_impl]
impl Report {
    /// An empty report.
    pub fn __construct() -> Self {
        Self(BTreeMap::new())
    }

    /// How often the rule named `rule` fired, or how many markers were
    /// written in all.
    pub fn count(&self, rule: Option<&str>) -> u64 {
        match rule {
            Some(rule) => self.0.get(rule).copied().unwrap_or_default(),
            None => self.0.values().sum(),
        }
    }

    /// Each rule that fired and how often, in the order of their names.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the array.
    pub fn to_array(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut fired = ZendHashTable::new();
        for (rule, count) in &self.0 {
            fired.insert(rule.as_str(), *count)?;
        }
        Ok(fired)
    }

    /// The rules and their counts, as an object, which JSON writes as one
    /// even where nothing fired.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the object.
    pub fn json_serialize(&self) -> Result<ZBox<ZendObject>, PhpException> {
        let mut fired = ZendObject::new_stdclass();
        for (rule, count) in &self.0 {
            fired.set_property(rule, *count)?;
        }
        Ok(fired)
    }
}

impl Report {
    /// Adds what `fired` counted.
    fn add(&mut self, fired: &lunarlight_redact::Report) {
        for (rule, count) in fired.iter() {
            *self.0.entry(rule.to_owned()).or_default() += count;
        }
    }

    /// Adds what `fired` counted beyond what `already` did.
    fn add_beyond(
        &mut self,
        fired: &lunarlight_redact::Report,
        already: &lunarlight_redact::Report,
    ) {
        for (rule, count) in fired.iter() {
            let before = already.count(rule);
            if let Some(beyond) = NonZeroU64::new(count.saturating_sub(before)) {
                *self.0.entry(rule.to_owned()).or_default() += beyond.get();
            }
        }
    }
}
