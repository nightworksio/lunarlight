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

use std::mem::{self, ManuallyDrop};
use std::panic::AssertUnwindSafe;
use std::ptr;

#[cfg(calling)]
use ext_php_rs::convert::IntoZval;
use ext_php_rs::convert::IntoZvalDyn;
use ext_php_rs::error::{Error, Result};
use ext_php_rs::ffi::_call_user_function_impl;
#[cfg(calling_method)]
use ext_php_rs::ffi::{zend_call_known_function, zend_hash_str_find_ptr_lc};
#[cfg(calling_array)]
use ext_php_rs::types::ZendHashTable;
#[cfg(calling_method)]
use ext_php_rs::types::ZendObject;
use ext_php_rs::types::Zval;
#[cfg(calling_class)]
use ext_php_rs::zend::ClassEntry;
use ext_php_rs::zend::{ExecutorGlobals, try_catch};

/// What PHP calls, held for as long as it may be called.
pub(crate) struct Callable(Zval);

/// `value`, to be called. Where it names a class, as `'Some::method'` does,
/// PHP asks an autoloader for the one it has not loaded.
///
/// # Errors
///
/// That it is no callable.
pub(crate) fn callable(value: &Zval) -> Result<Callable> {
    let held = value.dereference().shallow_clone();
    let called = guarded(|| held.is_callable());
    called.then_some(Callable(held)).ok_or(Error::Callable)
}

#[cfg(calling)]
/// The function `name`, or the static method, written as `Class::method`.
///
/// # Errors
///
/// That there is none.
pub(crate) fn named(name: &str) -> Result<Callable> {
    callable(&name.into_zval(false)?)
}

/// What `called` answers for `arguments`.
///
/// # Errors
///
/// That it threw, and then what it threw is pending.
pub(crate) fn call(called: &Callable, arguments: &[&dyn IntoZvalDyn]) -> Result<Zval> {
    let mut ended = 0;
    let answer = answered(arguments, |answer, count, handed| {
        // SAFETY: each pointer is to a value a frame above holds until PHP
        // is done: the callable, which PHP only reads, the answer, and
        // `count` arguments. Null stands for no object and no named ones.
        ended = unsafe {
            _call_user_function_impl(
                ptr::null_mut(),
                ptr::from_ref(&called.0).cast_mut(),
                answer,
                count,
                handed,
                ptr::null_mut(),
            )
        };
    });
    let failed = ended != 0 || ExecutorGlobals::has_exception();
    let answer = answer.ok().filter(|_| !failed);
    answer.ok_or(Error::Callable)
}

#[cfg(calling_method)]
/// What the method `name` of `object` answers for `arguments`. What it
/// threw is pending after, and its answer is then undefined, which is of no
/// type and is not null.
///
/// # Errors
///
/// That `object` has no such method.
pub(crate) fn method(
    object: &ZendObject,
    name: &str,
    arguments: &[&dyn IntoZvalDyn],
) -> Result<Zval> {
    // SAFETY: a live object's class lives as long as it does.
    let methods = unsafe { &raw const (*object.ce).function_table };
    // SAFETY: the table is that class's, and PHP reads as many bytes of the
    // name as it is told there are.
    let found = unsafe { zend_hash_str_find_ptr_lc(methods, name.as_ptr().cast(), name.len()) };
    let found = ptr::NonNull::new(found).ok_or(Error::Callable)?;
    answered(arguments, |answer, count, handed| {
        // SAFETY: what a class's table of methods holds is a function, called
        // on an object of that class. Each pointer is to a value a frame
        // above holds until PHP is done: the object, the answer, and `count`
        // arguments. Null stands for no named ones.
        unsafe {
            zend_call_known_function(
                found.as_ptr().cast(),
                ptr::from_ref(object).cast_mut(),
                object.ce,
                answer,
                count,
                handed,
                ptr::null_mut(),
            );
        }
    })
}

/// What `work` has PHP answer: it is handed where the answer goes, how many
/// arguments there are, and `arguments` as PHP is handed them. They are made
/// where a fatal error is caught, as PHP's allocator may meet one, and let go
/// of in one place, whether each could be made or not. The list of them is
/// held outside `guarded`, where the unwinding drops it: ext-php-rs's own
/// calls hold theirs where PHP jumps past it. The answer is left to PHP where
/// a fatal error ends the call, as PHP may have been making it still.
///
/// # Errors
///
/// That an argument is no value of PHP's, and then `work` does not run.
fn answered(
    arguments: &[&dyn IntoZvalDyn],
    work: impl FnOnce(*mut Zval, u32, *mut Zval),
) -> Result<Zval> {
    let count = u32::try_from(arguments.len())?;
    let mut answer = ManuallyDrop::new(Zval::new());
    // As long as it gets, so that nothing of Rust's grows where PHP may jump.
    let mut handed = Vec::with_capacity(arguments.len());
    let called = guarded(|| {
        let mut values = arguments.iter().map(|argument| argument.as_zval(false));
        let made = values.try_for_each(|value| value.map(|value| handed.push(value)));
        made.map(|()| work(&raw mut *answer, count, handed.as_mut_ptr()))
    });
    let answer = ManuallyDrop::into_inner(answer);
    let_go(&mut handed);
    called.map(|()| answer)
}

/// Lets go of each of `handed` where a fatal error and an exit are caught, as
/// the last to hold an object has PHP run its destructor. Each is out of the
/// list before it is let go of, so that it is let go of once.
fn let_go(handed: &mut [Zval]) {
    guarded(|| {
        for value in handed {
            drop(mem::take(value));
        }
    });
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
/// dropped or wiped, as a fatal error of PHP's jumps past it: no memory of
/// Rust's, and of PHP's none but what PHP takes back as the request ends.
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
