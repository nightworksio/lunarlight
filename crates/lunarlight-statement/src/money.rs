//! Money as whole minor units of a named currency.
//!
//! A float cannot hold a cent: `0.29 * 100.0` is `28.999…`, and a cast makes
//! it 28. So an amount is an integer count of the currency's smallest unit,
//! and the currency says how many of those make one major unit. A yen has no
//! minor unit and a dinar has a thousand, so the count is never assumed to be
//! of hundredths.

use std::fmt;

use serde::{Serialize, Serializer};

/// An ISO 4217 currency code: three letters, held in upper case.
///
/// The code is not checked against the list of currencies in use. A bank
/// statement may name one that was withdrawn, and a code this crate does not
/// know is read at two decimals, as most are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Currency([u8; 3]);

impl Currency {
    /// The euro.
    pub const EUR: Self = Self(*b"EUR");

    /// The currency a three-letter code names, in either case, or `None`
    /// when `code` is not three ASCII letters.
    ///
    /// Banks write the code in upper case and people retype it in lower, and
    /// a `jpy` that found no entry in the table would be read at a hundred
    /// times its value.
    #[must_use]
    pub fn new(code: &str) -> Option<Self> {
        let mut letters = [0u8; 3];
        let mut bytes = code.bytes();
        for letter in &mut letters {
            *letter = bytes
                .next()
                .filter(u8::is_ascii_alphabetic)?
                .to_ascii_uppercase();
        }
        bytes.next().is_none().then_some(Self(letters))
    }

    /// How many decimal places the currency's amounts have: 0 for the yen, 3
    /// for the Kuwaiti dinar, 2 for a code that is not in the table.
    #[must_use]
    pub const fn exponent(self) -> usize {
        match &self.0 {
            b"BIF" | b"CLP" | b"DJF" | b"GNF" | b"ISK" | b"JPY" | b"KMF" | b"KRW" | b"PYG"
            | b"RWF" | b"UGX" | b"UYI" | b"VND" | b"VUV" | b"XAF" | b"XOF" | b"XPF" => 0,
            b"BHD" | b"IQD" | b"JOD" | b"KWD" | b"LYD" | b"OMR" | b"TND" => 3,
            b"CLF" | b"UYW" => 4,
            _ => 2,
        }
    }
}

impl fmt::Display for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|letter| fmt::Write::write_char(f, char::from(*letter)))
    }
}

impl Serialize for Currency {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// An amount of one currency, in whole minor units.
///
/// The count is signed: money that came into the account is positive and
/// money that left it is negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Money {
    minor: i64,
    currency: Currency,
}

impl Money {
    /// The largest count of minor units an amount may hold, either side of
    /// zero: fifteen digits.
    ///
    /// The model is answered in three languages, and a JavaScript number
    /// carries an integer exactly only up to 2^53, which is sixteen digits.
    /// Fifteen is ten trillion euros, so nothing a bank states is lost, and
    /// a figure past it is refused rather than rounded in one language.
    pub const MOST_MINOR: i64 = 999_999_999_999_999;

    /// `minor` units of `currency`, or `None` when the count is past
    /// [`MOST_MINOR`](Self::MOST_MINOR).
    #[must_use]
    pub const fn new(minor: i64, currency: Currency) -> Option<Self> {
        if minor > Self::MOST_MINOR || minor < -Self::MOST_MINOR {
            None
        } else {
            Some(Self { minor, currency })
        }
    }

    /// Nothing, in `currency`.
    #[must_use]
    pub const fn zero(currency: Currency) -> Self {
        Self { minor: 0, currency }
    }

    /// The signed count of minor units.
    #[must_use]
    pub const fn minor(self) -> i64 {
        self.minor
    }

    /// The currency the units are of.
    #[must_use]
    pub const fn currency(self) -> Currency {
        self.currency
    }

    /// The same amount pointing the other way. The range is the same either
    /// side of zero, so this cannot leave it.
    #[must_use]
    pub const fn negated(self) -> Self {
        Self {
            minor: self.minor.saturating_neg(),
            currency: self.currency,
        }
    }

    /// The amount as money leaving the account when `debit`, and as money
    /// entering it otherwise, whichever sign it was written with.
    #[must_use]
    pub const fn directed(self, debit: bool) -> Self {
        // The range is the same either side of zero, so neither saturates.
        let magnitude = self.minor.saturating_abs();
        Self {
            minor: if debit {
                magnitude.saturating_neg()
            } else {
                magnitude
            },
            currency: self.currency,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn currency(code: &str) -> Currency {
        Currency::new(code).unwrap()
    }

    #[test]
    fn a_code_is_three_letters_and_is_held_in_upper_case() {
        assert_eq!(currency("eur"), Currency::EUR);
        assert_eq!(currency("jPy").to_string(), "JPY");
        assert_eq!(Currency::new("EU"), None);
        assert_eq!(Currency::new("EURO"), None);
        assert_eq!(Currency::new("E1R"), None);
        assert_eq!(Currency::new(""), None);
        assert_eq!(Currency::new("€UR"), None);
        assert_eq!(Currency::new("EU "), None);
    }

    #[test]
    fn a_currency_states_how_many_decimals_its_amounts_have() {
        assert_eq!(currency("JPY").exponent(), 0);
        assert_eq!(currency("XPF").exponent(), 0);
        assert_eq!(currency("BIF").exponent(), 0);
        assert_eq!(currency("KWD").exponent(), 3);
        assert_eq!(currency("BHD").exponent(), 3);
        assert_eq!(currency("CLF").exponent(), 4);
        assert_eq!(currency("EUR").exponent(), 2);
        assert_eq!(currency("ZZZ").exponent(), 2);
    }

    #[test]
    fn a_currency_serialises_as_its_code() {
        assert_eq!(serde_json::to_string(&currency("usd")).unwrap(), "\"USD\"");
    }

    #[test]
    fn an_amount_holds_fifteen_digits_either_side_of_zero_and_no_more() {
        let most = Money::new(Money::MOST_MINOR, Currency::EUR).unwrap();
        assert_eq!(most.minor(), 999_999_999_999_999);
        assert_eq!(
            Money::new(-Money::MOST_MINOR, Currency::EUR)
                .unwrap()
                .minor(),
            -Money::MOST_MINOR
        );
        assert_eq!(Money::new(Money::MOST_MINOR + 1, Currency::EUR), None);
        assert_eq!(Money::new(-Money::MOST_MINOR - 1, Currency::EUR), None);
    }

    #[test]
    fn an_amount_names_its_currency_and_serialises_with_it() {
        let amount = Money::new(-1250, currency("USD")).unwrap();
        assert_eq!(amount.currency(), currency("USD"));
        assert_eq!(
            serde_json::to_string(&amount).unwrap(),
            r#"{"minor":-1250,"currency":"USD"}"#
        );
        assert_eq!(
            Money::zero(Currency::EUR),
            Money::new(0, Currency::EUR).unwrap()
        );
    }

    #[test]
    fn an_amount_is_turned_and_directed_without_changing_its_size() {
        let amount = Money::new(700, Currency::EUR).unwrap();
        assert_eq!(amount.negated().minor(), -700);
        assert_eq!(amount.negated().negated(), amount);
        assert_eq!(amount.directed(true).minor(), -700);
        assert_eq!(amount.directed(false).minor(), 700);
        assert_eq!(amount.negated().directed(true).minor(), -700);
        assert_eq!(amount.negated().directed(false).minor(), 700);
    }
}
