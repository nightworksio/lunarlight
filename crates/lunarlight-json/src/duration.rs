//! A number read as a span of time, as a service names a wait in a body:
//! Discord's `retry_after` in seconds, Matrix's `retry_after_ms` in
//! milliseconds.
//!
//! The number is read as it is written, in decimal, and not through a
//! double: `2500.5` milliseconds is 2.5005 seconds exactly, and `1e3`
//! milliseconds a second, in every language that reads it so.

use std::time::Duration;

/// What a number of time counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeUnit {
    /// Seconds: `1.5`.
    Seconds,
    /// Milliseconds: `2500`.
    Millis,
}

impl TimeUnit {
    /// How many places a nanosecond is below one of it.
    const fn places(self) -> i128 {
        match self {
            Self::Seconds => 9,
            Self::Millis => 6,
        }
    }
}

/// An exponent no text can bring back within a `Duration`: it is far past
/// the digits any document holds, so an exponent past it, which no `i128`
/// may hold, is read as it.
const FAR: i128 = 1 << 64;

/// The span of time `number`, written as JSON writes a number, counts in
/// `unit`, or nothing where it is less than nothing or longer than a
/// [`Duration`] holds.
///
/// A part of a nanosecond is taken as a whole one, so that a wait is never
/// shorter than the number asks. Zero, `-0` among its spellings, is no
/// time at all.
pub(crate) fn duration(number: &str, unit: TimeUnit) -> Option<Duration> {
    let (negative, unsigned) = match number.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, number),
    };
    let (mantissa, exponent) = unsigned.split_once(['e', 'E']).unwrap_or((unsigned, "0"));
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits: String = whole
        .chars()
        .chain(fraction.chars())
        .skip_while(|&digit| digit == '0')
        .collect();
    if digits.is_empty() {
        return Some(Duration::ZERO);
    }
    if negative {
        return None;
    }
    // The grammar leaves an exponent only one way to fail: too long.
    let exponent = exponent
        .parse::<i128>()
        .unwrap_or(if exponent.starts_with('-') { -FAR } else { FAR });
    // The number is `digits` × 10^shift nanoseconds.
    let shift = exponent
        .saturating_sub(i128::try_from(fraction.len()).ok()?)
        .saturating_add(unit.places());
    let length = i128::try_from(digits.len()).ok()?;
    let nanos = if shift >= 0 {
        // A power of ten past what a `u128` holds is past the longest
        // `Duration` many times over.
        let scale = 10_u128.checked_pow(u32::try_from(shift).ok()?)?;
        digits.parse::<u128>().ok()?.checked_mul(scale)?
    } else {
        // The digits of whole nanoseconds, no more than `length` as `shift`
        // is below nothing, and none where the number is less than one.
        let kept = usize::try_from(length.saturating_add(shift)).unwrap_or(0);
        let (whole, rest) = digits.split_at_checked(kept)?;
        let whole = match whole {
            "" => 0,
            whole => whole.parse::<u128>().ok()?,
        };
        if rest.bytes().all(|digit| digit == b'0') {
            whole
        } else {
            whole.checked_add(1)?
        }
    };
    let seconds = u64::try_from(nanos / 1_000_000_000).ok()?;
    let rest = u32::try_from(nanos % 1_000_000_000).ok()?;
    Some(Duration::new(seconds, rest))
}

#[cfg(test)]
mod tests;
