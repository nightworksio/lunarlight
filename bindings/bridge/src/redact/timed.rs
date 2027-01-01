//! How long what was learned is held, as a host says it: by its clock, for so
//! many seconds, and how many values are many.

use std::num::NonZeroUsize;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::Clock;

use crate::failure::Failure;
use crate::secret::instant;

/// The host's clock, read through the function a host hands over. A time no
/// timestamp holds is read as the first instant there is, as one that cannot
/// be read is: a clock cannot refuse, and at any later instant a value that is
/// still good could be let go.
pub(crate) struct Read<F>(pub(crate) F);

impl<F: Fn() -> f64 + Send + Sync> Clock for Read<F> {
    fn now(&self) -> Timestamp {
        instant((self.0)()).unwrap_or(Timestamp::MIN)
    }
}

/// `count` as a count above 0.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where it is 0, which says what `what` is.
pub(super) fn counted(count: u32, what: &str) -> Result<NonZeroUsize, Failure> {
    usize::try_from(count)
        .ok()
        .and_then(NonZeroUsize::new)
        .ok_or_else(|| Failure::new(Failure::REQUEST, format_args!("{what} is 0")))
}

/// `seconds` as a duration, to the nanosecond.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where it is no number, is below none, or
/// is longer than a duration can be: a margin below none would let a value
/// go before it expires.
pub(super) fn seconds(seconds: f64) -> Result<Duration, Failure> {
    Duration::try_from_secs_f64(seconds).map_err(|_| {
        Failure::new(
            Failure::REQUEST,
            "the seconds are no duration: not a number, below none, or past what one holds",
        )
    })
}

#[cfg(test)]
mod tests;
