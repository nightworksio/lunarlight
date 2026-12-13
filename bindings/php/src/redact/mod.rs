//! `Lunarlight\Native\Redact\…` and `Lunarlight\Redact\…`: the component,
//! over the bridge's `redact`.
//!
//! `Keys`, `Shape`, `Report`, `Redactor`, `Stream`, `Gate`, `Alike` and
//! `Spelling` take and give what the crate's types of the same names do.
//! A rule that cannot be made is an `InvalidRule`, of the same kind in every
//! language, a value of more values than are read a `TooMany`, and a text
//! the gate finds a secret in a `Leak`; one it finds none in is `Checked`.
//!
//! `TooMany`, `InvalidRule`, `Leak`, `Checked` and `Checksum` are named
//! `Lunarlight\Redact\…`, as an application catches and names them
//! whichever build it runs.
//!
//! `Keys` and `Shape` hold what the bridge's rules write of them, and a
//! redactor is made of those rules.

mod alike;
mod checked;
mod checksum;
mod gate;
mod redactor;
mod refused;
mod spelling;
mod value;

use std::collections::BTreeMap;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, ZendObject};
use ext_php_rs::zend::{ClassEntry, ce};
use lunarlight_bridge::Failure;
use lunarlight_bridge::redact as bridge;
use serde_json::{Map, Value, json};

use crate::failure::refused;
use crate::json;
use crate::thrown::registered;

pub(crate) use alike::Alike;
pub(crate) use checked::Checked;
pub(crate) use checksum::Checksum;
pub(crate) use gate::Gate;
pub(crate) use redactor::{Redactor, Stream};
pub(crate) use refused::{InvalidRule, Leak, TooMany};
pub(crate) use spelling::Spelling;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .class::<TooMany>()
        .class::<InvalidRule>()
        .class::<Leak>()
        .class::<Checked>()
        .enumeration::<Checksum>()
        .class::<Keys>()
        .class::<Shape>()
        .class::<Report>()
        .class::<Redactor>()
        .class::<Stream>()
        .class::<Gate>()
        .class::<Alike>()
        .class::<Spelling>()
}

/// The `InvalidRule` for a rule that cannot be made, in the engine's
/// words.
fn invalid(failure: Failure) -> PhpException {
    InvalidRule::thrown(failure)
}

/// The keys whose value is removed whatever it contains, as the pieces of
/// the bridge's rules, in the order they were put together.
#[php_class]
#[php(name = "Lunarlight\\Native\\Redact\\Keys")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Keys(Vec<Value>);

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
}

/// Text that only a credential is written as, as a pattern.
#[php_class]
#[php(name = "Lunarlight\\Native\\Redact\\Shape")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Shape {
    /// The shape as the bridge's rules write it.
    rule: Value,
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
    ) -> PhpResult<Self> {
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
    pub fn segment_after(name: &str, prefix: &str) -> PhpResult<Self> {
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
    pub fn standard() -> PhpResult<Vec<Self>> {
        let names = bridge::standard().map_err(invalid)?;
        let names: Vec<String> = json::typed(names)?;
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
#[php(name = "Lunarlight\\Native\\Redact\\Report")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
#[php(implements(ce = ce::countable, stub = "\\Countable"))]
#[php(implements(ce = json_serializable, stub = "\\JsonSerializable"))]
#[derive(Default)]
pub struct Report(BTreeMap<String, u64>);

#[php_impl]
impl Report {
    /// An empty report.
    pub fn __construct() -> Self {
        Self::default()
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
    pub fn to_array(&self) -> PhpResult<ZBox<ZendHashTable>> {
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
    pub fn json_serialize(&self) -> PhpResult<ZBox<ZendObject>> {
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
            let beyond = count.saturating_sub(before);
            if beyond > 0 {
                *self.0.entry(rule.clone()).or_default() += beyond;
            }
        }
    }
}

// SAFETY: the declaration is the one ext/json exports, which is part of
// every PHP this extension builds against: json cannot be left out of PHP 8.
unsafe extern "C" {
    static php_json_serializable_ce: *mut ClassEntry;
}

/// `JsonSerializable`, which ext/json registers before any extension that is
/// loaded with `extension=` starts, and which `json_encode` asks a value for
/// what to write through.
pub(crate) fn json_serializable() -> &'static ClassEntry {
    // SAFETY: a static that ext/json sets when it starts, before this
    // extension starts, and never after. It points at the interface ext/json
    // registered, which lives until PHP shuts down: `registered` asks that.
    unsafe { registered(php_json_serializable_ce) }
}
