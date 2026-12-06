//! Numbers, as they are written.

use std::fmt;
use std::str::FromStr;

use fixed_decimal::{Decimal, SignedRoundingMode, UnsignedRoundingMode};

/// A number, exactly as it was given: 1.0 is not 1.
///
/// It is read as MF2 writes it, so `-1.5` and `1e6` are numbers,
/// and `01`, `.5` and `+1` are not.
#[derive(Debug, Clone, PartialEq)]
pub struct Number(Decimal);

impl Number {
    /// How many digits may be before the decimal point, and how many after
    /// it, when the number is written without an exponent. Every `f64` is
    /// within it.
    pub const DIGITS: i16 = 400;

    pub(crate) fn decimal(&self) -> &Decimal {
        &self.0
    }

    /// The whole number nearest to this one. A half is rounded away from zero.
    pub(crate) fn rounded(&self) -> Self {
        let mut number = self.0.clone();
        let half = SignedRoundingMode::Unsigned(UnsignedRoundingMode::HalfExpand);
        number.round_with_mode(0, half);
        Self(number)
    }

    /// This number and `other`, when it has no more digits than can be added.
    pub(crate) fn plus(&self, other: i128) -> Option<Self> {
        let written = self.to_string();
        let fraction = written.split_once('.').map_or("", |(_, fraction)| fraction);
        let power = i16::try_from(fraction.len()).ok()?;
        let digits: i128 = written.replace('.', "").parse().ok()?;
        let other = other.checked_mul(10_i128.checked_pow(power.try_into().ok()?)?)?;
        let mut sum = Decimal::from(digits.checked_add(other)?);
        sum.multiply_pow10(power.checked_neg()?);
        Some(Self(sum))
    }

    /// The number without the zeros that change nothing.
    pub(crate) fn shortest(&self) -> String {
        let mut number = self.0.clone();
        number.trim_end();
        number.to_string()
    }
}

impl FromStr for Number {
    type Err = NotANumber;

    fn from_str(text: &str) -> Result<Self, NotANumber> {
        let mut number = Some(text)
            .filter(|text| is_number(text))
            .and_then(|text| Decimal::try_from_str(&text.replace('+', "")).ok())
            .ok_or(NotANumber)?;
        // `0.42e1` is 4.2, and not 04.2.
        number.trim_start();
        let written = number.magnitude_range();
        if written.start() < &-Self::DIGITS || written.end() >= &Self::DIGITS {
            return Err(NotANumber);
        }
        Ok(Self(number))
    }
}

impl From<i64> for Number {
    fn from(number: i64) -> Self {
        Self(number.into())
    }
}

impl From<Decimal> for Number {
    fn from(number: Decimal) -> Self {
        Self(number)
    }
}

impl TryFrom<f64> for Number {
    type Error = NotANumber;

    /// The shortest number that is this one. Infinity is not a number here.
    fn try_from(number: f64) -> Result<Self, NotANumber> {
        number.to_string().parse()
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// The text is not a number, or not one this small.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotANumber;

impl NotANumber {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "not_a_number"
    }
}

impl fmt::Display for NotANumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a number, or one with too many digits")
    }
}

impl std::error::Error for NotANumber {}

/// Whether `text` is a number as MF2 writes it.
pub(crate) fn is_number(text: &str) -> bool {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (written, exponent) = unsigned.split_once(['e', 'E']).unwrap_or((unsigned, "0"));
    let (whole, fraction) = written.split_once('.').unwrap_or((written, "0"));
    let exponent = exponent.strip_prefix(['-', '+']).unwrap_or(exponent);
    let padded = whole.len() > 1 && whole.starts_with('0');
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    digits(whole) && digits(fraction) && digits(exponent) && !padded
}

#[cfg(test)]
mod tests;
