//! ISO 8601 durations, as schema.org's `Duration` writes a recipe's
//! cooking time or an episode's length: `PT1H30M`, `PT2M3.5S`, `P1DT2H`.
//!
//! A length of time is exact, and a year or a month has no one length, so
//! a duration that counts years or months is refused rather than guessed
//! at. A day is 24 hours and a week 7 days, as a length of time that is
//! not placed on a calendar has them.

use std::time::Duration;

use lunarlight_said::Message;
use lunarlight_units::time::{Unit, decimal, iso8601};

use crate::messages;

/// The longest duration read: 2⁶³ − 1 seconds and the nanoseconds of a
/// second less one, so that every language holds its seconds in a signed
/// 64-bit count. It is some 292 billion years.
pub const MOST_SECONDS: u64 = 9_223_372_036_854_775_807;

/// Why a text is not read as a duration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DurationError {
    /// It is not written as ISO 8601 writes a duration: `P`, then the
    /// years, months, weeks and days that are given, then `T` and the
    /// hours, minutes and seconds that are given, each a number and its
    /// letter, at least one of them, in that order, and only the last with
    /// a fraction.
    Syntax,
    /// It counts years or months, which have no one length.
    Calendar,
    /// It is longer than [`MOST_SECONDS`].
    TooLong,
}

impl DurationError {
    /// Every kind, in the order they are declared.
    pub const ALL: [Self; 3] = [Self::Syntax, Self::Calendar, Self::TooLong];

    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Syntax => "syntax",
            Self::Calendar => "calendar",
            Self::TooLong => "too_long",
        }
    }
}

impl DurationError {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Syntax => messages::duration_syntax(),
            Self::Calendar => messages::duration_calendar(),
            Self::TooLong => messages::duration_too_long(),
        }
    }
}

lunarlight_said::says!(DurationError);

impl std::error::Error for DurationError {}

/// What a part of a duration counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Counts {
    /// Years or months.
    Calendar,
    /// A unit of time of a fixed length.
    Time(Unit),
}

/// The letters of parts, each and what the part counts.
type Letters = [(u8, Counts)];

/// The letters of the parts before `T`, in the order they are written, and
/// of the parts after it.
const DATE: [(u8, Counts); 4] = [
    (b'Y', Counts::Calendar),
    (b'M', Counts::Calendar),
    (b'W', Counts::Time(Unit::Week)),
    (b'D', Counts::Time(Unit::Day)),
];
const TIME: [(u8, Counts); 3] = [
    (b'H', Counts::Time(Unit::Hour)),
    (b'M', Counts::Time(Unit::Minute)),
    (b'S', Counts::Time(Unit::Second)),
];

/// The length of time the ISO 8601 duration `text` writes.
///
/// `P`, then each of years, months, weeks and days that is given, then,
/// where any is given, `T` and each of hours, minutes and seconds that is,
/// each written as its number and its letter and in that order: `PT1H30M`,
/// `P1DT12H`, `P2W`. At least one part is given. A number is decimal
/// digits, and the last part written may have a fraction after a `.` or a
/// `,`, as ISO 8601 allows either: `PT1.5H` is ninety minutes. The letters
/// are read in either case. A part of a nanosecond is taken as a whole one,
/// as `units` reads a number of time, so that no length is read as shorter
/// than it is written.
///
/// # Errors
///
/// [`DurationError::Syntax`] for a text that is not written so, a sign,
/// a space or an empty text among them. [`DurationError::Calendar`] for
/// one that counts years or months other than none. [`DurationError::TooLong`]
/// for one longer than [`MOST_SECONDS`].
pub fn read_duration(text: &str) -> Result<Duration, DurationError> {
    let parts = parts(text).ok_or(DurationError::Syntax)?;
    let mut total = Duration::ZERO;
    for (number, counts) in parts {
        let unit = match counts {
            Counts::Time(unit) => unit,
            Counts::Calendar if number.bytes().all(|byte| matches!(byte, b'0' | b'.')) => continue,
            Counts::Calendar => return Err(DurationError::Calendar),
        };
        total = decimal(&number, unit)
            .and_then(|part| total.checked_add(part))
            .ok_or(DurationError::TooLong)?;
    }
    if total.as_secs() > MOST_SECONDS {
        return Err(DurationError::TooLong);
    }
    Ok(total)
}

/// The parts of `text`, each its number, with a `.` before any fraction,
/// and what it counts; `None` where it is not written as a duration.
///
/// `units` walks the parts; each letter here is one of the date's before
/// the `T` and of the time's after it, in their order and each at most
/// once, and only the last part has a fraction.
fn parts(text: &str) -> Option<Vec<(String, Counts)>> {
    let walked = iso8601::parts(text)?;
    let mut parts = Vec::with_capacity(walked.len());
    let (mut date, mut time): (&Letters, &Letters) = (&DATE, &TIME);
    for part in &walked {
        let letters = if part.timed() { &mut time } else { &mut date };
        let left = *letters;
        let found = left
            .iter()
            .position(|(listed, _)| char::from(*listed) == part.letter())?;
        let &(_, counts) = left.get(found)?;
        *letters = left.get(found.checked_add(1)?..)?;
        let number = match part.fraction() {
            Some(fraction) => format!("{}.{fraction}", part.whole()),
            None => part.whole().to_owned(),
        };
        parts.push((number, counts));
    }
    let (_, before) = walked.split_last()?;
    if before.iter().any(|part| part.fraction().is_some()) {
        return None;
    }
    Some(parts)
}

/// `duration` as ISO 8601 writes it, as `units` writes one: `PT`, then
/// its hours, minutes and seconds, each left out where it is none, and
/// `PT0S` for no time at all. Seconds have their fraction after a `.`, to
/// the nanosecond and without zeros after its last digit: `PT1H2M3S`,
/// `PT1H30M`, `PT0.25S`. A length of a day or more is written in hours,
/// `PT36H`, since what reads it as days on a calendar may count a day as
/// other than 24 hours.
#[must_use]
pub fn write_duration(duration: Duration) -> String {
    iso8601::write(duration)
}

#[cfg(test)]
mod tests;
