//! `Lunarlight\Redact\…`: the component, over the bridge's `redact`.
//!
//! `Keys`, `Shape`, `Rules`, `Report`, `Redactor`, `Stream`, `Sighting`,
//! `Gate`, `Alike`, `Difference`, `Learned` and `Spelling` take and give what the crate's
//! types of the same names do, and `Reference` what its `reference` module
//! does.
//! A rule that cannot be made is an `InvalidRule`, of the same kind in every
//! language, a value of more values than are read a `TooMany`, and a text
//! the gate finds a secret in a `Leak`; one it finds none in is `Checked`.
//!
//! `Keys` and `Shape` hold what the bridge's rules write of them, `Rules`
//! are written of those, and a redactor is made of them. A value a
//! redactor knows, and one a gate looks for, is lent to the bridge as a
//! secret handle beside them, which the rules name by its place: none is
//! written into their JSON.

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
use lunarlight_bridge::Failure;
use lunarlight_bridge::redact as bridge;
use serde_json::{Map, Value, json};

use crate::bridged;
use crate::entries::json_serializable;
use crate::failure::refused;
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
fn invalid(failure: Failure) -> PhpException {
    InvalidRule::thrown(failure)
}

/// The keys whose value is removed whatever it contains, as the pieces of
/// the bridge's rules, in the order they were put together.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Keys")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Keys(pub(crate) Vec<Value>);

impl Keys {
    /// These keys, and the piece `piece`.
    fn with(&self, piece: Value) -> Self {
        let mut pieces = self.0.clone();
        pieces.push(piece);
        Self(pieces)
    }
}

#[php_impl]
impl Keys {
    /// No keys, for a set of one's own.
    pub fn none() -> Self {
        Self(Vec::new())
    }

    /// The keys whose value is a credential.
    pub fn credentials() -> Self {
        Self::none().with(json!({ "set": "credentials" }))
    }

    /// The keys whose value is private content rather than a credential.
    pub fn private_content() -> Self {
        Self::none().with(json!({ "set": "private_content" }))
    }

    /// The keys that name a credential in an application's configuration.
    pub fn settings() -> Self {
        Self::none().with(json!({ "set": "settings" }))
    }

    /// These keys, and each of `names`.
    pub fn named(&self, names: &[String]) -> Self {
        self.with(json!({ "named": names }))
    }

    /// These keys, and every key that has one of `words` anywhere in it.
    pub fn holding(&self, words: &[String]) -> Self {
        self.with(json!({ "holding": words }))
    }

    /// These keys, and every key that ends with one of `endings`.
    pub fn ending(&self, endings: &[String]) -> Self {
        self.with(json!({ "ending": endings }))
    }

    /// These keys and the `others`.
    pub fn and(&self, others: &Keys) -> Self {
        let mut pieces = self.0.clone();
        pieces.extend(others.0.iter().cloned());
        Self(pieces)
    }

    /// Whether one of these is `key`: whether that name alone says that what
    /// is under it is to be removed, compared as a redactor of them compares
    /// a key. The value is not asked.
    pub fn holds(&self, key: &str) -> Result<bool, PhpException> {
        bridge::holds(&json!(self.0).to_string(), key).map_err(invalid)
    }
}

/// Text that only a credential is written as, as a pattern.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Shape")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Shape {
    /// The shape as the bridge's rules write it.
    pub(crate) rule: Value,
    name: String,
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
        let given = [("proof", proof), ("checksum", checksum)];
        let given = given
            .into_iter()
            .filter_map(|(field, value)| Some((field.to_owned(), json!(value?))));
        let rule = [("name", name), ("pattern", pattern)]
            .map(|(field, value)| (field.to_owned(), json!(value)));
        let rule = Value::Object(Map::from_iter(rule.into_iter().chain(given)));
        // What is written of the shape is texts, which the bridge reads, so
        // a request it refuses names a checksum there is none of.
        bridge::check_shape(&rule.to_string()).map_err(|failure| match failure.kind {
            Failure::REQUEST => refused(&failure),
            _ => invalid(failure),
        })?;
        Ok(Self {
            rule,
            name: name.to_owned(),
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
        let rule = json!({ "name": name, "after": prefix });
        bridge::check_shape(&rule.to_string()).map_err(invalid)?;
        Ok(Self {
            rule,
            name: name.to_owned(),
        })
    }

    /// The shapes that ship, for a list that adds to them or leaves some out.
    ///
    /// # Errors
    ///
    /// An `InvalidRule`, which none of them is.
    pub fn standard() -> Result<Vec<Self>, PhpException> {
        let names = bridge::standard().map_err(invalid)?;
        let names: Vec<String> = bridged::typed(names)?;
        Ok(names
            .into_iter()
            .enumerate()
            .map(|(standard, name)| Self {
                rule: json!({ "standard": standard }),
                name,
            })
            .collect())
    }

    /// What a report calls it.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.name.clone()
    }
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

/// What the bridge reported fired, each rule with its count.
type Fired = BTreeMap<String, u64>;

impl Report {
    /// Adds what `fired` counted.
    fn add(&mut self, fired: &Fired) {
        for (rule, count) in fired {
            *self.0.entry(rule.clone()).or_default() += count;
        }
    }

    /// Adds what `fired` counted beyond what `already` did.
    fn add_beyond(&mut self, fired: &Fired, already: &Fired) {
        for (rule, count) in fired {
            let before = already.get(rule).copied().unwrap_or_default();
            if let Some(beyond) = NonZeroU64::new(count.saturating_sub(before)) {
                *self.0.entry(rule.clone()).or_default() += beyond.get();
            }
        }
    }
}
