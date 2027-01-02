//! The clock of a host that cannot be called back.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use crate::instant::Instant;

/// What is held where no time was told, which no instant is.
const UNTOLD: i64 = i64::MIN;

/// A clock the host tells the time, for a host that cannot be called back:
/// it sets the time before it calls in, and every clone tells the same.
/// Until it is set it tells the first instant there is, at which no value
/// is let go, and so it does where it was last told none.
#[derive(Debug, Clone)]
pub struct Told(Arc<AtomicI64>);

impl Default for Told {
    fn default() -> Self {
        Self(Arc::new(AtomicI64::new(UNTOLD)))
    }
}

impl Told {
    /// A clock that has not been told the time.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Tells it the time, or that there is none to tell, as a host does whose
    /// clock reads a time past those an [`Instant`] holds: no value is then
    /// let go by it.
    pub fn set(&self, now: Option<Instant>) {
        let told = now.map_or(UNTOLD, Instant::milliseconds);
        self.0.store(told, Ordering::Relaxed);
    }

    /// The time it was told last, or none where it was told none.
    #[must_use]
    pub fn now(&self) -> Option<Instant> {
        Instant::of(self.0.load(Ordering::Relaxed)).ok()
    }
}
