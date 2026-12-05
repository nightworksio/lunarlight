//! What a fake holds.

use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// What a fake holds, for whoever shares the fake, one at a time.
///
/// It is not shown. A fake is handed what the real thing is, credentials among
/// it, and a test that fails prints what it has.
#[derive(Default)]
pub(crate) struct Held<T>(Mutex<T>);

impl<T> Held<T> {
    /// A test that panicked while it held the lock has already failed, so
    /// another that shares the fake is told what it holds and not of that.
    pub(crate) fn lock(&self) -> MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T> From<T> for Held<T> {
    fn from(value: T) -> Self {
        Self(Mutex::new(value))
    }
}

impl<T> fmt::Debug for Held<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("..")
    }
}
