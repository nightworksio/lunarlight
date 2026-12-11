//! A number read as a span of time, as a service names a wait in a body:
//! Discord's `retry_after` in seconds, Matrix's `retry_after_ms` in
//! milliseconds.
//!
//! The number is read as it is written, in decimal, and not through a
//! double: `2500.5` milliseconds is 2.5005 seconds exactly, and `1e3`
//! milliseconds a second, in every language that reads it so.

use std::time::Duration;

use lunarlight_units::time::{self, Unit};

/// What a number of time counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeUnit {
    /// Seconds: `1.5`.
    Seconds,
    /// Milliseconds: `2500`.
    Millis,
}

impl TimeUnit {
    /// The unit of time it counts.
    const fn unit(self) -> Unit {
        match self {
            Self::Seconds => Unit::Second,
            Self::Millis => Unit::Millisecond,
        }
    }
}

/// The span of time `number`, written as JSON writes a number, counts in
/// `unit`, or nothing where it is less than nothing or longer than a
/// [`Duration`] holds.
///
/// A part of a nanosecond is taken as a whole one, so that a wait is never
/// shorter than the number asks. Zero, `-0` among its spellings, is no
/// time at all. It is read as `units` reads a number of a unit in decimal,
/// so a header's wait and a body's are read alike.
pub(crate) fn duration(number: &str, unit: TimeUnit) -> Option<Duration> {
    time::decimal(number, unit.unit())
}

#[cfg(test)]
mod tests;
