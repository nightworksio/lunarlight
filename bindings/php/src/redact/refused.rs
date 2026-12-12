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
use lunarlight_bridge::Failure;
use lunarlight_bridge::redact as bridge;
use serde_json::{Value, json};

use crate::failure;
use crate::thrown::{self, Made};

/// What the engine says of a refusal of `kind` about `about`.
///
/// # Errors
///
/// An `Error` where the bridge knows no such refusal, which none of these
/// classes asks of it.
fn words(kind: &str, about: &Value) -> PhpResult<String> {
    bridge::refused(kind, &about.to_string())
        .map(|refusal| refusal.message)
        .map_err(|failure| failure::failed("the engine did not answer", &failure.message))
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
        match words(Self::KIND, &json!({})) {
            Ok(message) => Made::new(Self, message).thrown(),
            Err(failed) => failed,
        }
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
    let made = words(TooMany::KIND, &json!({})).map(|message| Made::new(TooMany, message));
    thrown::construct(call, made);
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
    /// The refusal of `kind` about `about`, in the engine's words.
    fn made(kind: &str, about: &Value) -> PhpResult<ZBox<ZendClassObject<Self>>> {
        let message = words(kind, about)?;
        let kind = kind.to_owned();
        Made::new(Self { kind }, message).object()
    }

    /// The refusal for what the bridge refused, in its words, to be thrown.
    /// A failure of the bridge's own, which no caller can have caused, is an
    /// `Error`.
    pub(crate) fn thrown(failure: &Failure) -> PhpException {
        if !["marker", "pattern", "known"].contains(&failure.kind) {
            return failure::failed("the redaction rules cannot be made", &failure.message);
        }
        let kind = failure.kind.to_owned();
        Made::new(Self { kind }, failure.message.clone()).thrown()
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
        match words(Self::KIND, &json!({})) {
            Ok(message) => Made::new(Self, message).thrown(),
            Err(failed) => failed,
        }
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
    let made = words(Leak::KIND, &json!({})).map(|message| Made::new(Leak, message));
    thrown::construct(call, made);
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
