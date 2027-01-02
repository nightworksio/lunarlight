//! A number read as a length of time exactly as it is written in decimal,
//! as a service names a wait: `Retry-After: 1.5`, Discord's `retry_after`
//! in seconds, Matrix's `retry_after_ms` in milliseconds.
//!
//! The number is read as it is written, and not through a double: `2500.5`
//! milliseconds is 2.5005 seconds exactly, `0.1` seconds is a tenth of one
//! and not a little more, and `1e3` milliseconds a second, in every
//! language that reads it so.

use core::time::Duration;

use super::Unit;

/// An exponent no text can bring back within a `Duration`: it is far past
/// the digits any text holds, so an exponent past it, which no `i128` may
/// hold, is read as it.
const FAR: i128 = 1 << 64;

/// The nanoseconds in a second.
const NANOS_PER_SECOND: u128 = 1_000_000_000;

/// How many places a nanosecond is below a millisecond, the unit a
/// [`Unit`] counts its length in.
const PLACES_BELOW_A_MILLISECOND: i128 = 6;

/// The longest text [`decimal`] reads, in bytes. A number a service names a
/// wait with is a few dozen at most, and one of seventy-odd places below a
/// nanosecond is still read whole; a longer text is no length of time, so
/// a stranger's text costs no more than this to read.
pub const MOST_DECIMAL_BYTES: usize = 128;

/// The length of time `number` counts in `unit`, read in decimal exactly
/// as it is written.
///
/// The number is decimal digits, a fraction after a point and an exponent
/// after an `e` or an `E` where it has them, as JSON writes a number, and
/// zeros before its digits, as a header may write them. A part of a
/// nanosecond is taken as a whole one, so that a wait is never shorter
/// than the number asks. Zero, `-0` among its spellings, is no time at
/// all. A caller whose text has a grammar of its own, such as a header's
/// digits with no exponent, holds the text to it first. Nothing for a text
/// of more than [`MOST_DECIMAL_BYTES`], one that is no such number, a
/// number below nothing, or one longer than a [`Duration`] holds.
///
/// ```
/// use core::time::Duration;
///
/// use lunarlight_units::time::{Unit, decimal};
///
/// assert_eq!(decimal("2500.5", Unit::Millisecond), Some(Duration::from_micros(2_500_500)));
/// assert_eq!(decimal("0.1", Unit::Second), Some(Duration::from_millis(100)));
/// assert_eq!(decimal("1e-10", Unit::Second), Some(Duration::from_nanos(1)));
/// assert_eq!(decimal("1.5", Unit::Minute), Some(Duration::from_secs(90)));
/// assert_eq!(decimal("-1", Unit::Second), None);
/// ```
#[must_use]
pub fn decimal(number: &str, unit: Unit) -> Option<Duration> {
    if number.len() > MOST_DECIMAL_BYTES {
        return None;
    }
    let (negative, unsigned) = match number.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, number),
    };
    let (mantissa, exponent) = match unsigned.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent)),
        None => (unsigned, None),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (mantissa, None),
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let signed = |part: &str| digits(part.strip_prefix(['+', '-']).unwrap_or(part));
    if !digits(whole) || !fraction.is_none_or(digits) || !exponent.is_none_or(signed) {
        return None;
    }
    let fraction = fraction.unwrap_or_default();
    let significant: String = whole
        .chars()
        .chain(fraction.chars())
        .skip_while(|&digit| digit == '0')
        .collect();
    if significant.is_empty() {
        return Some(Duration::ZERO);
    }
    if negative {
        return None;
    }
    // Multiplied before any digit is dropped, since a minute and longer is
    // no power of ten of a nanosecond.
    let digits = times(&significant, unit.milliseconds())?;
    // The grammar leaves an exponent only one way to fail: too long.
    let exponent = exponent.unwrap_or("0");
    let exponent = exponent
        .parse::<i128>()
        .unwrap_or(if exponent.starts_with('-') { -FAR } else { FAR });
    // The number is `digits` × 10^shift nanoseconds.
    let shift = exponent
        .saturating_sub(i128::try_from(fraction.len()).ok()?)
        .saturating_add(PLACES_BELOW_A_MILLISECOND);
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
    let seconds = u64::try_from(nanos / NANOS_PER_SECOND).ok()?;
    let rest = u32::try_from(nanos % NANOS_PER_SECOND).ok()?;
    Some(Duration::new(seconds, rest))
}

/// `digits`, decimal digits without a zero before them, times `factor`,
/// worked digit by digit: the digits a number is written with may be more
/// than any integer holds, and each of them may count.
fn times(digits: &str, factor: u64) -> Option<String> {
    let mut product = Vec::with_capacity(digits.len());
    let mut carry = 0_u64;
    for digit in digits.bytes().rev() {
        // At most 9 × 604,800,000 and a carry below the factor: far within
        // a `u64`.
        let value = u64::from(digit.checked_sub(b'0')?)
            .checked_mul(factor)?
            .checked_add(carry)?;
        product.push(written(value)?);
        carry = value / 10;
    }
    product.reverse();
    // What is carried past the first digit is below the factor, and is
    // written before the rest as it stands; nothing is, where nothing is
    // carried, so that no zero comes first.
    let mut whole = if carry == 0 {
        String::new()
    } else {
        carry.to_string()
    };
    whole.push_str(core::str::from_utf8(&product).ok()?);
    Some(whole)
}

/// The last digit of `value`, as it is written.
fn written(value: u64) -> Option<u8> {
    u8::try_from(value % 10).ok()?.checked_add(b'0')
}

#[cfg(test)]
mod tests;
