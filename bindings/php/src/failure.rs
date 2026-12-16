//! What the extension asks of PHP's own code, and the errors it throws where
//! no caller can have caused what failed or where a value is not of the
//! type a parameter takes.
//!
//! The exceptions of messageformat and statement are classes PHP makes as
//! it makes every exception; those of the other components are in
//! `thrown`.

#[cfg(any(feature = "messageformat", feature = "statement", feature = "trace"))]
use ext_php_rs::builders::{ClassBuilder, ClassProperty};
#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "messageformat",
    feature = "schedule",
    feature = "secret",
    feature = "statement",
    feature = "webhook"
))]
use ext_php_rs::convert::IntoZval;
#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "statement",
    feature = "webhook"
))]
use ext_php_rs::convert::IntoZvalDyn;
use ext_php_rs::exception::PhpException;
#[cfg(any(feature = "locale", feature = "redact", feature = "webhook"))]
use ext_php_rs::exception::PhpResult;
#[cfg(any(feature = "messageformat", feature = "statement", feature = "trace"))]
use ext_php_rs::flags::{ClassFlags, PropertyFlags};
#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
use ext_php_rs::types::ZendCallable;
#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "messageformat",
    feature = "schedule",
    feature = "secret",
    feature = "statement",
    feature = "webhook"
))]
use ext_php_rs::types::ZendObject;
#[cfg(any(feature = "messageformat", feature = "statement", feature = "trace"))]
use ext_php_rs::types::ZendStr;
#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "statement",
    feature = "webhook"
))]
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ce;
#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "messageformat",
    feature = "schedule",
    feature = "secret",
    feature = "statement",
    feature = "webhook"
))]
use ext_php_rs::zend::{ClassEntry, ExecutorGlobals};
#[cfg(any(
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
    feature = "messageformat",
    feature = "schedule",
    feature = "secret",
    feature = "statement",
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

#[cfg(any(feature = "messageformat", feature = "statement", feature = "trace"))]
/// `object`, which is an exception, to be thrown as it is.
fn throw(object: Zval) -> PhpException {
    PhpException::new(String::new(), 0, ce::exception()).with_object(object)
}

#[cfg(any(feature = "messageformat", feature = "statement", feature = "trace"))]
/// The exception `made` holds, to be thrown as it is, or what failed as it
/// was being made: an exception PHP constructs can itself throw, and then
/// what it threw is the answer.
pub(crate) fn thrown_or(made: Result<Zval, PhpException>) -> PhpException {
    made.map_or_else(|failed| failed, throw)
}

#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "codegen",
    feature = "glob",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "statement",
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
    feature = "crawl",
    feature = "csv",
    feature = "glob",
    feature = "ip",
    feature = "json",
    feature = "jsonld",
    feature = "locale",
    feature = "messageformat",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "sse",
    feature = "statement",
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
    feature = "crawl",
    feature = "crypto",
    feature = "csv",
    feature = "glob",
    feature = "ip",
    feature = "json",
    feature = "schedule",
    feature = "sse",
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

#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "statement",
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
    feature = "json",
    feature = "jsonld",
    feature = "locale",
    feature = "messageformat",
    feature = "named",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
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
    feature = "crawl",
    feature = "csv",
    feature = "glob",
    feature = "json",
    feature = "jsonld",
    feature = "messageformat",
    feature = "named",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "sse",
    feature = "statement",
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
/// What the bridge answers when asked what the engine says of a kind: the
/// refusal it made, or the words alone.
pub(crate) trait Said {
    /// The words.
    fn said(self) -> String;
}

#[cfg(any(feature = "locale", feature = "redact", feature = "webhook"))]
impl Said for Failure {
    fn said(self) -> String {
        self.message
    }
}

#[cfg(feature = "webhook")]
impl Said for String {
    fn said(self) -> String {
        self
    }
}

#[cfg(any(feature = "locale", feature = "redact", feature = "webhook"))]
/// What the engine says of `kind`, from what a component of the bridge
/// `answered` when asked it: a refusal, or a time a refusal names.
///
/// # Errors
///
/// An `Error` that names `kind` where the bridge knows no such kind, which
/// no case or class of the extension's own asks it of. It is made before it
/// is known to be needed, as a closure for it would be code no refusal
/// runs.
pub(crate) fn words(kind: &str, answered: Result<impl Said, Failure>) -> PhpResult<String> {
    let unanswered = failed("the engine did not answer", kind);
    answered.map(Said::said).or(Err(unanswered))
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
pub(crate) fn case<C>(failure: &Failure, why: &str, case: Option<C>) -> PhpResult<C> {
    let unknown = failed(why, failure);
    case.ok_or(unknown)
}

#[cfg(any(feature = "messageformat", feature = "statement", feature = "trace"))]
/// What ext-php-rs is told once a class is registered. The class is found by
/// its name where it is thrown, and has no methods whose argument tables
/// would have to be kept.
fn registered(_: &'static mut ClassEntry, _: ext_php_rs::args::ArgInfoTables) {}

#[cfg(any(feature = "messageformat", feature = "statement", feature = "trace"))]
/// An exception class of the extension's own, for a component whose
/// exceptions are under `Native\`: its name and the public properties it
/// says what went wrong with.
pub(crate) struct Exception {
    pub(crate) name: &'static str,
    pub(crate) fields: &'static [&'static str],
}

#[cfg(any(feature = "messageformat", feature = "statement", feature = "trace"))]
impl Exception {
    /// Registers the class, which extends `Exception` and holds nothing of
    /// Rust's: PHP makes its objects as it makes every exception, with the
    /// file, the line and the trace of where it is thrown. None can be
    /// serialised, as no object of the extension can.
    ///
    /// # Errors
    ///
    /// Where PHP refuses the class, which it does only for a name in use.
    pub(crate) fn register(&self) -> ext_php_rs::error::Result<()> {
        let mut class = ClassBuilder::new(self.name)
            .extends((ce::exception, "\\Exception"))
            .flags(ClassFlags::Final.union(ClassFlags::NotSerializable))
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

    /// One of `failure`, with its message, and its kind, such as
    /// `malformed`, for its one field: a text of the bridge's own, which PHP
    /// takes as it is.
    pub(crate) fn of_kind(&self, failure: &Failure) -> PhpException {
        let mut kind = Zval::new();
        kind.set_zend_string(ZendStr::new(failure.kind, false));
        self.thrown(&failure.message, vec![kind])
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
