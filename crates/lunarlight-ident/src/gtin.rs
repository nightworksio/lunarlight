//! The number under a barcode, by GS1's General Specifications.

use std::fmt;

use crate::text::{Takes, compact, values};
use crate::{Error, Kind, Scheme};

/// A GS1 Global Trade Item Number: the 8, 12, 13 or 14 digits under a
/// trade item's barcode, its last digit the check of the others.
///
/// It is written as it was given, at its own length, without the spaces
/// and hyphens a label puts between its groups: an EAN-13 stays 13 digits
/// and a UPC-A 12. The same item has one GTIN at every length GS1 writes
/// it in, left-padded with zeros, so two are the same item where their
/// [`fourteen`](Self::fourteen) digits are the same.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Gtin {
    digits: String,
}

/// The lengths a GTIN has: GTIN-8, GTIN-12 (UPC-A), GTIN-13 (EAN-13) and
/// GTIN-14.
pub const GTIN_LENGTHS: [usize; 4] = [8, 12, 13, 14];

/// The kinds of number GS1 keeps out of open trade, for a store or a
/// company to give its own items, and which therefore name no item outside
/// it.
///
/// GS1 calls them Restricted Circulation Numbers. A shop prints one on what
/// it weighs or prices itself, with the weight or the price in the digits,
/// and the same number is another item in the next shop: a list of
/// products that matches a scan by its GTIN keeps these apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Restricted {
    /// Within a region, as the GS1 Member Organisation there sets out:
    /// prefixes `02` and `20` to `29`.
    Region,
    /// Within one company, which numbers its own items with them: prefix
    /// `04`, and a GTIN-8's `0` and `2`.
    Company,
}

impl Restricted {
    /// Its name, in `snake_case`, the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Region => "region",
            Self::Company => "company",
        }
    }
}

impl Gtin {
    /// The GTIN `text` writes, its spaces, hyphens and dots left out.
    ///
    /// # Errors
    ///
    /// Where the text holds anything but digits and those, has none, is
    /// none of [`GTIN_LENGTHS`] long, or its check digit does not hold.
    pub fn read(text: &str) -> Result<Self, Error> {
        let digits = compact(text, Scheme::Gtin, Takes::Digits)?;
        if !GTIN_LENGTHS.contains(&digits.len()) {
            return Err(Error::new(Scheme::Gtin, Kind::Length));
        }
        if !holds(digits.as_bytes()) {
            return Err(Error::new(Scheme::Gtin, Kind::Check));
        }
        Ok(Self { digits })
    }

    /// Its digits, at the length it was given in.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.digits
    }

    /// Its 14 digits, left-padded with zeros: the form GS1 keeps every GTIN
    /// in, in a database and in a GS1 Digital Link, so that each item has
    /// one of them whatever the length on its label.
    #[must_use]
    pub fn fourteen(&self) -> String {
        format!("{:0>14}", self.digits)
    }

    /// Whether GS1 keeps it out of open trade, and for whom: `None` for a
    /// number that may name an item anywhere.
    ///
    /// The prefix is read from its 13 digits after a GTIN-14's indicator,
    /// as GS1's tables of prefixes are written. A GTIN-8 written at a longer
    /// length, after five zeros, is that GTIN-8, and is read by the GTIN-8's
    /// own prefixes, which are not the GTIN-13's: a GTIN-8 that starts with
    /// `2` is a company's own, and a GTIN-13 that starts with `200` is a
    /// region's. A prefix GS1 has not yet given out is read as open: which
    /// prefixes it has given out changes, and is not held here.
    #[must_use]
    pub fn restricted(&self) -> Option<Restricted> {
        let fourteen = self.fourteen();
        let thirteen = fourteen.as_bytes().get(1..).unwrap_or_default();
        if let Some(eight) = thirteen.strip_prefix(b"00000") {
            return match eight.first() {
                Some(b'0' | b'2') => Some(Restricted::Company),
                _ => None,
            };
        }
        match thirteen {
            [b'0', b'2', ..] | [b'2', ..] => Some(Restricted::Region),
            [b'0', b'4', ..] => Some(Restricted::Company),
            _ => None,
        }
    }
}

/// Its digits, at the length it was given in.
impl fmt::Display for Gtin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.digits)
    }
}

/// Whether the last digit is the check of the others, by GS1's modulo 10:
/// from the right, the check digit weighs 1, the digit before it 3, the one
/// before that 1, and so on, and the weighted sum is a multiple of ten.
fn holds(digits: &[u8]) -> bool {
    let sum = values(digits)
        .rev()
        .enumerate()
        .fold(0_u32, |sum, (at, digit)| {
            let weight = if at % 2 == 0 { 1 } else { 3 };
            sum.saturating_add(digit.saturating_mul(weight))
        });
    sum % 10 == 0
}

#[cfg(test)]
mod tests;
