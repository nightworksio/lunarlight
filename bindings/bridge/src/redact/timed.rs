//! How long what was learned is held, as a host says it: by its clock, and how
//! many values are many.

use std::num::NonZeroUsize;

use jiff::Timestamp;
use lunarlight_clock::Clock;

use crate::failure::Failure;
use crate::instant::Instant;

/// The host's clock, read through the function a host hands over. One that
/// cannot be read is read as the first instant there is: a clock cannot
/// refuse, and at any later instant a value that is still good could be let
/// go.
pub(crate) struct Read<F>(pub(crate) F);

impl<F: Fn() -> Option<Instant> + Send + Sync> Clock for Read<F> {
    fn now(&self) -> Timestamp {
        (self.0)().map_or(Timestamp::MIN, Instant::timestamp)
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

#[cfg(test)]
mod tests;
