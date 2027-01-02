//! A value held by one holder at a time, the others waiting their turn.

use std::fmt;
use std::future::Future;
use std::num::NonZeroUsize;
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};

use crate::line::{Entering, Line, Turn};

/// A value that one holder has at a time, and that the others wait for in
/// the order they came.
///
/// It is shared by reference, or in an `Arc` where its holders outlive
/// the place it was made in, and is `Send` and `Sync` where its value is
/// `Send`.
///
/// One that several requests of a Cloudflare Worker share is waited for inside
/// `apart` of `lunarlight-apart`, as the [crate](crate) says.
///
/// It prints as its name alone: the value may be a credential, and what
/// is waited for is not what a log is read for.
pub struct Lock<T> {
    line: Line,
    value: Mutex<T>,
}

impl<T> Lock<T> {
    /// A lock that nobody holds, over `value`.
    #[must_use]
    pub const fn new(value: T) -> Self {
        Self {
            line: Line::new(NonZeroUsize::MIN),
            value: Mutex::new(value),
        }
    }

    /// Waits for the turn, behind every wait that was polled before this
    /// one, and answers the guard that holds it.
    ///
    /// Nothing is asked for until the wait is polled. Dropped before it
    /// answers, it gives up its place, and the next in line is woken where
    /// it had been woken for the turn.
    pub fn lock(&self) -> impl Future<Output = Guard<'_, T>> + Send
    where
        T: Send,
    {
        Wait {
            lock: self,
            entering: self.line.enter(),
        }
    }

    /// Takes the turn where nobody holds it and nobody waits for it, and
    /// answers nothing otherwise: it never waits, and never goes before a
    /// wait.
    #[must_use]
    pub fn try_lock(&self) -> Option<Guard<'_, T>> {
        let turn = self.line.try_enter()?;
        Some(Guard {
            lock: self,
            _turn: turn,
        })
    }

    /// The value, the lock being done with.
    ///
    /// A holder that panicked left it as it was at that moment, and it is
    /// handed back so.
    #[must_use]
    pub fn into_inner(self) -> T {
        self.value
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T> fmt::Debug for Lock<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lock").finish_non_exhaustive()
    }
}

/// The turn at a [`Lock`], which is let go of as this is dropped: the wait
/// at the head of the line is woken to take it.
///
/// It is held across a wait where the work it guards waits, and is `Send`
/// where the value is. It prints as its name alone, as its lock does.
#[must_use = "the turn is let go of as soon as its guard is dropped"]
pub struct Guard<'a, T> {
    lock: &'a Lock<T>,
    /// Let go of as the guard is dropped.
    _turn: Turn<'a>,
}

impl<T> Guard<'_, T> {
    /// The value, to read and to change, for a stretch of code that does
    /// not wait.
    ///
    /// What it answers is the standard library's guard, which is not
    /// `Send`: a future that must be `Send` cannot keep it across a wait,
    /// and the compiler says so. It takes the guard by `&mut`, so the
    /// value is lent to one place at a time. The value is read as a
    /// holder that panicked left it: this lock does not poison.
    pub fn value(&mut self) -> MutexGuard<'_, T> {
        self.lock
            .value
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T> fmt::Debug for Guard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Guard").finish_non_exhaustive()
    }
}

/// A wait for the turn at a [`Lock`]. Dropped, it gives up its place as
/// the wait at its line does.
struct Wait<'a, T> {
    lock: &'a Lock<T>,
    entering: Entering<'a>,
}

impl<'a, T> Future for Wait<'a, T> {
    type Output = Guard<'a, T>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let wait = self.get_mut();
        let lock = wait.lock;
        Pin::new(&mut wait.entering)
            .poll(context)
            .map(|turn| Guard { lock, _turn: turn })
    }
}

#[cfg(test)]
mod tests;
