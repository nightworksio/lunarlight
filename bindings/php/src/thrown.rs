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
//! writes them. The extension makes its own refusals the same way.
//!
//! The classes of PHP's own its classes extend and implement are read here
//! too: SPL's exceptions, and ext/json's `JsonSerializable`.

use std::convert::identity;
use std::ptr;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::exception::{PhpException, PhpResult};
use ext_php_rs::ffi::zend_std_write_property;
use ext_php_rs::types::{ZendClassObject, ZendObject, ZendStr, Zval};
use ext_php_rs::zend::{ClassEntry, ExecuteData, ExecutorGlobals, ce};

#[cfg(any(feature = "redact", feature = "webhook"))]
/// SPL's `RuntimeException`, for a refusal of what happened at run time.
pub(crate) fn runtime_exception() -> &'static ClassEntry {
    // SAFETY: SPL is part of every PHP, and starts before any extension
    // php.ini loads, so the static has been written before the extension
    // reads it. SPL points it at the class it registered, which lives until
    // PHP shuts down, and never writes it again: `registered` asks that.
    unsafe { registered(spl_ce_RuntimeException) }
}

#[cfg(any(feature = "locale", feature = "redact"))]
/// SPL's `InvalidArgumentException`, for a refusal of what a caller handed
/// over.
pub(crate) fn invalid_argument_exception() -> &'static ClassEntry {
    // SAFETY: as `runtime_exception`'s: SPL wrote the static before any
    // extension php.ini loads starts, at the class it registered, which
    // lives until PHP shuts down, and never writes it again.
    unsafe { registered(spl_ce_InvalidArgumentException) }
}

#[cfg(feature = "redact")]
/// SPL's `OverflowException`, for a value larger than is read.
pub(crate) fn overflow_exception() -> &'static ClassEntry {
    // SAFETY: as `runtime_exception`'s: SPL wrote the static before any
    // extension php.ini loads starts, at the class it registered, which
    // lives until PHP shuts down, and never writes it again.
    unsafe { registered(spl_ce_OverflowException) }
}

#[cfg(feature = "redact")]
/// `JsonSerializable`, which ext/json registers before any extension that is
/// loaded with `extension=` starts, and which `json_encode` asks a value for
/// what to write through.
pub(crate) fn json_serializable() -> &'static ClassEntry {
    // SAFETY: a static that ext/json sets when it starts, before this
    // extension starts, and never after. It points at the interface ext/json
    // registered, which lives until PHP shuts down: `registered` asks that.
    unsafe { registered(php_json_serializable_ce) }
}

/// The class `entry` points at, which an extension PHP starts before this
/// one registered and exports. Each caller reads its pointer from that
/// extension's static, once the extension has written it.
///
/// # Safety
///
/// `entry` points at a class an extension registered, which lives until
/// PHP shuts down, and nothing writes through it while the reference is
/// held: an extension's exported class entry, read after that extension
/// started, is one.
pub(crate) unsafe fn registered(entry: *mut ClassEntry) -> &'static ClassEntry {
    // SAFETY: the caller hands a pointer to a registered class, which lives
    // until PHP shuts down and is not written through, as this function's
    // contract asks.
    unsafe { &*entry }
}

// The class entries SPL and ext/json export, as PHP's own extensions read
// them. A loaded
// extension's undefined symbols are PHP's, found when it is loaded.
unsafe extern "C" {
    #[cfg(any(feature = "redact", feature = "webhook"))]
    static spl_ce_RuntimeException: *mut ClassEntry;
    #[cfg(any(feature = "locale", feature = "redact"))]
    static spl_ce_InvalidArgumentException: *mut ClassEntry;
    #[cfg(feature = "redact")]
    static spl_ce_OverflowException: *mut ClassEntry;
    // ext/json's, which is part of every PHP this extension builds against:
    // json cannot be left out of PHP 8.
    #[cfg(feature = "redact")]
    static php_json_serializable_ce: *mut ClassEntry;
}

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

    /// The exception, as an object of its class.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the message.
    pub(crate) fn object(self) -> PhpResult<ZBox<ZendClassObject<T>>> {
        let mut object = ZendClassObject::new(self.fields);
        said(object.get_mut_zend_obj(), &self.message, self.previous)?;
        Ok(object)
    }

    /// The exception, to be thrown.
    pub(crate) fn thrown(self) -> PhpException {
        let object = self
            .object()
            .and_then(|object| object.into_zval(false).map_err(PhpException::from));
        object.map_or_else(identity, |object| {
            PhpException::new(String::new(), 0, ce::exception()).with_object(object)
        })
    }
}

/// Makes the object the constructor `call` was called on into what `made`
/// holds, or throws why it is not one.
pub(crate) fn construct<T: RegisteredClass>(call: &mut ExecuteData, made: PhpResult<Made<T>>) {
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
pub(crate) fn throwable(value: &Zval, name: &str) -> PhpResult<Zval> {
    value
        .object()
        .filter(|object| object.instance_of(ce::throwable()))
        .map(|_| value.shallow_clone())
        .ok_or_else(|| crate::cases::invalid(name))
}

/// Writes `message` and `previous` into `exception`, as
/// `Exception::__construct` writes them.
fn said(exception: &mut ZendObject, message: &str, previous: Option<Zval>) -> PhpResult<()> {
    let mut message = message.into_zval(false)?;
    written(exception, "message", &mut message);
    if let Some(mut previous) = previous {
        written(exception, "previous", &mut previous);
    }
    Ok(())
}

/// Writes `value` into the property `name` of `exception` as `Exception`'s
/// own code does, which may write its protected and private properties.
fn written(exception: &mut ZendObject, name: &str, value: &mut Zval) {
    let mut name = ZendStr::new(name, false);
    // The scope a property is written from is the executor's, which an
    // internal function sets nothing of: `fake_scope` stands in for it, as
    // PHP's `zend_update_property_ex` sets it, and is restored after. The
    // guard is let go before PHP is called, which may read the globals.
    let before = {
        let mut globals = ExecutorGlobals::get_mut();
        let before = globals.fake_scope;
        globals.fake_scope = ptr::from_ref(ce::exception()).cast_mut();
        before
    };
    // SAFETY: `exception` is a live object whose class extends `Exception`,
    // which declares the property; `name` and `value` live for the call. The
    // standard handler copies `value` and takes a reference of its own, so
    // dropping ours after is sound; it answers where it wrote, which is
    // PHP's to keep.
    unsafe {
        zend_std_write_property(exception, &raw mut *name, value, ptr::null_mut());
    }
    ExecutorGlobals::get_mut().fake_scope = before;
}
