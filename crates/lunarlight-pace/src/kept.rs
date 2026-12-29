//! The port a breaker is kept through, and one that keeps it in memory.

use std::future::{Future, ready};
use std::sync::{Mutex, MutexGuard, PoisonError};

use lunarlight_backoff::Breaker;
pub use lunarlight_port::Boxed;
use lunarlight_said::Message;
use lunarlight_secret::withheld::Quoted;

use crate::messages;

/// Why a store could not read or write a breaker.
///
/// It holds the store's own words as a [`Quoted`], with every credential in
/// them withheld, so neither it nor a refusal that carries it can print one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptError(Quoted);

impl KeptError {
    /// A store that failed for `reason`. A store's own error can quote what
    /// it connects with, such as a database address with its password, so
    /// what reads as a credential is withheld here, before anything keeps it.
    #[must_use]
    pub fn new(reason: impl Into<String>) -> Self {
        Self(Quoted::new(reason.into()))
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one, the same
    /// as the [`Tripped`](crate::Tripped) that carries it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unkept"
    }
}

impl KeptError {
    fn message(&self) -> Message<'_> {
        messages::breaker_store(self.0.as_str())
    }
}

lunarlight_said::says!(KeptError);

impl std::error::Error for KeptError {}

lunarlight_port::port! {
    /// Where a [`Breaker`] is kept.
    ///
    /// It is a port because only the application knows what its processes
    /// share: isolates and workers that share no memory keep one breaker in
    /// a store they all reach, as a value it writes as JSON. [`Held`] keeps
    /// one in memory, for a breaker of one process.
    ///
    /// A breaker is changed by reading it and writing it back only where the
    /// store still holds what was read, as a key-value store's conditional
    /// write does. With a read and then a plain write, two processes that
    /// both read a half-open breaker would both let a trial through.
    ///
    /// A reference to a store, a `Box` of one and an `Arc` of one are each a
    /// store.
    pub trait Kept: Sync {
        /// The breaker as it is kept: a closed one where none is.
        fn read(&self) -> impl Future<Output = Result<Breaker, KeptError>> + Send => read_boxed;

        /// Writes `now` where the store still holds `read`, and answers
        /// whether it did. A breaker that was never written holds a closed
        /// one.
        fn swap(&self, read: Breaker, now: Breaker) -> impl Future<Output = Result<bool, KeptError>> + Send => swap_boxed;
    }

    /// [`Kept`] as a trait object: every `Kept` is one, and a `dyn DynKept`
    /// is a [`Kept`] again, so code written against `impl Kept` takes
    /// either.
    pub trait DynKept;
}

/// A breaker kept in memory, for a breaker of one process: its requests
/// share it, and another process keeps one of its own.
///
/// ```
/// use lunarlight_backoff::Breaker;
/// use lunarlight_pace::Held;
///
/// assert_eq!(Held::default().breaker(), Breaker::CLOSED);
/// ```
#[derive(Debug, Default)]
pub struct Held(Mutex<Breaker>);

impl Held {
    /// A breaker kept in memory, starting as `breaker`.
    #[must_use]
    pub const fn new(breaker: Breaker) -> Self {
        Self(Mutex::new(breaker))
    }

    /// The breaker as it is.
    #[must_use]
    pub fn breaker(&self) -> Breaker {
        *self.held()
    }

    /// Nothing panics while it holds the breaker, and a breaker that was
    /// held by a thread that panicked elsewhere is still right.
    fn held(&self) -> MutexGuard<'_, Breaker> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Kept for Held {
    fn read(&self) -> impl Future<Output = Result<Breaker, KeptError>> + Send {
        ready(Ok(self.breaker()))
    }

    fn swap(
        &self,
        read: Breaker,
        now: Breaker,
    ) -> impl Future<Output = Result<bool, KeptError>> + Send {
        let mut held = self.held();
        let same = *held == read;
        if same {
            *held = now;
        }
        ready(Ok(same))
    }
}
