//! `Lunarlight\Native\Redact\…`: the classes of `nightworksio/lunarlight-redact`,
//! over the bridge's `redact`.
//!
//! `Keys`, `Shape`, `Report`, `Redactor`, `Stream`, `Gate`, `Alike` and
//! `Spelling` take and give what the package's classes of the same names do.
//! A rule that cannot be made is the package's `InvalidRule`, of the same
//! kind. `Keys` and `Shape` hold what the bridge's rules write of them, and
//! a redactor is made of those rules.

mod alike;
mod gate;
mod redactor;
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
use serde_json::{Value, json};

use crate::{failure, json};

pub(crate) use alike::Alike;
pub(crate) use gate::Gate;
pub(crate) use redactor::{Redactor, Stream};
pub(crate) use spelling::Spelling;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .class::<Keys>()
        .class::<Shape>()
        .class::<Report>()
        .class::<Redactor>()
        .class::<Stream>()
        .class::<Gate>()
        .class::<Alike>()
        .class::<Spelling>()
}

/// The package's exception for a rule that cannot be made, with the
/// message the package gives it, from what the bridge's failure says it is
/// about.
fn invalid(failure: &Failure) -> PhpException {
    const CLASS: &str = "Lunarlight\\Redact\\InvalidRule";
    let said = |name: &str| {
        failure
            .detail
            .get(name)
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    let made = match failure.kind {
        "marker" => failure::call(&format!("{CLASS}::marker"), vec![&said("marker")]),
        "pattern" => failure::call(
            &format!("{CLASS}::pattern"),
            vec![&said("name"), &said("reason")],
        ),
        "known" => failure::call(&format!("{CLASS}::known"), vec![]),
        // A reason the package has no case for yet is still a refusal, so
        // it is thrown as one PHP knows, with the sentence the error gives.
        _ => Err(failure::failed(
            "the redaction rules cannot be made",
            &failure.message,
        )),
    };
    failure::thrown_or(made)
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
    /// the name of the package's `Checksum`, only where what would be
    /// removed starts with a value that holds to it.
    ///
    /// # Errors
    ///
    /// The package's `InvalidRule` where a pattern cannot be read.
    pub fn __construct(
        name: &str,
        pattern: &str,
        proof: Option<&str>,
        checksum: Option<&str>,
    ) -> PhpResult<Self> {
        let mut rule = json!({ "name": name, "pattern": pattern });
        if let Value::Object(fields) = &mut rule {
            let given = [("proof", proof), ("checksum", checksum)];
            for (field, value) in given {
                if let Some(value) = value {
                    fields.insert(field.to_owned(), json!(value));
                }
            }
        }
        bridge::check_shape(&rule.to_string()).map_err(|failure| invalid(&failure))?;
        Ok(Self {
            rule,
            name: name.to_owned(),
        })
    }

    /// The shapes that ship, for a list that adds to them or leaves some out.
    ///
    /// # Errors
    ///
    /// The package's `InvalidRule`, which none of them is.
    pub fn standard() -> PhpResult<Vec<Self>> {
        let names = bridge::standard().map_err(|failure| invalid(&failure))?;
        let names: Vec<String> = serde_json::from_str(&names).map_err(json::unreadable)?;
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
/// loaded with `extension=` starts.
fn json_serializable() -> &'static ClassEntry {
    // SAFETY: a static that ext/json sets when it starts, and never after.
    let entry = unsafe { php_json_serializable_ce };
    // SAFETY: ext/json is started before this extension, so the class entry
    // is set, and it lives as long as PHP does.
    unsafe { &*entry }
}
