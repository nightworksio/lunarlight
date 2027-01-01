//! The clock of a host that cannot be called back.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::failure::Failure;
use crate::secret::instant;

/// A clock the host tells the time, for a host that cannot be called back:
/// it sets the time before it calls in, and every clone tells the same.
/// Until it is set it tells the first instant there is, at which no value
/// is let go, and so it does where it was last told a time no clock tells.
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

    /// Tells it the time, `millis` milliseconds after the Unix epoch, or
    /// that there is none to tell, `NaN`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where no timestamp holds that time:
    /// it is before the first there is or past the last. The clock has then
    /// been told none, so no value is let go by it.
    pub fn set(&self, millis: f64) -> Result<(), Failure> {
        let told = millis.is_nan() || instant(millis).is_some();
        let now = if told { millis } else { f64::NAN };
        self.0.store(now.to_bits(), Ordering::Relaxed);
        if told {
            Ok(())
        } else {
            Err(Failure::new(
                Failure::REQUEST,
                "the time is none a clock tells: before the year -9999, or past the year 9999",
            ))
        }
    }

    /// The time it was told last, in milliseconds after the Unix epoch, or
    /// `NaN` where it was told none.
    #[must_use]
    pub fn now(&self) -> f64 {
        f64::from_bits(self.0.load(Ordering::Relaxed))
    }
}
