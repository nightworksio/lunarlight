//! A wall-clock time in a zone as the one instant it stands for, the times
//! the clocks skip and repeat included.
//!
//! Twice a year in many zones a wall clock does not name one instant. When
//! the clocks go forward a stretch of times is skipped, and when they go back
//! a stretch is lived twice. A time of day read against a zone is answered
//! one way here, for every schedule and every window:
//!
//! - A time the clocks skip happens at the instant they jump, because that is
//!   when the time is passed: a job set for half past two on the night the
//!   clocks go from two to three runs at three, rather than not at all.
//! - A time the clocks repeat happens the first time it is reached: a job set
//!   for half past two on the night the clocks go from three back to two
//!   runs once, rather than twice.
//!
//! The conversion is left to the zone's rules as the time zone database
//! writes them, never to arithmetic on an offset, which would be an hour
//! wrong for half of every year.

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::{AmbiguousOffset, TimeZone};

/// The instant `wall` stands for in `zone`, as the module says, or nothing
/// where it is past the instants `jiff` holds.
pub(crate) fn instant(zone: &TimeZone, wall: DateTime) -> Option<Timestamp> {
    match zone.to_ambiguous_timestamp(wall).offset() {
        AmbiguousOffset::Unambiguous { offset } => offset.to_timestamp(wall).ok(),
        // The offset before a fold is the larger, so it reads the wall clock
        // as the earlier of the two instants.
        AmbiguousOffset::Fold { before, .. } => before.to_timestamp(wall).ok(),
        // Read with the offset after the gap, the wall clock is an instant
        // before the jump; the jump is the next transition from there.
        AmbiguousOffset::Gap { after, .. } => {
            let before_the_jump = after.to_timestamp(wall).ok()?;
            zone.following(before_the_jump)
                .next()
                .map(|transition| transition.timestamp())
        }
    }
}

#[cfg(test)]
mod tests;
