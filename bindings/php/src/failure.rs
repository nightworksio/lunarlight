//! What the extension asks of PHP's own code, and the errors it throws where
//! no caller can have caused what failed or where a value is not of the
//! type a parameter takes.
//!
//! The exceptions of the extension's own are in `thrown`.
//!
//! Each error is made where it is met, never before: a constructor here is
//! `#[cold]` and is passed to `ok_or_else` or `map_err` by its name, with
//! what it says held as the error until then, so a call that succeeds
//! makes nothing of it and has no closure that no test could run. Those
//! that no well-made call meets are each made once by
//! `Lunarlight\Native\Tests\unmet`, in a build with debug assertions.

#[cfg(failure_new)]
use ext_php_rs::convert::IntoZval;
#[cfg(failure_call)]
use ext_php_rs::convert::IntoZvalDyn;
use ext_php_rs::exception::PhpException;
#[cfg(failure_call)]
use ext_php_rs::types::ZendCallable;
#[cfg(failure_new)]
use ext_php_rs::types::ZendObject;
#[cfg(failure_call)]
use ext_php_rs::types::Zval;
#[cfg(failure_new)]
use ext_php_rs::zend::ExecutorGlobals;
use ext_php_rs::zend::ce;

#[cfg(failure_new)]
use crate::calling;

#[cfg(failure_call)]
/// What `method`, a static method written as `Class::method`, answers for
/// `arguments`.
///
/// # Errors
///
/// An `Error` where the class is not loaded, and whatever the method throws.
pub(crate) fn call(method: &str, arguments: Vec<&dyn IntoZvalDyn>) -> Result<Zval, PhpException> {
    // Every PHP has what the extension calls.
    let callable = ZendCallable::try_from_name(method).ok();
    let callable = callable.ok_or((MISSING, method)).map_err(unmet)?;
    crate::calling::call(&callable, arguments).map_err(|_| thrown())
}

#[cfg(failure_new)]
/// `new class(...arguments)`.
///
/// # Errors
///
/// An `Error` where the class is not loaded, and whatever its constructor
/// throws.
pub(crate) fn new(class: &str, arguments: Vec<&dyn IntoZvalDyn>) -> Result<Zval, PhpException> {
    let entry = calling::class(class).ok_or((MISSING, class));
    let entry = entry.map_err(unmet)?;
    let object = ZendObject::new(entry);
    // The classes made here are PHP's own and the extension's, whose
    // constructors throw for none of the arguments they are given.
    let constructed = calling::method(&object, "__construct", arguments).ok();
    constructed
        .filter(|_| !ExecutorGlobals::has_exception())
        .ok_or_else(thrown)?;
    object.into_zval(false).map_err(PhpException::from)
}

#[cfg(feature = "cassette")]
/// `object`, which is an exception, to be thrown as it is.
pub(crate) fn throw(object: Zval) -> PhpException {
    PhpException::new(String::new(), 0, ce::exception()).with_object(object)
}

#[cfg(failure_thrown)]
/// What a call left pending. The engine throws it as it is, so this one,
/// which is thrown only where nothing is, says that something failed
/// without saying what.
#[cold]
pub(crate) fn thrown() -> PhpException {
    PhpException::new("the call failed".to_owned(), 0, ce::error())
}

#[cfg(failure_failed)]
/// That the extension could not do `what`, and why: an `Error`, as PHP
/// throws for what no caller can have caused. What fails is never answered
/// as nothing, as zero or as the first day of 1970: such an answer is right
/// for some other question, and whoever reads it cannot tell.
#[cold]
pub(crate) fn failed(what: &str, why: impl std::fmt::Display) -> PhpException {
    PhpException::new(format!("{what}: {why}"), 0, ce::error())
}

#[cfg(failure_unmet)]
/// `failed(what, why)`, of the two held as one, so a call passes it to
/// `ok_or_else` or `map_err` by its name: the error of what no well-made
/// call meets, made only where it is met.
#[cold]
pub(crate) fn unmet<W: std::fmt::Display>((what, why): (&str, W)) -> PhpException {
    failed(what, why)
}

#[cfg(any(feature = "locale", feature = "statement"))]
/// That the bridge named `name`, which no case of `what` is: an `Error`,
/// as `failed` makes one, which no name the bridge writes meets. It is
/// passed by its name, as `unmet` is.
#[cold]
pub(crate) fn no_case((what, name): (&str, &str)) -> PhpException {
    failed(what, format_args!("no case is {name:?}"))
}

#[cfg(failure_uncased)]
/// That the crate refused for a reason PHP has no case for yet, named by
/// `kind`: an `Error`, as `failed` makes one. The extension's cases are
/// declared from the crate's own, so no build of its own crate makes one,
/// and a caller passes it by its name, with the kind held until then.
#[cold]
pub(crate) fn uncased(kind: impl std::fmt::Display) -> PhpException {
    failed("the crate refused for a reason PHP has no case for", kind)
}

#[cfg(failure_cased)]
/// The case of PHP's enum that is the crate's, found by `name`, the name
/// it has in every language. One PHP has no case for yet is an `Error`
/// that names it, as `uncased` makes one.
pub(crate) fn cased<T: TryFrom<&'static str>>(name: &'static str) -> Result<T, PhpException> {
    T::try_from(name).ok().ok_or(name).map_err(uncased)
}

#[cfg(failure_call)]
/// Why a class or a function of PHP's own is not there where the extension
/// needs it, which no PHP the extension builds against lacks.
const MISSING: &str = "PHP has no such class or function";

#[cfg(failure_type_error)]
/// That `value` is not what a parameter takes, as PHP says it of a type.
#[cold]
pub(crate) fn type_error(message: impl Into<String>) -> PhpException {
    PhpException::new(message.into(), 0, ce::type_error())
}

#[cfg(any(feature = "crypto", feature = "trace"))]
/// The `Random\Randomizer` `random` is, which a caller hands over to draw
/// random bytes from: a span's ids, a sealed value's nonce or a key.
///
/// # Errors
///
/// A `TypeError` where it is anything else.
pub(crate) fn randomizer(
    random: &ext_php_rs::types::Zval,
) -> Result<&ext_php_rs::types::ZendObject, PhpException> {
    let randomizer = crate::calling::class("Random\\Randomizer");
    random
        .object()
        .filter(|random| randomizer.is_some_and(|entry| random.instance_of(entry)))
        .ok_or_else(|| type_error("a Random\\Randomizer was expected"))
}

#[cfg(failure_value_error)]
/// That a value is of the type a parameter takes and not one it allows, as
/// PHP says it of a `ValueError`: a name no case has, a number below zero.
#[cold]
pub(crate) fn value_error(message: impl Into<String>) -> PhpException {
    PhpException::new(message.into(), 0, ce::value_error())
}
