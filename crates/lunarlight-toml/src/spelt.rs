//! How a value written without quotes is spelt: a boolean, an integer, a
//! float, a date or a time as TOML writes one.
//!
//! Reading a file leaves the spelling of such a value to the program the
//! file is for, which reads the number or the date it needs. A caller that
//! is that program, and holds a file to TOML whole, asks here.

use lunarlight_calendar::days_in;

/// What a value written without quotes is, where it is spelt as TOML
/// spells one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Spelt {
    /// `true` or `false`.
    Bool,
    /// An integer, in decimal with or without a sign, or in hexadecimal,
    /// octal or binary: of any size, the 64 bits [`bare`](crate::bare)
    /// reads one within or more.
    Integer,
    /// A float: a fraction, an exponent or both, or `inf` or `nan`.
    Float,
    /// A date and a time with the offset they are at, `Z` or hours and
    /// minutes.
    OffsetDateTime,
    /// A date and a time of no one place.
    LocalDateTime,
    /// A date.
    LocalDate,
    /// A time of day.
    LocalTime,
}

impl Spelt {
    /// Its name, in `snake_case`: the word a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Bool => "bool",
            Self::Integer => "integer",
            Self::Float => "float",
            Self::OffsetDateTime => "offset_date_time",
            Self::LocalDateTime => "local_date_time",
            Self::LocalDate => "local_date",
            Self::LocalTime => "local_time",
        }
    }
}

/// What the value `word`, written without quotes, is, where it is spelt as
/// TOML spells one, and nothing for any other word.
///
/// A boolean is in small letters. A decimal integer has no leading zero,
/// and one in another base no sign and a small `0x`, `0o` or `0b`; a `_`
/// stands only between two digits, in a float's parts too. A float has
/// digits on both sides of its `.`, and `inf` and `nan` are in small
/// letters. A date is of the calendar, the 29th of February only in a leap
/// year; a time's seconds may be left out, as TOML 1.1 lets them, and are
/// 60 at most, a leap second; an offset is `Z` or hours and minutes with
/// their `:`.
///
/// ```
/// use lunarlight_toml::{Spelt, spelt};
///
/// assert_eq!(spelt("1_000"), Some(Spelt::Integer));
/// assert_eq!(spelt("6.02e23"), Some(Spelt::Float));
/// assert_eq!(spelt("1979-05-27T07:32:00-08:00"), Some(Spelt::OffsetDateTime));
/// assert_eq!(spelt("1979-02-29"), None);
/// assert_eq!(spelt("012"), None);
/// ```
#[must_use]
pub fn spelt(word: &str) -> Option<Spelt> {
    if matches!(word, "true" | "false") {
        Some(Spelt::Bool)
    } else if integer(word) {
        Some(Spelt::Integer)
    } else if fractional(word) {
        Some(Spelt::Float)
    } else {
        moment(word)
    }
}

/// Whether `word` is digits of `radix`, a `_` only between two of them.
fn digits(word: &str, radix: u32) -> bool {
    word.split('_')
        .all(|part| !part.is_empty() && part.bytes().all(|digit| char::from(digit).is_digit(radix)))
}

/// Whether `word` is decimal digits with no leading zero.
fn unsigned(word: &str) -> bool {
    digits(word, 10) && (word.len() == 1 || !word.starts_with('0'))
}

/// `word` without the sign it starts with, if it starts with one.
fn unsign(word: &str) -> &str {
    word.strip_prefix(['+', '-']).unwrap_or(word)
}

/// Whether `word` is an integer: one in a base by its prefix, which takes
/// no sign, or a decimal one.
fn integer(word: &str) -> bool {
    let based = [("0x", 16), ("0o", 8), ("0b", 2)]
        .into_iter()
        .find_map(|(prefix, radix)| word.strip_prefix(prefix).map(|rest| digits(rest, radix)));
    based.unwrap_or_else(|| unsigned(unsign(word)))
}

/// Whether `word`, which is no integer, is a float: `inf` or `nan`, or a
/// decimal integer with a fraction, an exponent or both after it.
fn fractional(word: &str) -> bool {
    let body = unsign(word);
    if matches!(body, "inf" | "nan") {
        return true;
    }
    let (mantissa, exponent) = match body.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent)),
        None => (body, None),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (mantissa, None),
    };
    unsigned(whole)
        && fraction.is_none_or(|fraction| digits(fraction, 10))
        && exponent.is_none_or(|exponent| digits(unsign(exponent), 10))
}

/// The date, the time or the two `word` is.
fn moment(word: &str) -> Option<Spelt> {
    let dated = word.split_at_checked(10).filter(|(day, _)| date(day));
    let Some((_, rest)) = dated else {
        // A time alone is of no one place: it takes no offset.
        return (!time(word)?).then_some(Spelt::LocalTime);
    };
    if rest.is_empty() {
        return Some(Spelt::LocalDate);
    }
    let offset = time(rest.strip_prefix(['T', 't', ' '])?)?;
    Some(if offset {
        Spelt::OffsetDateTime
    } else {
        Spelt::LocalDateTime
    })
}

/// The number `text` writes in exactly `length` decimal digits.
///
/// Each digit is read alone, so that a sign, which a number read as a whole
/// takes, is no part of one.
fn number(text: &str, length: usize) -> Option<i64> {
    if text.len() != length {
        return None;
    }
    text.bytes().try_fold(0_i64, |written, digit| {
        let digit = char::from(digit).to_digit(10)?;
        written.checked_mul(10)?.checked_add(i64::from(digit))
    })
}

/// Whether `part` is two digits that write `most` or less.
fn upto(part: &str, most: i64) -> bool {
    number(part, 2).is_some_and(|written| written <= most)
}

/// Whether `written` is a day of the calendar, as `1979-05-27`.
fn date(written: &str) -> bool {
    let mut parts = written.splitn(3, '-');
    let year = parts.next().and_then(|part| number(part, 4));
    let month = parts.next().and_then(|part| number(part, 2));
    let day = parts.next().and_then(|part| number(part, 2));
    // A month there is none of has no days, so no day is one of its.
    matches!(
        (year, month, day),
        (Some(year), Some(month), Some(day)) if (1..=days_in(year, month)).contains(&day)
    )
}

/// Whether `word` is a time of day, and if so whether an offset follows
/// it: `Z`, or hours and minutes.
fn time(word: &str) -> Option<bool> {
    let zoned = word.strip_suffix(['Z', 'z']).or_else(|| {
        let at = word.len().checked_sub(6)?;
        word.split_at_checked(at)
            .filter(|(_, zone)| shift(zone))
            .map(|(clock, _)| clock)
    });
    clock(zoned.unwrap_or(word)).then_some(zoned.is_some())
}

/// Whether `zone` is an offset in hours and minutes, as `-08:00`.
fn shift(zone: &str) -> bool {
    zone.strip_prefix(['+', '-'])
        .and_then(|rest| rest.split_once(':'))
        .is_some_and(|(hours, minutes)| upto(hours, 23) && upto(minutes, 59))
}

/// Whether `written` is a time of day, as `07:32`, `07:32:00` or
/// `07:32:00.5`: a fraction only of its seconds.
fn clock(written: &str) -> bool {
    let (whole, fraction) = match written.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (written, None),
    };
    let mut parts = whole.splitn(3, ':');
    let hour = parts.next().is_some_and(|part| upto(part, 23));
    let minute = parts.next().is_some_and(|part| upto(part, 59));
    let second = parts.next();
    hour && minute
        && second.is_none_or(|second| upto(second, 60))
        && fraction.is_none_or(|fraction| {
            second.is_some()
                && !fraction.is_empty()
                && fraction.bytes().all(|digit| digit.is_ascii_digit())
        })
}

#[cfg(test)]
mod tests;
