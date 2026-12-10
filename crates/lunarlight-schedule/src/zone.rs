//! A wall-clock time in a zone as the one instant it stands for, the times
//! the clocks skip and repeat included.
//!
//! Twice a year in many zones a wall clock does not name one instant. When
//! the clocks go forward a stretch of times is skipped, and when they go back
//! a stretch is lived twice. A time the clocks repeat happens the first time
//! it is reached, whoever asks: a job set for half past two on the night the
//! clocks go from three back to two runs once, rather than twice. A time the
//! clocks skip is answered one of two ways, which the caller names with a
//! [`Gap`]:
//!
//! - [`Gap::Jump`]: it happens at the instant the clocks jump, because that
//!   is when the time is passed. A job set for half past two on the night the
//!   clocks go from two to three runs at three, rather than not at all. Every
//!   schedule and window of this crate reads its times so.
//! - [`Gap::Shift`]: it is read with the offset from before the gap, so it
//!   moves on by the gap's length: half past two is half past three. This is
//!   how RFC 5545 places such a time (its section 3.3.5), so a calendar's
//!   events keep their length across the night.
//!
//! The conversion is left to the zone's rules as the time zone database
//! writes them, never to arithmetic on an offset, which would be an hour
//! wrong for half of every year.

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::{AmbiguousOffset, TimeZone};

/// What a wall-clock time the clocks skip stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Gap {
    /// The instant the clocks jump over it: once, however many skipped times
    /// are asked for.
    Jump,
    /// The time read with the offset from before the gap, which is as far
    /// past the jump as the time is past the gap's start.
    Shift,
}

/// The instant `wall` stands for in `zone`, as the module says, a time the
/// clocks skip read as `gap` says, or nothing where it is past the instants
/// `jiff` holds.
#[must_use]
pub fn instant(zone: &TimeZone, wall: DateTime, gap: Gap) -> Option<Timestamp> {
    match zone.to_ambiguous_timestamp(wall).offset() {
        AmbiguousOffset::Unambiguous { offset } => offset.to_timestamp(wall).ok(),
        // The offset before a fold is the larger, so it reads the wall clock
        // as the earlier of the two instants.
        AmbiguousOffset::Fold { before, .. } => before.to_timestamp(wall).ok(),
        AmbiguousOffset::Gap { before, .. } if gap == Gap::Shift => before.to_timestamp(wall).ok(),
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
