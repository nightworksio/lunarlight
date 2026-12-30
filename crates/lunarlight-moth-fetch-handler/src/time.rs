//! An instant as JavaScript counts one, in milliseconds since the epoch.

use std::time::{Duration, SystemTime};

/// The time `milliseconds` after the Unix epoch, where it is a time: a
/// whole number of milliseconds, none before the epoch.
///
/// A runtime hands an instant over as JavaScript's number of milliseconds,
/// which is read back through its decimal writing: one that is not a whole
/// number, or is negative, infinite or not a number, is written as no `u64`
/// is.
#[must_use]
pub fn instant(milliseconds: f64) -> Option<SystemTime> {
    let milliseconds = milliseconds.to_string().parse::<u64>().ok()?;
    SystemTime::UNIX_EPOCH.checked_add(Duration::from_millis(milliseconds))
}

/// `at` as the milliseconds since the epoch JavaScript counts an instant in,
/// what is left of a millisecond let go: the epoch for an instant before it.
///
/// It is written in decimal and read back, as an instant's milliseconds are
/// a whole number far below 2^53, which a double holds exactly.
#[must_use]
pub fn millis(at: SystemTime) -> f64 {
    let since = at.duration_since(SystemTime::UNIX_EPOCH);
    span_millis(since.unwrap_or_default())
}

/// `span` in the milliseconds JavaScript counts a time in, what is left of a
/// millisecond let go: a whole number, which a double holds exactly below
/// 2^53 milliseconds, some 285,000 years.
#[must_use]
pub fn span_millis(span: Duration) -> f64 {
    span.as_millis().to_string().parse().unwrap_or(f64::MAX)
}

#[cfg(test)]
mod tests;
