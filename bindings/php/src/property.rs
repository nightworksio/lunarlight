//! A property written as the code of its own class writes it: what an
//! exception's message and the throwable before it are written by, which
//! PHP keeps from every other scope.

use std::ptr;

use ext_php_rs::ffi::zend_std_write_property;
use ext_php_rs::types::{ZendObject, ZendStr, Zval};
use ext_php_rs::zend::{ClassEntry, ExecutorGlobals};

/// Writes `value` into the property `name` of `object` as the code of the
/// class `scope` does, which may write the protected properties of its
/// family and the private ones it declares itself.
///
/// It is for `Exception`'s own `message` and `previous` alone, which hold
/// no type a value can fail and run no hook, so the write returns and the
/// scope is restored. A typed or hooked property may bail out of the
/// write, past any guard of Rust's, and leave the executor in `scope`.
pub(crate) fn written(
    object: &mut ZendObject,
    scope: *mut ClassEntry,
    name: &str,
    value: &mut Zval,
) {
    let mut name = ZendStr::new(name, false);
    // The scope a property is written from is the executor's, which an
    // internal function sets nothing of: `fake_scope` stands in for it, as
    // PHP's `zend_update_property_ex` sets it, and is restored after. The
    // guard is let go before PHP is called, which may read the globals.
    let before = {
        let mut globals = ExecutorGlobals::get_mut();
        let before = globals.fake_scope;
        globals.fake_scope = scope;
        before
    };
    // SAFETY: `object` is a live object of a class of `scope`'s family, which
    // declares the property; `name` and `value` live for the call. The
    // standard handler copies `value` and takes a reference of its own, so
    // dropping ours after is sound; it answers where it wrote, which is
    // PHP's to keep.
    unsafe {
        zend_std_write_property(object, &raw mut *name, value, ptr::null_mut());
    }
    ExecutorGlobals::get_mut().fake_scope = before;
}
