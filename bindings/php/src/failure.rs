//! What the extension asks of PHP's own code, and the errors it throws where
//! no caller can have caused what failed or where a value is not of the
//! type a parameter takes.
//!
//! The exceptions of messageformat and statement are classes PHP makes as
//! it makes every exception; those of the other components are in
//! `thrown`.

#[cfg(any(feature = "messageformat", feature = "statement"))]
use ext_php_rs::builders::{ClassBuilder, ClassProperty};
#[cfg(any(feature = "messageformat", feature = "statement", feature = "webhook"))]
use ext_php_rs::convert::IntoZval;
#[cfg(any(
    feature = "messageformat",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
use ext_php_rs::convert::IntoZvalDyn;
use ext_php_rs::exception::PhpException;
#[cfg(any(feature = "messageformat", feature = "statement"))]
use ext_php_rs::flags::{ClassFlags, PropertyFlags};
#[cfg(any(feature = "redact", feature = "webhook"))]
use ext_php_rs::types::ZendCallable;
#[cfg(any(feature = "messageformat", feature = "statement", feature = "webhook"))]
use ext_php_rs::types::ZendObject;
#[cfg(any(
    feature = "messageformat",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ce;
#[cfg(any(feature = "messageformat", feature = "statement", feature = "webhook"))]
use ext_php_rs::zend::{ClassEntry, ExecutorGlobals};

#[cfg(any(feature = "redact", feature = "webhook"))]
/// What `method`, a static method written as `Class::method`, answers for
/// `arguments`.
///
/// # Errors
///
/// An `Error` where the class is not loaded, and whatever the method throws.
pub(crate) fn call(method: &str, arguments: Vec<&dyn IntoZvalDyn>) -> Result<Zval, PhpException> {
    // Made before it is known to be needed, as every PHP has what the
    // extension calls, and a closure for it would be code no call runs.
    let missing = failed(MISSING, method);
    let callable = ZendCallable::try_from_name(method).or(Err(missing))?;
    callable.try_call(arguments).map_err(|_| thrown())
}

#[cfg(any(feature = "messageformat", feature = "statement", feature = "webhook"))]
/// `new class(...arguments)`.
///
/// # Errors
///
/// An `Error` where the class is not loaded, and whatever its constructor
/// throws.
pub(crate) fn new(class: &str, arguments: Vec<&dyn IntoZvalDyn>) -> Result<Zval, PhpException> {
    // Made before it is known to be needed, as `call`'s.
    let entry = ClassEntry::try_find(class).ok_or(failed(MISSING, class))?;
    let object = ZendObject::new(entry);
    // The classes made here are PHP's own and the extension's, whose
    // constructors throw for none of the arguments they are given.
    let constructed = object.try_call_method("__construct", arguments).ok();
    constructed
        .filter(|_| !ExecutorGlobals::has_exception())
        .ok_or_else(thrown)?;
    object.into_zval(false).map_err(PhpException::from)
}

#[cfg(any(feature = "messageformat", feature = "statement"))]
/// `object`, which is an exception, to be thrown as it is.
fn throw(object: Zval) -> PhpException {
    PhpException::new(String::new(), 0, ce::exception()).with_object(object)
}

#[cfg(any(feature = "messageformat", feature = "statement"))]
/// The exception `made` holds, to be thrown as it is, or what failed as it
/// was being made: an exception PHP constructs can itself throw, and then
/// what it threw is the answer.
pub(crate) fn thrown_or(made: Result<Zval, PhpException>) -> PhpException {
    made.map_or_else(|failed| failed, throw)
}

#[cfg(any(
    feature = "messageformat",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
/// What a call left pending. The engine throws it as it is, so this one,
/// which is thrown only where nothing is, says that something failed
/// without saying what.
pub(crate) fn thrown() -> PhpException {
    PhpException::new("the call failed".to_owned(), 0, ce::error())
}

/// That the extension could not do `what`, and why: an `Error`, as PHP
/// throws for what no caller can have caused. What fails is never answered
/// as nothing, as zero or as the first day of 1970: such an answer is right
/// for some other question, and whoever reads it cannot tell.
pub(crate) fn failed(what: &str, why: impl std::fmt::Display) -> PhpException {
    PhpException::new(format!("{what}: {why}"), 0, ce::error())
}

#[cfg(any(
    feature = "messageformat",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
/// Why a class or a function of PHP's own is not there where the extension
/// needs it, which no PHP the extension builds against lacks.
const MISSING: &str = "PHP has no such class or function";

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "webhook"
))]
/// That `value` is not what a parameter takes, as PHP says it of a type.
pub(crate) fn type_error(message: impl Into<String>) -> PhpException {
    PhpException::new(message.into(), 0, ce::type_error())
}

#[cfg(any(
    feature = "messageformat",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
/// That a value is of the type a parameter takes and not one it allows, as
/// PHP says it of a `ValueError`: a name no case has, a number below zero.
pub(crate) fn value_error(message: impl Into<String>) -> PhpException {
    PhpException::new(message.into(), 0, ce::value_error())
}

#[cfg(any(feature = "messageformat", feature = "redact", feature = "statement"))]
/// The `ValueError` of a failure the bridge answered where what it was
/// handed is not what it takes, in the bridge's words: a tag that is no
/// tag, a syntax, a spelling, a format or a count there is not, options no
/// reader takes.
pub(crate) fn refused(failure: &lunarlight_bridge::Failure) -> PhpException {
    value_error(failure.message.clone())
}

#[cfg(any(feature = "messageformat", feature = "statement"))]
/// What ext-php-rs is told once a class is registered. The class is found by
/// its name where it is thrown, and has no methods whose argument tables
/// would have to be kept.
fn registered(_: &'static mut ClassEntry, _: ext_php_rs::args::ArgInfoTables) {}

#[cfg(any(feature = "messageformat", feature = "statement"))]
/// An exception class of the extension's own, for a component without a
/// Composer package: its name and the public properties it says what went
/// wrong with.
pub(crate) struct Exception {
    pub(crate) name: &'static str,
    pub(crate) fields: &'static [&'static str],
}

#[cfg(any(feature = "messageformat", feature = "statement"))]
impl Exception {
    /// Registers the class, which extends `Exception` and holds nothing of
    /// Rust's: PHP makes its objects as it makes every exception, with the
    /// file, the line and the trace of where it is thrown.
    ///
    /// # Errors
    ///
    /// Where PHP refuses the class, which it does only for a name in use.
    pub(crate) fn register(&self) -> ext_php_rs::error::Result<()> {
        let mut class = ClassBuilder::new(self.name)
            .extends((ce::exception, "\\Exception"))
            .flags(ClassFlags::Final)
            .registration(registered);
        for field in self.fields {
            class = class.property(ClassProperty {
                name: (*field).to_owned(),
                flags: PropertyFlags::Public,
                default: Some(Box::new(|| Ok(Zval::null()))),
                docs: &[],
                ty: None,
                nullable: true,
                readonly: false,
                default_stub: None,
            });
        }
        class.register()
    }

    /// One, with `message`, and `values` for its fields in their order.
    pub(crate) fn thrown(&self, message: &str, values: Vec<Zval>) -> PhpException {
        let made = new(self.name, vec![&message]).and_then(|mut exception| {
            // What `new` made is an object, so its fields are set on it.
            let mut fields = self.fields.iter().zip(values);
            let set = exception.object_mut().map_or(Ok(()), |object| {
                fields.try_for_each(|(field, value)| object.set_property(field, value))
            });
            set.map(|()| exception).map_err(PhpException::from)
        });
        thrown_or(made)
    }
}
