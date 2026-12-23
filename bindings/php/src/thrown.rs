//! The extension's exceptions, as `Lunarlight\Webhook\Refused`,
//! `Lunarlight\Locale\TagError` and `Lunarlight\Redact\TooMany`.
//!
//! Each is a `#[php_class]` that extends the SPL exception its refusal
//! extends in every language, so a `catch` of that class catches it, and
//! its fields are read-only properties served by getters. ext-php-rs gives
//! its objects the file, the line and the trace of where they are made.
//!
//! ext-php-rs cannot declare a readonly typed property, and a constructor
//! of its own cannot reach the object it makes, which an exception's
//! message is written into. So a class that PHP may construct has a
//! constructor written by hand, added through `#[php(modifier)]`: it reads
//! its arguments, keeps the fields, and writes the message and the
//! throwable before it in `Exception`'s scope, as `Exception::__construct`
//! writes them. The extension makes its own refusals the same way. A
//! messageformat `FunctionError` is one an application makes and the
//! extension reads, so a build of messageformat alone throws none.

use std::ptr;

#[cfg(any(
    feature = "backoff",
    feature = "cbor",
    feature = "codegen",
    feature = "crawl",
    feature = "crypto",
    feature = "csv",
    feature = "glob",
    feature = "ident",
    feature = "ip",
    feature = "json",
    feature = "jsonld",
    feature = "messageformat",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "sse",
    feature = "statement",
    feature = "units",
    feature = "yaml"
))]
use ext_php_rs::builders::{ClassBuilder, FunctionBuilder};
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::exception::PhpException;
#[cfg(any(
    feature = "backoff",
    feature = "cbor",
    feature = "codegen",
    feature = "crawl",
    feature = "crypto",
    feature = "csv",
    feature = "glob",
    feature = "ident",
    feature = "ip",
    feature = "json",
    feature = "jsonld",
    feature = "messageformat",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "sse",
    feature = "statement",
    feature = "units",
    feature = "yaml"
))]
use ext_php_rs::flags::MethodFlags;
use ext_php_rs::types::{ZendObject, Zval};
use ext_php_rs::zend::{ExecuteData, ce};

use crate::property;

/// An exception: its fields, its message, and the throwable before it.
pub(crate) struct Made<T> {
    pub(crate) fields: T,
    pub(crate) message: String,
    pub(crate) previous: Option<Zval>,
}

impl<T: RegisteredClass> Made<T> {
    /// `fields`, saying `message`, with nothing before it.
    pub(crate) fn new(fields: T, message: impl Into<String>) -> Self {
        Self {
            fields,
            message: message.into(),
            previous: None,
        }
    }

    /// `error` held by the object `hold` makes of it, saying what `error`
    /// says: a crate's refusal, in its own words.
    #[cfg(feature = "http")]
    pub(crate) fn told<E: std::fmt::Display>(error: E, hold: impl FnOnce(Option<E>) -> T) -> Self {
        let message = error.to_string();
        Self::new(hold(Some(error)), message)
    }
}

#[cfg(any(
    feature = "backoff",
    feature = "cbor",
    feature = "codegen",
    feature = "crawl",
    feature = "crypto",
    feature = "csv",
    feature = "glob",
    feature = "ident",
    feature = "ip",
    feature = "json",
    feature = "jsonld",
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "sse",
    feature = "statement",
    feature = "units",
    feature = "webhook",
    feature = "yaml"
))]
impl<T: RegisteredClass> Made<T> {
    /// The exception, as an object of its class.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the message.
    pub(crate) fn object(
        self,
    ) -> Result<ext_php_rs::boxed::ZBox<ext_php_rs::types::ZendClassObject<T>>, PhpException> {
        let mut object = ext_php_rs::types::ZendClassObject::new(self.fields);
        said(object.get_mut_zend_obj(), &self.message, self.previous)?;
        Ok(object)
    }

    /// The exception, to be thrown.
    pub(crate) fn thrown(self) -> PhpException {
        let object = self
            .object()
            .and_then(|object| object.into_zval(false).map_err(PhpException::from));
        object.map_or_else(std::convert::identity, |object| {
            PhpException::new(String::new(), 0, ce::exception()).with_object(object)
        })
    }
}

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "webhook"
))]
/// Makes the object the constructor `call` was called on into what `made`
/// holds, or throws why it is not one.
pub(crate) fn construct<T: RegisteredClass>(
    call: &mut ExecuteData,
    made: Result<Made<T>, PhpException>,
) {
    let constructed = made.and_then(|made| {
        let this = call.get_object::<T>().ok_or(no_object())?;
        this.initialize(made.fields).map_err(PhpException::from)?;
        let this = call.get_self().ok_or(no_object())?;
        said(this, &made.message, made.previous)
    });
    if let Err(thrown) = constructed {
        thrown.throw();
    }
}

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "webhook"
))]
/// That a constructor was called with no object of its class, which PHP
/// never does: it calls a constructor on an object of its class. It is made
/// before it is known to be needed, as a closure for it would be code no
/// constructor runs.
fn no_object() -> PhpException {
    let message = "the constructor was called on no object of its class";
    PhpException::new(message.to_owned(), 0, ce::error())
}

#[cfg(feature = "webhook")]
/// The throwable `value` holds, as the one before an exception.
///
/// # Errors
///
/// A `TypeError` where it holds something else.
pub(crate) fn throwable(value: &Zval, name: &str) -> Result<Zval, PhpException> {
    value
        .object()
        .filter(|object| object.instance_of(ce::throwable()))
        .map(|_| value.shallow_clone())
        .ok_or_else(|| crate::cases::invalid(name))
}

/// Writes `message` and `previous` into `exception`, as
/// `Exception::__construct` writes them.
fn said(
    exception: &mut ZendObject,
    message: &str,
    previous: Option<Zval>,
) -> Result<(), PhpException> {
    // `Exception` declares both, `previous` as its own private property.
    let scope = ptr::from_ref(ce::exception()).cast_mut();
    let mut message = message.into_zval(false)?;
    property::written(exception, scope, "message", &mut message);
    if let Some(mut previous) = previous {
        property::written(exception, scope, "previous", &mut previous);
    }
    Ok(())
}

#[cfg(any(
    feature = "backoff",
    feature = "cbor",
    feature = "codegen",
    feature = "crawl",
    feature = "crypto",
    feature = "csv",
    feature = "glob",
    feature = "ident",
    feature = "ip",
    feature = "json",
    feature = "jsonld",
    feature = "messageformat",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "sse",
    feature = "statement",
    feature = "units",
    feature = "yaml"
))]
/// Adds the constructor of a class only the extension makes: a private one,
/// so PHP refuses `new` from outside it, as it refuses any private
/// constructor.
pub(crate) fn made_by_factories(class: ClassBuilder) -> ClassBuilder {
    class.method(
        FunctionBuilder::new("__construct", unmade),
        MethodFlags::Private,
    )
}

/// The private constructor, which only reflection reaches.
#[cfg(any(
    feature = "backoff",
    feature = "cbor",
    feature = "codegen",
    feature = "crawl",
    feature = "crypto",
    feature = "csv",
    feature = "glob",
    feature = "ident",
    feature = "ip",
    feature = "json",
    feature = "jsonld",
    feature = "messageformat",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "sse",
    feature = "statement",
    feature = "units",
    feature = "yaml"
))]
extern "C" fn unmade(_: &mut ExecuteData, _: &mut Zval) {
    crate::fault::caught(|| {
        unmade_object().throw();
    });
}

#[cfg(any(
    feature = "backoff",
    feature = "cbor",
    feature = "codegen",
    feature = "crawl",
    feature = "crypto",
    feature = "csv",
    feature = "glob",
    feature = "ident",
    feature = "ip",
    feature = "json",
    feature = "jsonld",
    feature = "messageformat",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "sse",
    feature = "statement",
    feature = "units",
    feature = "yaml"
))]
/// That an object of a class only the extension makes was not made by
/// it: what PHP's `new` meets, and what a private constructor answers
/// where reflection reaches it.
pub(crate) fn unmade_object() -> PhpException {
    crate::failure::failed("the object is not made", "only the extension makes one")
}
