//! `Lunarlight\Native\Redact\…`: the classes of `nightworksio/lunarlight-redact`,
//! over `lunarlight-redact`.
//!
//! `Keys`, `Shape`, `Report`, `Redactor`, `Stream`, `Gate`, `Alike` and
//! `Spelling` take and give what the package's classes of the same names do.
//! A rule that cannot be made is the package's `InvalidRule`, of the same
//! kind.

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
use lunarlight_redact::RuleError;

use crate::failure;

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
/// message the package gives it.
fn invalid(error: &RuleError) -> PhpException {
    const CLASS: &str = "Lunarlight\\Redact\\InvalidRule";
    let made = match error {
        RuleError::Marker { marker } => failure::call(&format!("{CLASS}::marker"), vec![marker]),
        RuleError::Pattern { name, reason } => {
            failure::call(&format!("{CLASS}::pattern"), vec![name, reason])
        }
        RuleError::Known => failure::call(&format!("{CLASS}::known"), vec![]),
        // A reason the package has no case for yet is still a refusal, so
        // it is thrown as one PHP knows, with the sentence the error gives.
        _ => Err(failure::failed("the redaction rules cannot be made", error)),
    };
    match made {
        Ok(exception) => failure::throw(exception),
        Err(failed) => failed,
    }
}

/// The keys whose value is removed whatever it contains.
#[php_class]
#[php(name = "Lunarlight\\Native\\Redact\\Keys")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Keys(lunarlight_redact::Keys);

#[php_impl]
impl Keys {
    /// No keys, for a set of one's own.
    pub fn none() -> Self {
        Self(lunarlight_redact::Keys::none())
    }

    /// The keys whose value is a credential.
    pub fn credentials() -> Self {
        Self(lunarlight_redact::Keys::credentials())
    }

    /// The keys whose value is private content rather than a credential.
    pub fn private_content() -> Self {
        Self(lunarlight_redact::Keys::private_content())
    }

    /// The keys that name a credential in an application's configuration.
    pub fn settings() -> Self {
        Self(lunarlight_redact::Keys::settings())
    }

    /// These keys, and each of `names`.
    pub fn named(&self, names: &[String]) -> Self {
        Self(self.0.clone().named(&words(names)))
    }

    /// These keys, and every key that has one of `words` anywhere in it.
    pub fn holding(&self, words: &[String]) -> Self {
        Self(self.0.clone().holding(&self::words(words)))
    }

    /// These keys, and every key that ends with one of `endings`.
    pub fn ending(&self, endings: &[String]) -> Self {
        Self(self.0.clone().ending(&words(endings)))
    }

    /// These keys and the `others`.
    pub fn and(&self, others: &Keys) -> Self {
        Self(self.0.clone().and(others.0.clone()))
    }
}

fn words(words: &[String]) -> Vec<&str> {
    words.iter().map(String::as_str).collect()
}

/// Text that only a credential is written as, as a pattern.
#[php_class]
#[php(name = "Lunarlight\\Native\\Redact\\Shape")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Shape(lunarlight_redact::Shape);

#[php_impl]
impl Shape {
    /// The shape `name`, matched by `pattern`, and with a `proof`, only
    /// where that is found in what would be removed.
    ///
    /// # Errors
    ///
    /// The package's `InvalidRule` where a pattern cannot be read.
    pub fn __construct(name: &str, pattern: &str, proof: Option<&str>) -> PhpResult<Self> {
        let shape =
            lunarlight_redact::Shape::new(name, pattern).map_err(|error| invalid(&error))?;
        let shape = match proof {
            Some(proof) => shape.proven_by(proof).map_err(|error| invalid(&error))?,
            None => shape,
        };
        Ok(Self(shape))
    }

    /// The shapes that ship, for a list that adds to them or leaves some out.
    ///
    /// # Errors
    ///
    /// The package's `InvalidRule`, which none of them is.
    pub fn standard() -> PhpResult<Vec<Self>> {
        let shapes = lunarlight_redact::Shape::standard().map_err(|error| invalid(&error))?;
        Ok(shapes.into_iter().map(Self).collect())
    }

    /// What a report calls it.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.0.name().to_owned()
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
            let beyond = count.saturating_sub(already.count(rule));
            if beyond > 0 {
                *self.0.entry(rule.to_owned()).or_default() += beyond;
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
