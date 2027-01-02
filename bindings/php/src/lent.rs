//! What PHP handed a call, lent to the crate the call runs: a randomizer to
//! draw from, or a callable to send with or to look a name up.
//!
//! A crate reaches either through a port that is `Sync`, which no value of
//! PHP's is, so the value is kept for the thread the call runs on, and the
//! port holds where: the number of the call that lent it. Two calls run on
//! one thread at once, where what one calls back calls the extension again
//! or a fiber waits in the midst of one, and each finds its own by its
//! number, whichever ends first.
//!
//! A value is kept as long as the call that lent it runs. PHP frees every
//! object as a request ends, so one kept past it would be freed memory to
//! the next: a fatal error that jumps past the call's frames lets it go
//! too, as `BailoutGuard` is for.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use ext_php_rs::zend::BailoutGuard;

thread_local! {
    /// What each call running on the thread lent, by its number.
    static LENT: RefCell<BTreeMap<u64, Rc<dyn Any>>> = const { RefCell::new(BTreeMap::new()) };
    /// The number the next call lends by.
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// Where a call's value is, for a port to hold: a number alone, which finds
/// nothing once the call is done, or on another thread.
#[derive(Debug, Clone, Copy)]
pub(crate) struct At(u64);

impl At {
    /// The `T` lent there, or none.
    pub(crate) fn lent<T: 'static>(self) -> Option<Rc<T>> {
        let lent = LENT.with_borrow(|lent| lent.get(&self.0).cloned())?;
        lent.downcast().ok()
    }
}

/// The `T` lent last of those whose calls still run, or none: for a port
/// that outlives the call it is made in, and cannot hold where each later
/// call lends.
#[cfg(feature = "crypto")]
pub(crate) fn last<T: 'static>() -> Option<Rc<T>> {
    LENT.with_borrow(|lent| {
        let mut newest = lent.values().rev().cloned();
        newest.find_map(|lent| lent.downcast().ok())
    })
}

/// A value lent for as long as this lives.
pub(crate) struct Lent<T: 'static>(BailoutGuard<Entry<T>>);

impl<T: 'static> Lent<T> {
    /// Lends `value`.
    pub(crate) fn of(value: T) -> Self {
        let at = NEXT.get();
        NEXT.set(at.wrapping_add(1));
        let value = Rc::new(value);
        LENT.with_borrow_mut(|lent| lent.insert(at, Rc::<T>::clone(&value)));
        Self(BailoutGuard::new(Entry { at, value }))
    }

    /// Where it is lent.
    pub(crate) fn at(&self) -> At {
        At(self.0.at)
    }

    /// The value.
    pub(crate) fn value(&self) -> &T {
        &self.0.value
    }
}

/// A value's place among those lent, which it leaves as it drops.
struct Entry<T> {
    at: u64,
    value: Rc<T>,
}

impl<T> Drop for Entry<T> {
    fn drop(&mut self) {
        // Taken out first and dropped after, with `value`: what is dropped
        // may be PHP's last hold on an object, whose destructor is the
        // application's code and may lend again.
        let taken = LENT.with_borrow_mut(|lent| lent.remove(&self.at));
        drop(taken);
    }
}
