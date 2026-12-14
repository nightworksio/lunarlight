//! What a value every request shares holds behind its lock.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// What a value shared through `&self` holds, as a cookie jar and a
/// session are, which every request a client sends reads and changes.
///
/// Its lock is taken even where a panic poisoned it. Each holder changes
/// what it holds in steps that each leave it whole, a cookie set or
/// dropped, a token kept or forgotten, so what a panic leaves is still
/// what it was or what it became, and refusing every later request for it
/// would turn one failure into all of them. A holder's `Debug` takes the
/// lock the same way, so it says what is held whatever came before.
pub(crate) struct Shared<T>(Mutex<T>);

impl<T> Shared<T> {
    /// `value`, held behind a lock.
    pub(crate) const fn new(value: T) -> Self {
        Self(Mutex::new(value))
    }

    /// What is held, the lock taken until the guard is dropped, poisoned
    /// or not.
    pub(crate) fn lock(&self) -> MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T: Default> Default for Shared<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use super::*;

    #[test]
    fn what_is_held_is_read_and_changed_through_the_lock() {
        let shared: Shared<Vec<u8>> = Shared::default();
        assert!(shared.lock().is_empty());
        shared.lock().push(1);
        assert_eq!(*shared.lock(), [1]);
        assert_eq!(*Shared::new(7).lock(), 7);
    }

    #[test]
    fn a_lock_a_panic_poisoned_is_taken_all_the_same() {
        let shared = Shared::new(vec![1]);
        let panicked = catch_unwind(AssertUnwindSafe(|| {
            let mut held = shared.lock();
            held.push(2);
            panic!("a panic while the lock is held");
        }));
        assert!(panicked.is_err());
        assert!(shared.0.is_poisoned());
        assert_eq!(*shared.lock(), [1, 2]);
    }
}
