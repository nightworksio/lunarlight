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

use crate::failure;
use crate::thrown::{self, Made};

/// What the engine says of a refusal of `kind` about `about`.
///
/// # Errors
///
/// An `Error` that names the kind where the bridge knows no such refusal,
/// which none of these classes asks of it. It is made before it is known
/// to be needed, as a closure for it would be code no refusal runs.
fn words(kind: &str, about: &Value) -> PhpResult<String> {
    let unanswered = failure::failed("the engine did not answer", kind);
    bridge::refused(kind, &about.to_string())
        .map(|refusal| refusal.message)
        .or(Err(unanswered))
}

/// The refusal `fields` of `kind`, which is about nothing, in the engine's
/// words.
///
/// # Errors
///
/// An `Error` where the bridge knows no such refusal, as `words`.
fn said<T: RegisteredClass>(fields: T, kind: &str) -> PhpResult<Made<T>> {
    words(kind, &json!({})).map(|message| Made::new(fields, message))
}

/// Why a value was not redacted: it holds more values than a redactor
/// reads. It carries nothing of the value.
#[php_class]
#[php(name = "Lunarlight\\Redact\\TooMany")]
#[php(extends(ce = thrown::overflow_exception, stub = "\\OverflowException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = too_many_constructor)]
#[derive(Default)]
pub struct TooMany;

#[php_impl]
impl TooMany {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language.
    const KIND: &'static str = "too_many";
}

impl TooMany {
    /// The refusal, to be thrown.
    pub(crate) fn thrown() -> PhpException {
        said(Self, Self::KIND).map_or_else(identity, Made::thrown)
    }
}

/// Adds `TooMany`'s constructor to its class.
fn too_many_constructor(class: ClassBuilder) -> ClassBuilder {
    class.method(
        FunctionBuilder::new("__construct", construct_too_many),
        MethodFlags::Public,
    )
}

/// `new TooMany()`, which says what the engine says of it.
extern "C" fn construct_too_many(call: &mut ExecuteData, _: &mut Zval) {
    if call.parser().parse().is_err() {
        return;
    }
    thrown::construct(call, said(TooMany, TooMany::KIND));
}

/// Why a redactor could not be made from the rules it was given. Rules are
/// read once, when the redactor is made, so this is the only moment
/// anything fails: redacting has no error.
#[php_class]
#[php(name = "Lunarlight\\Redact\\InvalidRule")]
#[php(extends(ce = thrown::invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct InvalidRule {
    kind: String,
}

#[php_impl]
impl InvalidRule {
    /// The name of the error in every language: `marker`, `pattern` or
    /// `known`.
    #[php(getter)]
    pub fn get_kind(&self) -> String {
        self.kind.clone()
    }

    /// That `marker` cannot stand in place of a credential.
    ///
    /// # Errors
    ///
    /// None in practice: the engine knows the refusal.
    pub fn marker(marker: &str) -> PhpResult<ZBox<ZendClassObject<InvalidRule>>> {
        Self::made("marker", &json!({ "marker": marker }))
    }

    /// That the pattern of the shape `name` cannot be read, for `reason`.
    ///
    /// # Errors
    ///
    /// None in practice: the engine knows the refusal.
    pub fn pattern(name: &str, reason: &str) -> PhpResult<ZBox<ZendClassObject<InvalidRule>>> {
        Self::made("pattern", &json!({ "name": name, "reason": reason }))
    }

    /// That the known values are too many or too long to be looked for at
    /// once.
    ///
    /// # Errors
    ///
    /// None in practice: the engine knows the refusal.
    pub fn known() -> PhpResult<ZBox<ZendClassObject<InvalidRule>>> {
        Self::made("known", &json!({}))
    }
}

impl InvalidRule {
    /// The kinds of the error, which the engine names its refusals of rules
    /// by.
    const KINDS: [&'static str; 3] = ["marker", "pattern", "known"];

    /// The refusal of `kind` about `about`, in the engine's words.
    fn made(kind: &str, about: &Value) -> PhpResult<ZBox<ZendClassObject<Self>>> {
        let message = words(kind, about)?;
        let kind = kind.to_owned();
        Made::new(Self { kind }, message).object()
    }

    /// The refusal for what the bridge refused, in its words, to be thrown.
    ///
    /// The rules the bridge reads are what the extension wrote, so a failure
    /// of a kind no `InvalidRule` has is the bridge's own, which no caller
    /// can have caused: an `Error` that names it.
    pub(crate) fn thrown(failure: Failure) -> PhpException {
        // Made before it is known to be needed, as a refusal is rare and a
        // closure for it would be code no refusal runs.
        let unknown = failure::failed("the redaction rules cannot be made", &failure);
        let kind = Self::KINDS.into_iter().find(|kind| *kind == failure.kind);
        let message = failure.message;
        kind.map_or(unknown, |kind| {
            Made::new(Self { kind: kind.into() }, message).thrown()
        })
    }
}

/// Why a text is not checked: the gate found a secret in it. It says
/// neither which nor where, so that passing it on tells nobody what the
/// secret is.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Leak")]
#[php(extends(ce = thrown::runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = leak_constructor)]
#[derive(Default)]
pub struct Leak;

#[php_impl]
impl Leak {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language.
    const KIND: &'static str = "leak";
}

impl Leak {
    /// The refusal, to be thrown.
    pub(crate) fn thrown() -> PhpException {
        said(Self, Self::KIND).map_or_else(identity, Made::thrown)
    }
}

/// Adds `Leak`'s constructor to its class.
fn leak_constructor(class: ClassBuilder) -> ClassBuilder {
    class.method(
        FunctionBuilder::new("__construct", construct_leak),
        MethodFlags::Public,
    )
}

/// `new Leak()`, which says what the engine says of it.
extern "C" fn construct_leak(call: &mut ExecuteData, _: &mut Zval) {
    if call.parser().parse().is_err() {
        return;
    }
    thrown::construct(call, said(Leak, Leak::KIND));
}

/// Adds the constructor of a class only the extension makes: a private one,
/// so PHP refuses `new` from outside it, as the package's private
/// constructors are refused.
pub(crate) fn made_by_factories(class: ClassBuilder) -> ClassBuilder {
    class.method(
        FunctionBuilder::new("__construct", unmade),
        MethodFlags::Private,
    )
}

/// The private constructor, which only reflection reaches.
extern "C" fn unmade(_: &mut ExecuteData, _: &mut Zval) {
    failure::failed("the object is not made", "only the extension makes one").throw();
}
