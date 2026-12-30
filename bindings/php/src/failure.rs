//! What the extension asks of PHP's own code, and the errors it throws where
//! no caller can have caused what failed or where a value is not of the
//! type a parameter takes.
//!
//! The exceptions of the extension's own are in `thrown`.

#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "ical",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
use ext_php_rs::convert::IntoZval;
#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "ical",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
use ext_php_rs::convert::IntoZvalDyn;
use ext_php_rs::exception::PhpException;
#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "ical",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
use ext_php_rs::types::ZendCallable;
#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "ical",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
use ext_php_rs::types::ZendObject;
#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "ical",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ce;
#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "ical",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
use ext_php_rs::zend::{ClassEntry, ExecutorGlobals};
#[cfg(any(
    feature = "doctor",
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
use lunarlight_bridge::Failure;

#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "ical",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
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

#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "ical",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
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

#[cfg(feature = "cassette")]
/// `object`, which is an exception, to be thrown as it is.
pub(crate) fn throw(object: Zval) -> PhpException {
    PhpException::new(String::new(), 0, ce::exception()).with_object(object)
}

#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "codegen",
    feature = "glob",
    feature = "ical",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
/// What a call left pending. The engine throws it as it is, so this one,
/// which is thrown only where nothing is, says that something failed
/// without saying what.
pub(crate) fn thrown() -> PhpException {
    PhpException::new("the call failed".to_owned(), 0, ce::error())
}

#[cfg(any(
    feature = "backoff",
    feature = "cbor",
    feature = "clock",
    feature = "codegen",
    feature = "codeowners",
    feature = "crawl",
    feature = "csv",
    feature = "glob",
    feature = "ical",
    feature = "ident",
    feature = "ip",
    feature = "json",
    feature = "jsonld",
    feature = "locale",
    feature = "merge",
    feature = "messageformat",
    feature = "named",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "sse",
    feature = "statement",
    feature = "toml",
    feature = "units",
    feature = "webhook",
    feature = "yaml"
))]
/// That the extension could not do `what`, and why: an `Error`, as PHP
/// throws for what no caller can have caused. What fails is never answered
/// as nothing, as zero or as the first day of 1970: such an answer is right
/// for some other question, and whoever reads it cannot tell.
pub(crate) fn failed(what: &str, why: impl std::fmt::Display) -> PhpException {
    PhpException::new(format!("{what}: {why}"), 0, ce::error())
}

#[cfg(any(
    feature = "cbor",
    feature = "codegen",
    feature = "codeowners",
    feature = "crawl",
    feature = "crypto",
    feature = "csv",
    feature = "glob",
    feature = "ical",
    feature = "ident",
    feature = "ip",
    feature = "json",
    feature = "merge",
    feature = "schedule",
    feature = "secret",
    feature = "sse",
    feature = "toml",
    feature = "units",
    feature = "yaml"
))]
/// That the crate refused for a reason PHP has no case for yet, named by
/// `kind`: an `Error`, as `failed` makes one. The extension's cases are
/// declared from the crate's own, so no build of its own crate makes one;
/// a caller makes it before it is known to be needed, as a closure for it
/// would be code no refusal runs.
pub(crate) fn uncased(kind: impl std::fmt::Display) -> PhpException {
    failed("the crate refused for a reason PHP has no case for", kind)
}

#[cfg(any(feature = "crypto", feature = "mail"))]
/// The case of PHP's enum that is the crate's, found by `name`, the name
/// it has in every language. One PHP has no case for yet is an `Error`
/// that names it, as `uncased` makes one: it is made before it is known to
/// be needed, as a closure for it would be code no build of the
/// extension's own crate runs.
pub(crate) fn cased<T: TryFrom<&'static str>>(name: &'static str) -> Result<T, PhpException> {
    let unknown = uncased(name);
    T::try_from(name).or(Err(unknown))
}

#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "ical",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
/// Why a class or a function of PHP's own is not there where the extension
/// needs it, which no PHP the extension builds against lacks.
const MISSING: &str = "PHP has no such class or function";

#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "codegen",
    feature = "crawl",
    feature = "csv",
    feature = "glob",
    feature = "ical",
    feature = "json",
    feature = "jsonld",
    feature = "locale",
    feature = "merge",
    feature = "messageformat",
    feature = "named",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "toml",
    feature = "webhook",
    feature = "yaml"
))]
/// That `value` is not what a parameter takes, as PHP says it of a type.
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
    let randomizer = ext_php_rs::zend::ClassEntry::try_find("Random\\Randomizer");
    random
        .object()
        .filter(|random| randomizer.is_some_and(|entry| random.instance_of(entry)))
        .ok_or_else(|| type_error("a Random\\Randomizer was expected"))
}

#[cfg(any(
    feature = "backoff",
    feature = "cbor",
    feature = "clock",
    feature = "codegen",
    feature = "codeowners",
    feature = "crawl",
    feature = "csv",
    feature = "glob",
    feature = "ical",
    feature = "json",
    feature = "jsonld",
    feature = "merge",
    feature = "messageformat",
    feature = "named",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "shown",
    feature = "sse",
    feature = "statement",
    feature = "toml",
    feature = "units",
    feature = "webhook",
    feature = "yaml"
))]
/// That a value is of the type a parameter takes and not one it allows, as
/// PHP says it of a `ValueError`: a name no case has, a number below zero.
pub(crate) fn value_error(message: impl Into<String>) -> PhpException {
    PhpException::new(message.into(), 0, ce::value_error())
}

#[cfg(any(
    feature = "doctor",
    feature = "messageformat",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
/// The `ValueError` of a failure the bridge answered where what it was
/// handed is not what it takes, in the bridge's words: a tag that is no
/// tag, a syntax, a spelling, a format, a count or a cloud there is not,
/// options no reader takes.
pub(crate) fn refused(failure: &Failure) -> PhpException {
    value_error(failure.message.clone())
}

#[cfg(any(feature = "locale", feature = "redact", feature = "webhook"))]
/// What a component of the bridge `answered` when asked what the engine
/// says of `kind`: a refusal, or the words for a time a refusal names.
///
/// # Errors
///
/// An `Error` that names `kind` where the bridge knows no such kind, which
/// no case or class of the extension's own asks it of. It is made before it
/// is known to be needed, as a closure for it would be code no refusal
/// runs.
pub(crate) fn known<T>(kind: &str, answered: Result<T, Failure>) -> Result<T, PhpException> {
    let unanswered = failed("the engine did not answer", kind);
    answered.or(Err(unanswered))
}

#[cfg(any(feature = "locale", feature = "webhook"))]
/// `case`, what the extension's own enums call the kind of `failure`, or,
/// where they call it nothing, an `Error` that says `why` and names the
/// failure.
///
/// # Errors
///
/// That `Error`. The extension's enums are declared from the engine's own,
/// so a failure of a kind no case is is the bridge's own, a request it
/// could not read or a question no host was asked, which no caller can have
/// caused. It is made before it is known to be needed, as a refusal is rare
/// and a closure for it would be code no refusal runs.
pub(crate) fn case<C>(failure: &Failure, why: &str, case: Option<C>) -> Result<C, PhpException> {
    let unknown = failed(why, failure);
    case.ok_or(unknown)
}
