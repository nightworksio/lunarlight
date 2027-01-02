//! The one way into PHP's code: a callable called, an object's method, a
//! class asked for by its name or named by a callable, which an autoloader
//! may have to load.
//!
//! A fatal error of PHP's jumps out of the code it is met in, to where the
//! engine last said it would catch one, and runs no destructor of the frames
//! it passes: a secret on the extension's stack is then neither wiped nor
//! freed. So each call here is a place the engine catches one, and what was
//! caught goes on through the extension's frames as a panic does, which
//! drops what each holds, and is handed to PHP as the fatal error it is
//! where the handler ends (`fault`). An `exit`, or a fiber let go of, comes
//! back from PHP's code as an exception that is none, and goes on through
//! the frames the same way, so that no caller takes it for one.
//! `lunarlight-arch` holds every file of
//! the extension to these, as a call made another way is one a jump passes.
//!
//! What PHP runs may also let go of a value the extension reads meanwhile:
//! an array within an argument is the application's to change where it is
//! under a reference. So an array is held for as long as it is read, by
//! `array`, in every file that has PHP run code of the application's.

use std::panic::AssertUnwindSafe;

use ext_php_rs::convert::IntoZvalDyn;
use ext_php_rs::error::Result;
#[cfg(calling_array)]
use ext_php_rs::types::ZendHashTable;
#[cfg(calling_method)]
use ext_php_rs::types::ZendObject;
use ext_php_rs::types::{ZendCallable, Zval};
#[cfg(calling_class)]
use ext_php_rs::zend::ClassEntry;
use ext_php_rs::zend::{ExecutorGlobals, try_catch};

#[cfg(any(debug_assertions, calling_callable))]
/// `value`, to be called. Where it names a class, as `'Some::method'` does,
/// PHP asks an autoloader for the one it has not loaded.
///
/// # Errors
///
/// That it is no callable.
pub(crate) fn callable(value: &Zval) -> Result<ZendCallable<'_>> {
    guarded(|| ZendCallable::new(value))
}

/// What `callable` answers for `arguments`.
///
/// # Errors
///
/// That it cannot be called, or threw, and then what it threw is pending.
pub(crate) fn call(callable: &ZendCallable<'_>, arguments: Vec<&dyn IntoZvalDyn>) -> Result<Zval> {
    guarded(|| callable.try_call(arguments))
}

#[cfg(calling_method)]
/// What the method `name` of `object` answers for `arguments`. What it
/// threw is pending after, and its answer is then null.
///
/// # Errors
///
/// That `object` has no such method.
pub(crate) fn method(
    object: &ZendObject,
    name: &str,
    arguments: Vec<&dyn IntoZvalDyn>,
) -> Result<Zval> {
    guarded(|| object.try_call_method(name, arguments))
}

#[cfg(calling_array)]
/// What `read` answers for the array `value` is, or none where it is none.
/// The array is held for as long as it is read, whatever PHP runs meanwhile.
/// It is let go of where a fatal error is caught, as the last to hold an
/// object has PHP run its destructor.
pub(crate) fn array<T>(value: &Zval, read: impl FnOnce(&ZendHashTable) -> T) -> Option<T> {
    let held = value.dereference().shallow_clone();
    let answer = held.array().map(read);
    guarded(|| drop(held));
    answer
}

#[cfg(calling_class)]
/// The class `name`, loaded where it is not yet, or none where PHP has none.
pub(crate) fn class(name: &str) -> Option<&'static ClassEntry> {
    guarded(|| ClassEntry::try_find(name))
}

/// What `work` answers, which calls PHP and holds nothing that is to be
/// dropped or wiped: a fatal error of PHP's jumps past it.
fn guarded<T>(work: impl FnOnce() -> T) -> T {
    // PHP forgets which function it is in as it jumps, and this one goes on.
    let running = ExecutorGlobals::get().current_execute_data;
    // No code of the extension's own runs in `work`, and what PHP runs there
    // of the extension's catches its own panics, so a jump is what fails.
    let answered =
        try_catch(AssertUnwindSafe(work)).unwrap_or_else(|_| crate::fault::jumped(running));
    crate::fault::ended();
    answered
}
