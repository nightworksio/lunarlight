//! Two objects of the extension are equal only where they are one object.
//!
//! PHP's `==` on two objects asks the `compare` handler of the first. The
//! one ext-php-rs gives every class compares the properties PHP sees, which
//! are the getters the class declares. An object of the extension keeps its
//! state in Rust, and no property shows all of it: a secret's value never.
//! So two secrets of different values, two different addresses or two keys
//! would be equal, and a check written with `==` or `in_array` would pass
//! for any of them, which is the worst way for a check to fail.
//!
//! Every class the extension registers has the handler here instead. Two
//! distinct objects are never equal, and an object is equal to itself:
//! `==` answers as `===` does, `<` and `>` answer false, and `in_array`
//! finds an object only where that object is in the list. A class whose
//! values may be alike says so by a method of its own, such as
//! `Secret::sameAs` and `Address::same`. An object compared with a value
//! that is no object is compared as PHP compares any object with it.

use std::ffi::c_int;
use std::ptr;
use std::sync::{Mutex, PoisonError};

use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::ffi::zend_std_compare_objects;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ZendObjectHandlers;

/// `ZEND_UNCOMPARABLE`, what a `compare` handler answers for two values
/// that are neither equal nor ordered.
const UNCOMPARABLE: c_int = 1;

/// What gives each class registered by [`Classes::identity_class`] the
/// handler, run as the module starts.
static CLASSES: Mutex<Vec<fn()>> = Mutex::new(Vec::new());

/// How the extension registers a class: as ext-php-rs does, with the
/// `compare` handler of this module, so that no class is left with the one
/// that compares properties.
pub(crate) trait Classes {
    /// Registers `T`'s class, whose objects are equal to themselves alone.
    fn identity_class<T: RegisteredClass>(self) -> Self;
}

impl Classes for ModuleBuilder<'_> {
    fn identity_class<T: RegisteredClass>(self) -> Self {
        CLASSES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(compared_by_identity::<T>);
        self.class::<T>()
    }
}

/// Gives every class registered so far the handler. It runs as the module
/// starts, before PHP runs a request on any thread, and again where a SAPI
/// starts the module again, which writes the same handler again.
pub(crate) fn startup() {
    let classes = CLASSES.lock().unwrap_or_else(PoisonError::into_inner);
    for class in &*classes {
        class();
    }
}

/// Writes the handler into `T`'s handlers, which every object of `T` points
/// at, and which ext-php-rs holds `T`'s objects to by their address alone:
/// the table is changed in place, never swapped.
fn compared_by_identity<T: RegisteredClass>() {
    let metadata = T::get_metadata();
    let handlers = ptr::from_ref(metadata.handlers());
    // The address of the handlers, with the provenance of the `static` they
    // are a field of, which a shared reference to the static may write
    // where it is interior mutable, as the handlers are.
    let table = ptr::from_ref(metadata)
        .cast_mut()
        .with_addr(handlers.addr())
        .cast::<ZendObjectHandlers>();
    // SAFETY: `handlers()` answers the value of a `OnceCell` field of
    // `T`'s metadata, initialised by that call: a `OnceCell` keeps its
    // value inline, inside the `UnsafeCell` it is written through, so
    // `table`, which has the provenance of the metadata, may write it. It
    // is written as the module starts, before PHP runs a request on any
    // thread, so nothing reads it meanwhile, and every reference ext-php-rs
    // takes to the table is taken after. Only the `compare` slot changes,
    // which no Rust code reads: PHP reads it through each object.
    unsafe { (*table).compare = Some(compared) };
}

/// The `compare` handler of every class: two distinct objects are
/// uncomparable, so neither equal nor ordered; anything else is compared as
/// PHP's standard handler compares it, which answers equal for an object and
/// itself, and casts an object compared with a value that is no object.
unsafe extern "C" fn compared(first: *mut Zval, second: *mut Zval) -> c_int {
    // SAFETY: PHP hands the handler the two values it compares, each null
    // or live for the call.
    let first_value = unsafe { first.as_ref() };
    // SAFETY: as above.
    let second_value = unsafe { second.as_ref() };
    let distinct = first_value
        .and_then(Zval::object)
        .zip(second_value.and_then(Zval::object))
        .is_some_and(|(one, other)| !ptr::eq(one, other));
    if distinct {
        return UNCOMPARABLE;
    }
    // SAFETY: the two values PHP handed the handler, as above, of which one
    // is an object, which is what PHP's standard handler is called with.
    unsafe { zend_std_compare_objects(first, second) }
}
