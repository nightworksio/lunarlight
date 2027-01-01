//! How long what was learned is held, as a host says it: by its clock, for so
//! many seconds, and how many values are many.

use std::num::NonZeroUsize;

use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;

use crate::failure::Failure;
use crate::secret::instant;

/// The host's clock, read through the function a host hands over.
pub(crate) struct Read<F>(pub(crate) F);

impl<F: Fn() -> f64 + Send + Sync> Clock for Read<F> {
    fn now(&self) -> Timestamp {
        instant((self.0)(), Timestamp::MIN)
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
/// A [`Failure`] of kind `request` where it is no number, or is longer than
/// a duration can be. The message is the surface's own: saying jiff's would
/// carry the words of every error jiff has into every build of it.
pub(super) fn seconds(seconds: f64) -> Result<SignedDuration, Failure> {
    SignedDuration::try_from_secs_f64(seconds).map_err(|_| {
        Failure::new(
            Failure::REQUEST,
            "the seconds are no duration: not a number, or past what one holds",
        )
    })
}
