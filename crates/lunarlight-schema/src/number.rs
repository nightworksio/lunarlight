//! A JSON number as the decimal it is written as, compared and divided
//! exactly.
//!
//! JSON Schema compares numbers as numbers: `1.0` is an integer, `0.3` is a
//! multiple of `0.1`, and `1e400` is greater than `1e399`. A double gets
//! the second wrong and cannot hold the third, and two languages that each
//! read through one agree only where the double is exact. So a number is
//! read as its digits and the power of ten they are scaled by, and every
//! answer is worked out on those.

use std::cmp::Ordering;
use std::num::NonZeroU128;

/// The furthest an exponent is read: an exponent past it is held there.
/// Two numbers that both pass it compare by their digits alone, which no
/// schema written for a real value ever asks of them, and every sum of an
/// exponent and a count of digits stays within what a double holds
/// exactly, so the TypeScript package counts the same.
const MOST_EXPONENT: i64 = 1_000_000_000_000_000;

/// The most significant digits a `multipleOf` is divided by: what a
/// remainder is worked out within, exactly, in 128 bits.
pub(crate) const MOST_DIVISOR_DIGITS: usize = 18;

/// A number: `digits` times ten to the `exponent`, negative or not.
///
/// The digits have no zero before the first or after the last, so each
/// number is written one way: zero has none, and is never negative.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Decimal {
    negative: bool,
    digits: Vec<u8>,
    exponent: i64,
}

impl Decimal {
    /// The number `text` writes, as JSON writes one: a sign, digits, a
    /// fraction and an exponent. `None` for a text with no digit.
    pub(crate) fn read(text: &str) -> Option<Self> {
        let mut bytes = text.bytes().peekable();
        let negative = bytes.next_if_eq(&b'-').is_some();
        let mut digits = Vec::new();
        let mut fraction: i64 = 0;
        let mut seen = false;
        while let Some(digit) = bytes.next_if(u8::is_ascii_digit) {
            digits.push(digit.wrapping_sub(b'0'));
            seen = true;
        }
        if bytes.next_if_eq(&b'.').is_some() {
            while let Some(digit) = bytes.next_if(u8::is_ascii_digit) {
                digits.push(digit.wrapping_sub(b'0'));
                fraction = fraction.saturating_add(1);
                seen = true;
            }
        }
        if !seen {
            return None;
        }
        let mut exponent: i64 = 0;
        if bytes.next_if(|byte| matches!(byte, b'e' | b'E')).is_some() {
            let below = bytes.next_if_eq(&b'-').is_some();
            let _ = bytes.next_if_eq(&b'+');
            while let Some(digit) = bytes.next_if(u8::is_ascii_digit) {
                exponent = exponent
                    .saturating_mul(10)
                    .saturating_add(i64::from(digit.wrapping_sub(b'0')))
                    .min(MOST_EXPONENT);
            }
            if below {
                exponent = exponent.saturating_neg();
            }
        }
        Some(Self::made(
            negative,
            digits,
            exponent.saturating_sub(fraction),
        ))
    }

    /// `digits` times ten to the `exponent`, written the one way.
    fn made(negative: bool, mut digits: Vec<u8>, mut exponent: i64) -> Self {
        let leading = digits.iter().take_while(|digit| **digit == 0).count();
        digits.drain(..leading);
        while digits.last() == Some(&0) {
            digits.pop();
            exponent = exponent.saturating_add(1);
        }
        if digits.is_empty() {
            return Self {
                negative: false,
                digits,
                exponent: 0,
            };
        }
        Self {
            negative,
            digits,
            exponent: exponent.clamp(MOST_EXPONENT.saturating_neg(), MOST_EXPONENT),
        }
    }

    /// Zero.
    pub(crate) const fn zero() -> Self {
        Self {
            negative: false,
            digits: Vec::new(),
            exponent: 0,
        }
    }

    /// Whether it is zero.
    pub(crate) fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    /// Whether it is below zero.
    pub(crate) const fn is_negative(&self) -> bool {
        self.negative
    }

    /// Whether it is a whole number: `1.0` and `1e3` are, as JSON Schema
    /// reads them.
    pub(crate) fn is_integer(&self) -> bool {
        self.is_zero() || self.exponent >= 0
    }

    /// How many significant digits it has.
    pub(crate) fn precision(&self) -> usize {
        self.digits.len()
    }

    /// The work of comparing it or dividing it: its significant digits,
    /// each of which either reads, and one for zero, which has none.
    pub(crate) fn cost(&self) -> u64 {
        u64::try_from(self.precision()).unwrap_or(u64::MAX).max(1)
    }

    /// The whole number it is, where it is one and not below zero, held at
    /// `u64::MAX` where it is larger: what a length or a count is compared
    /// with, and no count reaches that.
    pub(crate) fn count(&self) -> Option<u64> {
        if self.negative || !self.is_integer() {
            return None;
        }
        if self.lead() > 20 {
            return Some(u64::MAX);
        }
        let zeros = u32::try_from(self.exponent).unwrap_or(u32::MAX);
        let mut value: u64 = 0;
        for digit in &self.digits {
            value = value.saturating_mul(10).saturating_add(u64::from(*digit));
        }
        Some(value.saturating_mul(10_u64.saturating_pow(zeros)))
    }

    /// Where its first digit stands: one past the power of ten of it.
    fn lead(&self) -> i64 {
        i64::try_from(self.digits.len())
            .unwrap_or(i64::MAX)
            .saturating_add(self.exponent)
    }

    /// How it compares with `other`, as numbers.
    pub(crate) fn compare(&self, other: &Self) -> Ordering {
        let sign = |number: &Self| match (number.is_zero(), number.negative) {
            (true, _) => 0,
            (false, true) => -1,
            (false, false) => 1,
        };
        match sign(self).cmp(&sign(other)) {
            Ordering::Equal => {}
            unequal => return unequal,
        }
        let larger = self
            .lead()
            .cmp(&other.lead())
            .then_with(|| self.digits.cmp(&other.digits));
        if self.negative {
            larger.reverse()
        } else {
            larger
        }
    }

    /// Whether it is `divisor` times a whole number. `divisor` is above
    /// zero and has at most [`MOST_DIVISOR_DIGITS`] significant digits.
    ///
    /// With this as `a` times ten to the `p`, and `divisor` as `b` times ten
    /// to the `q`, each with no zero after its last digit: where `p` is
    /// below `q`, `a` would have to end in a zero to be divided, and does
    /// not; otherwise it is whether `b` divides `a` times ten to the
    /// `p - q`, which is the remainder of `a` by `b` times that power's,
    /// each worked out modulo `b`.
    pub(crate) fn is_multiple_of(&self, divisor: &Self) -> bool {
        if self.is_zero() {
            return true;
        }
        if self.exponent < divisor.exponent {
            return false;
        }
        let mut by: u128 = 0;
        for digit in &divisor.digits {
            // At most eighteen digits: below 10^18, far within 128 bits.
            by = by.wrapping_mul(10).wrapping_add(u128::from(*digit));
        }
        // A divisor of zero divides nothing; any other is a remainder's
        // modulus that cannot be zero.
        let Some(by) = NonZeroU128::new(by) else {
            return false;
        };
        let mut left: u128 = 0;
        for digit in &self.digits {
            // `left` is below `by`, so this is below 10^19.
            left = left.wrapping_mul(10).wrapping_add(u128::from(*digit)) % by;
        }
        let mut power: u128 = 1_u128 % by;
        let mut base: u128 = 10_u128 % by;
        let mut times = self.exponent.saturating_sub(divisor.exponent);
        while times > 0 {
            // Each factor is below `by`, below 10^18, so each product is
            // below 10^36, within 128 bits.
            if times & 1 == 1 {
                power = power.wrapping_mul(base) % by;
            }
            base = base.wrapping_mul(base) % by;
            times = times.wrapping_shr(1);
        }
        left.wrapping_mul(power) % by == 0
    }
}

#[cfg(test)]
mod tests;
