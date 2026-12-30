//! Lengths of time and rates, read and written in words: `250ms`, `45s`,
//! `30m`, `12h`, `14d`, `2w`, and `5/m`.
//!
//! A configuration says how long to wait, how long to keep something and
//! how often to allow it, and each program that reads such a setting for
//! itself reads a different set of spellings: one takes `1.5h`, another
//! refuses it, one takes `M` for a minute, another for a month. Here each
//! unit has one symbol, as a size's does, and the rules are a size's:
//!
//! - [`read`]: a whole number and a unit's symbol, `30m` or `30 m`, with
//!   ASCII white space around both and between them. A symbol in another
//!   case is refused, since `M` is a month to some programs, and so is a
//!   number with no unit, which is seconds to one program and milliseconds
//!   to another. A slip of a symbol is refused with the symbol it most
//!   likely meant. A month and a year are no fixed length, and are no unit
//!   here.
//! - [`write`](fn@write): a length of time in the largest unit that holds it
//!   whole, `90m` and not `1.5h`, so that [`read`] reads it back as it was:
//!   none at all is `0s`.
//! - [`Rate`]: a whole count, a slash and a unit, `120/m`, read and written
//!   as it is, and compared with another by what each allows over any
//!   length of time.
//! - [`decimal`]: a number of a unit, a fraction and an exponent among it,
//!   read exactly as it is written in decimal, to the nanosecond, a part of
//!   one taken as a whole one: a wait a service names, `1.5` seconds or
//!   `2500.5` milliseconds. It is the only reading here past whole
//!   milliseconds and past [`MOST_MILLISECONDS`], as long as a
//!   [`Duration`] holds, since a service's wait is read to the nanosecond.
//! - [`iso8601`]: a duration as ISO 8601 writes one, `P1DT2H30M`, walked
//!   into its parts for a reader that holds them to its own rules, and a
//!   length of time written as `PT1H30M`.
//!
//! ```
//! use core::time::Duration;
//!
//! use lunarlight_units::time::{self, Error, Rate, Unit};
//!
//! assert_eq!(time::read("30m"), Ok(Duration::from_secs(1_800)));
//! assert_eq!(time::write(Duration::from_secs(5_400)).as_deref(), Some("90m"));
//! assert_eq!(time::write(Duration::from_secs(172_800)).as_deref(), Some("2d"));
//! assert_eq!(time::write(Duration::MAX), None);
//! assert_eq!(time::read("1.5h"), Err(Error::Number));
//! assert_eq!(time::read("30M"), Err(Error::Ambiguous));
//! assert_eq!(time::read("5hh"), Err(Error::Unit { meant: Some("h") }));
//!
//! let rate = Rate::read("120/m")?;
//! assert_eq!(rate.per(), Unit::Minute);
//! assert_eq!(rate.to_string(), "120/m");
//! assert!(Rate::read("3/s")?.exceeds(&rate));
//! # Ok::<(), Error>(())
//! ```
//!
//! A length of time is counted in whole milliseconds, the smallest unit,
//! and is at most [`MOST_MILLISECONDS`], the most every language holds as
//! a whole number, so no language reads a length another cannot. Every text
//! is held to [`MOST_TEXT_BYTES`] before it is read, a number [`decimal`]
//! reads to [`MOST_DECIMAL_BYTES`], and an error is the kind of fault
//! alone, holding nothing of the text.

use core::fmt;
use core::num::NonZeroU32;
use core::time::Duration;

mod decimal;
mod error;
pub mod iso8601;

pub use decimal::{MOST_DECIMAL_BYTES, decimal};
pub use error::Error;

use crate::MOST_TEXT_BYTES;

/// The most milliseconds a length of time is: 2⁵³ − 1, the most a
/// JavaScript number holds whole, about 285,000 years. Every language reads
/// it alike, and no wait or retention a person writes comes near it.
pub const MOST_MILLISECONDS: u64 = 9_007_199_254_740_991;

/// A unit of time, with one length and one symbol.
///
/// A month and a year have no one length, and a unit below a millisecond is
/// finer than any setting a person writes, so neither is here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Unit {
    /// `ms`, a millisecond.
    Millisecond,
    /// `s`, a second.
    Second,
    /// `m`, a minute. Only the small letter: `M` is a month to some
    /// programs.
    Minute,
    /// `h`, an hour.
    Hour,
    /// `d`, a day of 24 hours.
    Day,
    /// `w`, a week of 7 days.
    Week,
}

impl Unit {
    /// Every unit, smallest first.
    pub const ALL: [Self; 6] = [
        Self::Millisecond,
        Self::Second,
        Self::Minute,
        Self::Hour,
        Self::Day,
        Self::Week,
    ];

    /// Its symbol, the one spelling it is written and read in.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Millisecond => "ms",
            Self::Second => "s",
            Self::Minute => "m",
            Self::Hour => "h",
            Self::Day => "d",
            Self::Week => "w",
        }
    }

    /// How many milliseconds one of it is.
    #[must_use]
    pub const fn milliseconds(self) -> u64 {
        match self {
            Self::Millisecond => 1,
            Self::Second => 1_000,
            Self::Minute => 60_000,
            Self::Hour => 3_600_000,
            Self::Day => 86_400_000,
            Self::Week => 604_800_000,
        }
    }

    /// The unit `written` is the symbol of.
    ///
    /// # Errors
    ///
    /// [`Error::Ambiguous`] where it is a symbol in another case, and
    /// [`Error::Unit`] for anything else, nothing among it, with the symbol
    /// it most likely meant.
    pub fn read(written: &str) -> Result<Self, Error> {
        // No unit at all is no slip of one: a bare number is seconds to one
        // program and milliseconds to another.
        if written.is_empty() {
            return Err(Error::Unit { meant: None });
        }
        if let Some(unit) = Self::named(written) {
            return Ok(unit);
        }
        if Self::ALL
            .into_iter()
            .any(|unit| unit.name().eq_ignore_ascii_case(written))
        {
            return Err(Error::Ambiguous);
        }
        Err(Error::Unit {
            meant: Self::meant(written),
        })
    }

    /// The symbol a slip of one most likely meant. The one-letter symbols
    /// come first, so that a letter typed twice, as `ss`, is taken for that
    /// letter and not for `ms`, which is as near.
    fn meant(written: &str) -> Option<&'static str> {
        lunarlight_named::nearest(
            written,
            NEAREST.map(Self::name),
            lunarlight_named::Budget::STANDARD,
        )
    }
}

/// The units in the order a slip is matched to them: the one-letter
/// symbols first.
const NEAREST: [Unit; 6] = [
    Unit::Second,
    Unit::Minute,
    Unit::Hour,
    Unit::Day,
    Unit::Week,
    Unit::Millisecond,
];

lunarlight_named::named!(Unit);

/// The length of time `text` writes: a whole number and a unit.
///
/// The number is decimal digits, zeros before them allowed; the unit is one
/// of [`Unit`]'s symbols as it is written, case included. ASCII white space
/// may stand around both and between them. None at all, `0s`, is a length
/// like any other; a caller that needs one longer refuses it.
///
/// # Errors
///
/// Where the text is longer than [`MOST_TEXT_BYTES`] (refused before it is
/// read) or holds nothing; where the number is not decimal digits alone;
/// where there is no unit, or one that is unknown or written in another
/// case; and where the length is more than [`MOST_MILLISECONDS`].
pub fn read(text: &str) -> Result<Duration, Error> {
    let (count, unit) = counted(text)?;
    value(count)
        .and_then(|count| count.checked_mul(unit.milliseconds()))
        .filter(|milliseconds| *milliseconds <= MOST_MILLISECONDS)
        .map(Duration::from_millis)
        .ok_or(Error::TooLarge)
}

/// `length` in the largest unit that holds it whole, as `90m`, `2d` or
/// `1500ms`; none at all is `0s`. Below a millisecond is left off, as no
/// unit here counts it.
///
/// [`read`] reads it back as `length`, to the millisecond. Nothing for a
/// length of more than [`MOST_MILLISECONDS`], which [`read`] refuses and
/// no language writes.
#[must_use]
pub fn write(length: Duration) -> Option<String> {
    let milliseconds = length.as_millis();
    if milliseconds > u128::from(MOST_MILLISECONDS) {
        return None;
    }
    if milliseconds == 0 {
        return Some(format!("0{}", Unit::Second.name()));
    }
    let unit = Unit::ALL
        .into_iter()
        .rev()
        .find(|unit| milliseconds.is_multiple_of(u128::from(unit.milliseconds())))
        .unwrap_or(Unit::Millisecond);
    // A unit is at least a millisecond, so the division is by one at least.
    let count = milliseconds
        .checked_div(u128::from(unit.milliseconds()))
        .unwrap_or(milliseconds);
    Some(format!("{count}{}", unit.name()))
}

/// How many of something are allowed in a length of time: `120/m` is 120
/// in each minute.
///
/// It is written as it was read, `120/m` and not `2/s`: the unit says the
/// window it is counted over, which a limit that counts by minutes and one
/// that counts by seconds tell apart, though they allow as much. Its count
/// and its unit are answered by methods, as every value here is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rate {
    count: NonZeroU32,
    per: Unit,
}

impl Rate {
    /// `count` in each `per`.
    #[must_use]
    pub const fn new(count: NonZeroU32, per: Unit) -> Self {
        Self { count, per }
    }

    /// How many.
    #[must_use]
    pub const fn count(&self) -> NonZeroU32 {
        self.count
    }

    /// In how long.
    #[must_use]
    pub const fn per(&self) -> Unit {
        self.per
    }

    /// The rate `text` writes: a whole count, a slash and a unit, ASCII
    /// white space allowed around each, as [`read`] allows it.
    ///
    /// # Errors
    ///
    /// Where the text is longer than [`MOST_TEXT_BYTES`] (refused before it
    /// is read) or holds nothing; where it has no slash; where the count is
    /// not decimal digits alone, is none, or is more than a count of 32
    /// bits holds; and where the unit is unknown or written in another case.
    pub fn read(text: &str) -> Result<Self, Error> {
        if text.len() > MOST_TEXT_BYTES {
            return Err(Error::TooLong);
        }
        let text = text.trim_ascii();
        if text.is_empty() {
            return Err(Error::Empty);
        }
        let (count, per) = text.split_once('/').ok_or(Error::Rate)?;
        let count = digits(count.trim_ascii())?;
        let per = Unit::read(per.trim_ascii())?;
        let count = value(count)
            .and_then(|count| u32::try_from(count).ok())
            .ok_or(Error::TooMany)?;
        let count = NonZeroU32::new(count).ok_or(Error::Zero)?;
        Ok(Self { count, per })
    }

    /// Whether it allows more than `other` over any length of time: `3/s`
    /// exceeds `120/m`, and `2/s` does not.
    #[must_use]
    pub fn exceeds(&self, other: &Self) -> bool {
        // Each side is at most 2³² × 604,800,000, well within 128 bits.
        let mine =
            u128::from(self.count.get()).saturating_mul(u128::from(other.per.milliseconds()));
        let theirs =
            u128::from(other.count.get()).saturating_mul(u128::from(self.per.milliseconds()));
        mine > theirs
    }
}

impl fmt::Display for Rate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.count, self.per.name())
    }
}

/// The digits of the count and the unit `text` writes, as [`read`] reads
/// them.
fn counted(text: &str) -> Result<(&str, Unit), Error> {
    if text.len() > MOST_TEXT_BYTES {
        return Err(Error::TooLong);
    }
    let text = text.trim_ascii();
    if text.is_empty() {
        return Err(Error::Empty);
    }
    // The number runs to the first letter or white space, so that a sign, a
    // point or a digit of another script is the number's fault, and not
    // taken for a unit.
    let end = text
        .find(|character: char| character.is_ascii_alphabetic() || character.is_ascii_whitespace())
        .unwrap_or(text.len());
    let (count, unit) = text.split_at(end);
    let count = digits(count)?;
    let unit = Unit::read(unit.trim_ascii_start())?;
    Ok((count, unit))
}

/// `number`, where it is decimal digits alone. Its value is asked apart,
/// once the unit is read, so that a unit's fault is said before a number's
/// size.
///
/// # Errors
///
/// [`Error::Number`] where it is anything else.
fn digits(number: &str) -> Result<&str, Error> {
    if number.is_empty() || !number.bytes().all(|digit| digit.is_ascii_digit()) {
        return Err(Error::Number);
    }
    Ok(number)
}

/// The whole number decimal `digits` write, where 64 bits hold it.
fn value(digits: &str) -> Option<u64> {
    digits.bytes().try_fold(0_u64, |number, digit| {
        number
            .checked_mul(10)?
            .checked_add(u64::from(digit.saturating_sub(b'0')))
    })
}

#[cfg(test)]
mod tests;
