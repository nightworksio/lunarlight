//! `Lunarlight\Redact\TooMany`, `InvalidRule` and `Leak`: why a value was
//! not redacted, why rules could not be made, and why a text is not
//! checked, each in the engine's words.
//!
//! None of them carries a known value or a secret: a rule's marker, its
//! name or its pattern's fault, and nothing at all of a value or a text.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::{ClassBuilder, FunctionBuilder};
use ext_php_rs::flags::{ClassFlags, MethodFlags};
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, Zval};
use ext_php_rs::zend::ExecuteData;
use lunarlight_redact::RuleError;

use crate::entries;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{self, Made, thrown_by_factories};

/// Why a value was not redacted: it holds more values than a redactor
/// reads. It carries nothing of the value.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Redact\\TooMany")]
#[php(extends(ce = entries::overflow_exception, stub = "\\OverflowException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = too_many_constructor)]
#[derive(Default)]
pub struct TooMany {
    /// The engine's name of it.
    kind: &'static str,
}

#[php_impl]
impl TooMany {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language.
    const KIND: &str = "too_many";

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, which every refusal answers.
    pub fn kind(&self) -> &'static str {
        self.kind
    }
}

impl TooMany {
    /// The refusal, in the engine's words.
    fn made() -> Made<Self> {
        let refused = lunarlight_redact::TooMany;
        let fields = Self {
            kind: refused.kind(),
        };
        Made::new(fields, refused.to_string())
    }

    /// The refusal, to be thrown.
    pub(crate) fn thrown() -> PhpException {
        Self::made().thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for TooMany {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&lunarlight_redact::TooMany, code))
    }
}

/// Adds `TooMany`'s constructor to its class, and `said()`.
fn too_many_constructor(class: ClassBuilder) -> ClassBuilder {
    thrown::saying(class.method(
        FunctionBuilder::new("__construct", construct_too_many),
        MethodFlags::Public,
    ))
}

/// `new TooMany()`, which says what the engine says of it.
extern "C" fn construct_too_many(call: &mut ExecuteData, _: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        thrown::construct(call, Ok(TooMany::made()));
    });
}

/// Why a redactor could not be made from the rules it was given. Rules are
/// read once, when the redactor is made, so this is the only moment
/// anything fails: redacting has no error.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Redact\\InvalidRule")]
#[php(extends(ce = entries::invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct InvalidRule {
    /// The engine's refusal, which none is where PHP made the exception
    /// with no constructor, which PHP never does of a final class of an
    /// extension.
    refusal: Option<RuleError>,
}

#[php_impl]
impl InvalidRule {
    /// The name of the error in every language: `marker`, `pattern`,
    /// `known`, `marker_key` or `replacement`.
    #[php(getter)]
    pub fn get_reason(&self) -> &'static str {
        self.refusal
            .as_ref()
            .map_or_else(Default::default, RuleError::kind)
    }

    /// The same name, which every refusal answers.
    pub fn kind(&self) -> &'static str {
        self.get_reason()
    }

    /// That `marker` cannot stand in place of a credential.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the message.
    pub fn marker(marker: &str) -> Result<ZBox<ZendClassObject<InvalidRule>>, PhpException> {
        Self::made(RuleError::Marker {
            marker: marker.to_owned(),
        })
        .object()
    }

    /// That the pattern of the shape `name` cannot be read, for `reason`.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the message.
    pub fn pattern(
        name: &str,
        reason: &str,
    ) -> Result<ZBox<ZendClassObject<InvalidRule>>, PhpException> {
        Self::made(RuleError::Pattern {
            name: name.to_owned(),
            reason: reason.to_owned(),
        })
        .object()
    }

    /// That the known values are too many or too long to be looked for at
    /// once.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the message.
    pub fn known() -> Result<ZBox<ZendClassObject<InvalidRule>>, PhpException> {
        Self::made(RuleError::Known).object()
    }

    /// That the key markers are drawn with is too short.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the message.
    pub fn marker_key() -> Result<ZBox<ZendClassObject<InvalidRule>>, PhpException> {
        Self::made(RuleError::MarkerKey).object()
    }

    /// That a text cannot be written in place of a known value.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the message.
    pub fn replacement() -> Result<ZBox<ZendClassObject<InvalidRule>>, PhpException> {
        Self::made(RuleError::Replacement).object()
    }
}

impl InvalidRule {
    /// The refusal `refusal`, in the engine's words.
    fn made(refusal: RuleError) -> Made<Self> {
        let message = refusal.to_string();
        Made::new(
            Self {
                refusal: Some(refusal),
            },
            message,
        )
    }

    /// The refusal of rules the engine could not make, in its words, to be
    /// thrown.
    pub(crate) fn thrown(refusal: RuleError) -> PhpException {
        Self::made(refusal).thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for InvalidRule {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
    }
}

/// Why a text is not checked: the gate found a secret in it. It says
/// neither which nor where, so that passing it on tells nobody what the
/// secret is.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Redact\\Leak")]
#[php(extends(ce = entries::runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = leak_constructor)]
#[derive(Default)]
pub struct Leak {
    /// The engine's name of it.
    kind: &'static str,
}

#[php_impl]
impl Leak {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language.
    const KIND: &str = "leak";

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, which every refusal answers.
    pub fn kind(&self) -> &'static str {
        self.kind
    }
}

impl Leak {
    /// The refusal, in the engine's words.
    fn made() -> Made<Self> {
        let refused = lunarlight_redact::Leak;
        let fields = Self {
            kind: refused.kind(),
        };
        Made::new(fields, refused.to_string())
    }

    /// The refusal, to be thrown.
    pub(crate) fn thrown() -> PhpException {
        Self::made().thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Leak {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&lunarlight_redact::Leak, code))
    }
}

/// Adds `Leak`'s constructor to its class, and `said()`.
fn leak_constructor(class: ClassBuilder) -> ClassBuilder {
    thrown::saying(class.method(
        FunctionBuilder::new("__construct", construct_leak),
        MethodFlags::Public,
    ))
}

/// `new Leak()`, which says what the engine says of it.
extern "C" fn construct_leak(call: &mut ExecuteData, _: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        thrown::construct(call, Ok(Leak::made()));
    });
}
