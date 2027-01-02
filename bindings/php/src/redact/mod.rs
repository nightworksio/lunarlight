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
mod given;
mod learned;
mod redactor;
mod reference;
mod refused;
mod rules;
mod sighting;
mod spelling;
mod value;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, ZendObject, Zval};
use ext_php_rs::zend::ce;
use lunarlight_redact::{Checksum as Sum, RuleError};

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
}

impl Keys {
    /// The crate's keys, which a redactor and a scrub are made with.
    pub(crate) const fn engine(&self) -> &lunarlight_redact::Keys {
        &self.engine
    }
}

#[php_impl]
impl Keys {
    /// No keys, for a set of one's own.
    pub fn none() -> Self {
        Self {
            engine: lunarlight_redact::Keys::none(),
        }
    }

    /// The keys whose value is a credential.
    pub fn credentials() -> Self {
        Self {
            engine: lunarlight_redact::Keys::credentials(),
        }
    }

    /// The keys whose value is private content rather than a credential.
    pub fn private_content() -> Self {
        Self {
            engine: lunarlight_redact::Keys::private_content(),
        }
    }

    /// The keys that name a credential in an application's configuration.
    pub fn settings() -> Self {
        Self {
            engine: lunarlight_redact::Keys::settings(),
        }
    }

    /// These keys, and each of `names`.
    pub fn named(&self, names: &[String]) -> Self {
        Self {
            engine: self.engine.clone().named(&words(names)),
        }
    }

    /// These keys, and every key that has one of `words` anywhere in it.
    pub fn holding(&self, words: &[String]) -> Self {
        Self {
            engine: self.engine.clone().holding(&self::words(words)),
        }
    }

    /// These keys, and every key that ends with one of `endings`.
    pub fn ending(&self, endings: &[String]) -> Self {
        Self {
            engine: self.engine.clone().ending(&words(endings)),
        }
    }

    /// These keys and the `others`.
    pub fn and(&self, others: &Keys) -> Self {
        Self {
            engine: self.engine.clone().and(others.engine.clone()),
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
    /// where that is found in what would be removed, or with a list of them,
    /// where each of them is, and with a `checksum`,
    /// the value of a case of `Checksum`, only where what would be
    /// removed starts with a value that holds to it.
    ///
    /// # Errors
    ///
    /// An `InvalidRule` where a pattern cannot be read, a `TypeError` where a
    /// proof is no text, and a `ValueError`, in the engine's words, where
    /// `checksum` is the value of no case.
    pub fn __construct(
        name: &str,
        pattern: &str,
        proof: Option<&Zval>,
        checksum: Option<&str>,
    ) -> Result<Self, PhpException> {
        // A checksum there is none of is refused before the pattern is
        // read, as every language refuses it.
        let sum = checksum
            .map(|named| Sum::named(named).ok_or_else(|| unknown_checksum(named)))
            .transpose()?;
        let shape = lunarlight_redact::Shape::new(name, pattern).map_err(invalid)?;
        let proofs = proofs(proof)?;
        let shape = proofs
            .iter()
            .try_fold(shape, |shape, proof| shape.proven_by(proof))
            .map_err(invalid)?;
        let engine = match sum {
            Some(sum) => shape.checked_by(sum),
            None => shape,
        };
        Ok(Self { engine })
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
        Ok(Self { engine })
    }

    /// The shapes that ship, for a list that adds to them or leaves some out.
    ///
    /// # Errors
    ///
    /// An `InvalidRule`, which none of them is: it is thrown rather than
    /// hidden, because a shape left out in silence is a leak.
    pub fn standard() -> Result<Vec<Self>, PhpException> {
        let shapes = lunarlight_redact::Shape::standard().map_err(invalid)?;
        Ok(shapes.into_iter().map(|engine| Self { engine }).collect())
    }

    /// What a report calls it.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.engine.name().to_owned()
    }
}

/// The patterns `proof` is, one or a list of them, and none where it is null.
///
/// # Errors
///
/// A `TypeError` where it is neither, or one in the list is no text.
fn proofs(proof: Option<&Zval>) -> Result<Vec<String>, PhpException> {
    let text = |one: &Zval| {
        one.str()
            .map(ToOwned::to_owned)
            .ok_or_else(|| failure::type_error("a proof is a pattern, or a list of patterns"))
    };
    match proof.filter(|proof| !proof.is_null()) {
        None => Ok(Vec::new()),
        Some(proof) => match proof.array() {
            Some(list) => list.values().map(text).collect(),
            None => Ok(vec![text(proof)?]),
        },
    }
}

/// That there is no checksum `name`, in the words every language refuses it
/// in.
fn unknown_checksum(name: &str) -> PhpException {
    failure::value_error(Sum::unknown(name))
}

/// Which rule fired, and how often.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Report")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(implements(ce = ce::countable, stub = "\\Countable"))]
#[php(implements(ce = json_serializable, stub = "\\JsonSerializable"))]
pub struct Report(lunarlight_redact::Report);

#[php_impl]
impl Report {
    /// An empty report.
    pub fn __construct() -> Self {
        Self(lunarlight_redact::Report::default())
    }

    /// How often the rule named `rule` fired, or how many markers were
    /// written in all.
    pub fn count(&self, rule: Option<&str>) -> u64 {
        match rule {
            Some(rule) => self.0.count(rule),
            None => self.0.total(),
        }
    }

    /// Each rule that fired and how often, in the order of their names.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the array.
    pub fn to_array(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut fired = ZendHashTable::new();
        for (rule, count) in self.0.iter() {
            fired.insert(rule, count)?;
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
        for (rule, count) in self.0.iter() {
            fired.set_property(rule, count)?;
        }
        Ok(fired)
    }
}
