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

/// The glyphs a figure carries where a hyphen-minus belongs once it has been
/// through a spreadsheet or a PDF: U+2212, the en and em dashes, U+FE63 and
/// U+FF0D. Dropped as decoration, each would turn a debit into a credit.
const MINUS_GLYPHS: [char; 5] = ['\u{2212}', '\u{2013}', '\u{2014}', '\u{FE63}', '\u{FF0D}'];

/// What surrounds a figure without being part of it: the spaces a locale
/// groups digits with, and the currency glyphs.
const DECORATION: [char; 7] = [' ', '\u{00A0}', '\u{202F}', '€', '$', '£', '¥'];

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
    // `kept` is at most `exponent` long, as it was split there.
    let padding = exponent.saturating_sub(kept.len());
    let mut minor: i64 = 0;
    for byte in whole
        .bytes()
        .chain(kept.bytes())
        .chain(std::iter::repeat_n(b'0', padding))
    {
        minor = minor
            .checked_mul(10)
            // Every byte is a digit, so it is at least `0`.
            .and_then(|shifted| shifted.checked_add(i64::from(byte.saturating_sub(b'0'))))
            .ok_or(Flaw::OutOfRange)?;
    }
    let signed = if negative {
        minor.checked_neg()
    } else {
        Some(minor)
    };
    signed
        .and_then(|minor| Money::new(minor, currency))
        .ok_or(Flaw::OutOfRange)
}

/// A leading `+` or `-` taken off `raw`, and whether it was the minus.
fn signed(raw: &str) -> (bool, &str) {
    if let Some(rest) = raw.strip_prefix('-') {
        (true, rest)
    } else {
        (false, raw.strip_prefix('+').unwrap_or(raw))
    }
}

/// `whole` without its group marks, when it is digits grouped in threes by
/// `mark`: one to three digits, then at least one group of exactly three.
fn ungrouped(whole: &str, mark: char) -> Option<String> {
    let mut groups = whole.split(mark);
    let first = groups
        .next()
        .filter(|first| (1..=3).contains(&first.len()))?;
    let mut joined = String::from(first);
    let mut count = 0_usize;
    for group in groups {
        if group.len() != 3 {
            return None;
        }
        joined.push_str(group);
        // No more groups than the text has bytes.
        count = count.saturating_add(1);
    }
    (count > 0 && digits(&joined)).then_some(joined)
}

/// An unsigned figure with exactly as many digits after `point` as the
/// currency has decimals, and no point at all for a currency without any.
fn fixed(negative: bool, unsigned: &str, point: char, currency: Currency) -> Result<Money, Flaw> {
    let (whole, fraction) = match unsigned.split_once(point) {
        Some((whole, fraction))
            if fraction.len() == currency.exponent() && !fraction.is_empty() =>
        {
            (whole, fraction)
        }
        None if currency.exponent() == 0 => (unsigned, ""),
        _ => return Err(Flaw::Amount),
    };
    count(negative, whole, fraction, currency)
}

/// The strict notation of a machine-written export: an optional sign, the
/// whole digits, and after `point` exactly as many digits as the currency
/// has decimals. A currency without decimals has no point at all.
pub(crate) fn exact(raw: &str, point: char, currency: Currency) -> Result<Money, Flaw> {
    let (negative, unsigned) = signed(raw.trim());
    fixed(negative, unsigned, point, currency)
}

/// The notation of a PayPal export: [`exact`] with a comma, and the period
/// that groups thousands in the locale PayPal renders. The period is taken
/// out only of a figure that groups in threes, so a stray one is still a
/// refusal and not a hundred times the money.
pub(crate) fn grouped(raw: &str, currency: Currency) -> Result<Money, Flaw> {
    let (negative, unsigned) = signed(raw.trim());
    let (whole, rest) = match unsigned.split_once(',') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (unsigned, None),
    };
    let Some(whole) = ungrouped(whole, '.') else {
        return fixed(negative, unsigned, ',', currency);
    };
    let rejoined = rest.map_or_else(|| whole.clone(), |fraction| format!("{whole},{fraction}"));
    fixed(negative, &rejoined, ',', currency)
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

/// The fifteen digits of a CODA amount: twelve whole and three decimals,
/// whatever the currency. A thousandth the currency cannot hold is refused.
pub(crate) fn thousandths(raw: &str, currency: Currency) -> Result<Money, Flaw> {
    let (whole, fraction) = raw.split_at_checked(12).ok_or(Flaw::Amount)?;
    if fraction.len() != 3 {
        return Err(Flaw::Amount);
    }
    count(false, whole, fraction, currency)
}

/// The notation of a CSV a person may have opened on the way: `decimal` is
/// the profile's own separator, and the other of `.` and `,` may group the
/// whole digits in threes. Around the figure it accepts what a spreadsheet
/// adds: brackets for a negative, a typographic minus, a currency glyph and
/// the spaces of a locale.
///
/// A fraction longer than the currency's is rounded half up on the digit
/// after the last minor unit, as the export's own display rounds it.
pub(crate) fn loose(cell: &str, decimal: char, currency: Currency) -> Result<Money, Flaw> {
    let trimmed = cell.trim();
    let (bracketed, inner) = trimmed
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
        .map_or((false, trimmed), |inner| (true, inner));
    let plain: String = inner
        .chars()
        .filter(|glyph| !DECORATION.contains(glyph))
        .map(|glyph| {
            if MINUS_GLYPHS.contains(&glyph) {
                '-'
            } else {
                glyph
            }
        })
        .collect();
    let (minus, unsigned) = signed(&plain);
    let (whole, fraction) = match unsigned.split_once(decimal) {
        Some((_, "")) => return Err(Flaw::Amount),
        Some((whole, fraction)) => (whole, fraction),
        None => (unsigned, ""),
    };
    let mark = if decimal == ',' { '.' } else { ',' };
    let whole = ungrouped(whole, mark).unwrap_or_else(|| whole.to_owned());
    if !digits(fraction) {
        return Err(Flaw::Amount);
    }
    let (kept, guard) = fraction
        .split_at_checked(currency.exponent())
        .unwrap_or((fraction, ""));
    let floor = count(false, &whole, kept, currency)?;
    let rounded = if guard.bytes().next().is_some_and(|digit| digit >= b'5') {
        let up = floor.minor().checked_add(1);
        up.and_then(|minor| Money::new(minor, currency))
            .ok_or(Flaw::OutOfRange)?
    } else {
        floor
    };
    Ok(if bracketed || minus {
        rounded.negated()
    } else {
        rounded
    })
}

#[cfg(test)]
mod tests;
