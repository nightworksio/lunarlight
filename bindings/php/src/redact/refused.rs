//! `Lunarlight\Redact\TooMany`, `InvalidRule` and `Leak`: why a value was
//! not redacted, why rules could not be made, and why a text is not
//! checked, each in the engine's words.
//!
//! None of them carries a known value or a secret: a rule's marker, its
//! name or its pattern's fault, and nothing at all of a value or a text.

use std::convert::identity;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::{ClassBuilder, FunctionBuilder};
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::flags::{ClassFlags, MethodFlags};
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, Zval};
use ext_php_rs::zend::ExecuteData;
use lunarlight_bridge::Failure;
use lunarlight_bridge::redact as bridge;
use serde_json::{Value, json};

use crate::entries;
use crate::explanation::Explanation;
use crate::failure;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{self, Made, thrown_by_factories};

/// The refusal of `kind` about `about`, as the engine tells it.
///
/// # Errors
///
/// An `Error` that names the kind where the bridge knows no such refusal,
/// which none of these classes asks of it.
fn told(kind: &str, about: &Value) -> Result<Failure, PhpException> {
    failure::known(kind, bridge::refused(kind, &about.to_string()))
}

/// The refusal of `kind`, which is about nothing, in the engine's words,
/// its fields what `held` makes of its explanation.
///
/// # Errors
///
/// An `Error` where the bridge knows no such refusal, as `told`.
fn said<T: RegisteredClass>(
    kind: &str,
    held: impl FnOnce(Explanation) -> T,
) -> Result<Made<T>, PhpException> {
    let failure = told(kind, &json!({}))?;
    Ok(Made::new(held(Explanation::of(&failure)), failure.message))
}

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
    explanation: Explanation,
}

#[php_impl]
impl TooMany {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language.
    const KIND: &str = "too_many";

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, which every refusal answers.
    pub fn kind(&self) -> &'static str {
        Self::KIND
    }
}

impl TooMany {
    /// The refusal, to be thrown.
    pub(crate) fn thrown() -> PhpException {
        said(Self::KIND, |explanation| Self { explanation }).map_or_else(identity, Made::thrown)
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for TooMany {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        self.explanation.under(code)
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
        thrown::construct(
            call,
            said(TooMany::KIND, |explanation| TooMany { explanation }),
        );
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
    kind: String,
    explanation: Explanation,
}

#[php_impl]
impl InvalidRule {
    /// The name of the error in every language: `marker`, `pattern`,
    /// `known` or `marker_key`.
    #[php(getter)]
    pub fn get_reason(&self) -> String {
        self.kind.clone()
    }

    /// The same name, which every refusal answers.
    pub fn kind(&self) -> String {
        self.kind.clone()
    }

    /// That `marker` cannot stand in place of a credential.
    ///
    /// # Errors
    ///
    /// None in practice: the engine knows the refusal.
    pub fn marker(marker: &str) -> Result<ZBox<ZendClassObject<InvalidRule>>, PhpException> {
        Self::made("marker", &json!({ "marker": marker }))
    }

    /// That the pattern of the shape `name` cannot be read, for `reason`.
    ///
    /// # Errors
    ///
    /// None in practice: the engine knows the refusal.
    pub fn pattern(
        name: &str,
        reason: &str,
    ) -> Result<ZBox<ZendClassObject<InvalidRule>>, PhpException> {
        Self::made("pattern", &json!({ "name": name, "reason": reason }))
    }

    /// That the known values are too many or too long to be looked for at
    /// once.
    ///
    /// # Errors
    ///
    /// None in practice: the engine knows the refusal.
    pub fn known() -> Result<ZBox<ZendClassObject<InvalidRule>>, PhpException> {
        Self::made("known", &json!({}))
    }

    /// That the key markers are drawn with is too short.
    ///
    /// # Errors
    ///
    /// None in practice: the engine knows the refusal.
    pub fn marker_key() -> Result<ZBox<ZendClassObject<InvalidRule>>, PhpException> {
        Self::made("marker_key", &json!({}))
    }
}

impl InvalidRule {
    /// The kinds of the error, which the engine names its refusals of rules
    /// by.
    const KINDS: [&str; 4] = ["marker", "pattern", "known", "marker_key"];

    /// The refusal of `kind` about `about`, in the engine's words.
    fn made(kind: &str, about: &Value) -> Result<ZBox<ZendClassObject<Self>>, PhpException> {
        let failure = told(kind, about)?;
        let fields = Self {
            kind: kind.to_owned(),
            explanation: Explanation::of(&failure),
        };
        Made::new(fields, failure.message).object()
    }

    /// The refusal for what the bridge refused, in its words, to be thrown.
    ///
    /// The rules the bridge reads are what the extension wrote, so a failure
    /// of a kind no `InvalidRule` has is the bridge's own, which no caller
    /// can have caused: an `Error` that names it.
    pub(crate) fn thrown(failure: Failure) -> PhpException {
        let kind = Self::KINDS.into_iter().find(|kind| *kind == failure.kind);
        let Some(kind) = kind else {
            return failure::unmet(("the redaction rules cannot be made", &failure));
        };
        let explanation = Explanation::of(&failure);
        let kind = kind.to_owned();
        Made::new(Self { kind, explanation }, failure.message).thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for InvalidRule {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        self.explanation.under(code)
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
    explanation: Explanation,
}

#[php_impl]
impl Leak {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language.
    const KIND: &str = "leak";

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, which every refusal answers.
    pub fn kind(&self) -> &'static str {
        Self::KIND
    }
}

impl Leak {
    /// The refusal, to be thrown.
    pub(crate) fn thrown() -> PhpException {
        said(Self::KIND, |explanation| Self { explanation }).map_or_else(identity, Made::thrown)
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Leak {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        self.explanation.under(code)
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
        thrown::construct(call, said(Leak::KIND, |explanation| Leak { explanation }));
    });
}
