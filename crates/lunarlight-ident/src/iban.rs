//! An International Bank Account Number, by ISO 13616.

use std::fmt;

use crate::text::{Takes, compact, mod_97};
use crate::{Error, Kind, Scheme};

/// The length of an IBAN in each country that has one, by the country's code
/// of ISO 3166-1: SWIFT's IBAN Registry, release 101. SWIFT keeps the registry
/// for ISO 13616, and a code it does not list has no IBAN.
pub const IBAN_LENGTHS: [(&str, usize); 89] = [
    ("AD", 24),
    ("AE", 23),
    ("AL", 28),
    ("AT", 20),
    ("AZ", 28),
    ("BA", 20),
    ("BE", 16),
    ("BG", 22),
    ("BH", 22),
    ("BI", 27),
    ("BR", 29),
    ("BY", 28),
    ("CH", 21),
    ("CR", 22),
    ("CY", 28),
    ("CZ", 24),
    ("DE", 22),
    ("DJ", 27),
    ("DK", 18),
    ("DO", 28),
    ("EE", 20),
    ("EG", 29),
    ("ES", 24),
    ("FI", 18),
    ("FK", 18),
    ("FO", 18),
    ("FR", 27),
    ("GB", 22),
    ("GE", 22),
    ("GI", 23),
    ("GL", 18),
    ("GR", 27),
    ("GT", 28),
    ("HN", 28),
    ("HR", 21),
    ("HU", 28),
    ("IE", 22),
    ("IL", 23),
    ("IQ", 23),
    ("IS", 26),
    ("IT", 27),
    ("JO", 30),
    ("KW", 30),
    ("KZ", 20),
    ("LB", 28),
    ("LC", 32),
    ("LI", 21),
    ("LT", 20),
    ("LU", 20),
    ("LV", 21),
    ("LY", 25),
    ("MC", 27),
    ("MD", 24),
    ("ME", 22),
    ("MK", 19),
    ("MN", 20),
    ("MR", 27),
    ("MT", 31),
    ("MU", 30),
    ("NI", 28),
    ("NL", 18),
    ("NO", 15),
    ("OM", 23),
    ("PK", 24),
    ("PL", 28),
    ("PS", 29),
    ("PT", 25),
    ("QA", 29),
    ("RO", 24),
    ("RS", 22),
    ("RU", 33),
    ("SA", 24),
    ("SC", 31),
    ("SD", 18),
    ("SE", 24),
    ("SI", 19),
    ("SK", 24),
    ("SM", 27),
    ("SO", 23),
    ("ST", 25),
    ("SV", 28),
    ("TL", 23),
    ("TN", 24),
    ("TR", 26),
    ("UA", 29),
    ("VA", 22),
    ("VG", 24),
    ("XK", 20),
    ("YE", 30),
];

/// An International Bank Account Number: a country's code, two check
/// digits and the account in that country's own form, its BBAN.
///
/// It is written in the electronic form ISO 13616 gives it, in capitals and
/// without spaces, which is what a payment file and a bank's API take;
/// [`printed`](Self::printed) writes the form a person reads, in groups of
/// four.
///
/// What is checked is what every IBAN holds to: a country the IBAN
/// Registry lists, the length the registry gives that country, digits for
/// the check, and ISO 7064's MOD 97-10 over the whole. The BBAN's own
/// structure and a country's own check of its account numbers are not:
/// MOD 97-10 already finds nearly every mistyped character, and two
/// characters swapped.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Iban {
    text: String,
}

impl Iban {
    /// The IBAN `text` writes, in either case, its spaces, hyphens and dots
    /// left out.
    ///
    /// # Errors
    ///
    /// Where the text holds anything but letters, digits and those, has
    /// none, does not start with a country's two letters, names a country
    /// without IBANs, is not that country's length, has no two digits for
    /// its check, or its check does not hold.
    pub fn read(text: &str) -> Result<Self, Error> {
        let text = compact(text, Scheme::Iban, Takes::Alphanumeric)?;
        let refused = |kind| Err(Error::new(Scheme::Iban, kind));
        let bytes = text.as_bytes();
        let (Some(country), Some(check)) = (bytes.get(..2), bytes.get(2..4)) else {
            return refused(Kind::Length);
        };
        if !country.iter().all(u8::is_ascii_uppercase) {
            return refused(Kind::Form);
        }
        let Some(length) = length_in(country) else {
            return refused(Kind::Country);
        };
        if bytes.len() != length {
            return refused(Kind::Length);
        }
        if !check.iter().all(u8::is_ascii_digit) {
            return refused(Kind::Form);
        }
        // MOD 97-10 gives check digits from 02 to 98. 00, 01 and 99 pass
        // the sum where 97, 98 and 02 do, and are never given out.
        if matches!(check, b"00" | b"01" | b"99") {
            return refused(Kind::Check);
        }
        // The country and its check moved to the end, and what is left
        // modulo 97 is 1.
        let (front, account) = bytes.split_at(4);
        if mod_97(account.iter().chain(front)) != 1 {
            return refused(Kind::Check);
        }
        Ok(Self { text })
    }

    /// Its electronic form: capitals, no spaces.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The code of its country, ISO 3166-1's: `NL`.
    #[must_use]
    pub fn country(&self) -> &str {
        self.text.get(..2).unwrap_or_default()
    }

    /// The account in its country's own form, after the country and the
    /// check digits.
    #[must_use]
    pub fn bban(&self) -> &str {
        self.text.get(4..).unwrap_or_default()
    }

    /// Its print form, the one a person reads: groups of four with a space
    /// between them, `NL91 ABNA 0417 1643 00`.
    #[must_use]
    pub fn printed(&self) -> String {
        let mut printed = String::with_capacity(self.text.len().saturating_mul(5) / 4);
        for (at, character) in self.text.chars().enumerate() {
            if at > 0 && at % 4 == 0 {
                printed.push(' ');
            }
            printed.push(character);
        }
        printed
    }
}

/// Its electronic form: capitals, no spaces.
impl fmt::Display for Iban {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// The length of an IBAN of `country`, or nothing where the country has
/// none.
fn length_in(country: &[u8]) -> Option<usize> {
    IBAN_LENGTHS
        .iter()
        .find(|(code, _)| code.as_bytes() == country)
        .map(|(_, length)| *length)
}

#[cfg(test)]
mod tests;
