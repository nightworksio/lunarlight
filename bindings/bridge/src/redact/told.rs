//! The clock of a host that cannot be called back.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// A clock the host tells the time, for a host that cannot be called back:
/// it sets the time before it calls in, and every clone tells the same.
/// Until it is set it tells the first instant there is, at which no value
/// is let go.
#[derive(Debug, Clone)]
pub struct Told(Arc<AtomicU64>);

impl Default for Told {
    fn default() -> Self {
        Self(Arc::new(AtomicU64::new(f64::NAN.to_bits())))
    }
}

impl Told {
    /// A clock that has not been told the time.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Tells it the time, `millis` milliseconds after the Unix epoch.
    pub fn set(&self, millis: f64) {
        self.0.store(millis.to_bits(), Ordering::Relaxed);
    }

    /// The time it was told last, in milliseconds after the Unix epoch, or
    /// `NaN` where it was told none.
    #[must_use]
    pub fn now(&self) -> f64 {
        f64::from_bits(self.0.load(Ordering::Relaxed))
    }
}
