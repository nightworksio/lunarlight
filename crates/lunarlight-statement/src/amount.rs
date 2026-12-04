//! Reading an amount out of the notation a format writes it in.
//!
//! Every format has its own: a period or a comma for the decimal, digits
//! grouped or not, a sign in front or a column beside it. Each reader names
//! the one notation its format uses and nothing else is accepted, because a
//! figure read loosely is a figure read wrong: `12,50` taken for period
//! notation loses its comma and books a hundred times the money.
//!
//! Nothing here touches a float. The digits are counted into minor units at
//! the scale of the row's own currency, with checked arithmetic, so a figure
//! too wide for the model is a typed refusal and never an overflow.

use crate::error::Flaw;
use crate::money::{Currency, Money};

fn digits(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_digit())
}

/// `whole` and `fraction` counted into minor units of `currency`.
///
/// A fraction shorter than the currency's is padded. One longer is refused
/// unless what runs past the scale is zeros, which change nothing.
fn count(negative: bool, whole: &str, fraction: &str, currency: Currency) -> Result<Money, Flaw> {
    let exponent = currency.exponent();
    let (kept, excess) = fraction
        .split_at_checked(exponent)
        .unwrap_or((fraction, ""));
    if whole.is_empty() || !digits(whole) || !digits(kept) || excess.bytes().any(|b| b != b'0') {
        return Err(Flaw::Amount);
    }
    let padding = exponent - kept.len();
    let mut minor: i64 = 0;
    for byte in whole
        .bytes()
        .chain(kept.bytes())
        .chain(std::iter::repeat_n(b'0', padding))
    {
        minor = minor
            .checked_mul(10)
            .and_then(|shifted| shifted.checked_add(i64::from(byte - b'0')))
            .ok_or(Flaw::OutOfRange)?;
    }
    Money::new(if negative { -minor } else { minor }, currency).ok_or(Flaw::OutOfRange)
}

/// The SWIFT amount of an MT940 field: unsigned, a comma for the decimal,
/// and after it anything from no digits to as many as the currency has.
pub(crate) fn swift(raw: &str, currency: Currency) -> Result<Money, Flaw> {
    let raw = raw.trim();
    let (whole, fraction) = raw.split_once(',').unwrap_or((raw, ""));
    if fraction.len() > currency.exponent() {
        return Err(Flaw::Amount);
    }
    count(false, whole, fraction, currency)
}

/// The decimal of an ISO 20022 amount: unsigned, a period, and digits past
/// the currency's scale only where they are zeros.
pub(crate) fn xml(raw: &str, currency: Currency) -> Result<Money, Flaw> {
    let raw = raw.trim();
    let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
    count(false, whole, fraction, currency)
}

#[cfg(test)]
mod tests;
