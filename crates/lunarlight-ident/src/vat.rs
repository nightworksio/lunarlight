//! The VAT identification numbers of the EU's member states, each held to
//! its own state's check.

use std::fmt;

use crate::text::{Takes, compact};
use crate::{Error, Kind, Scheme};

mod checks;

/// A country whose VAT numbers the EU's VIES system answers for: the 27
/// member states, and Northern Ireland, whose traders in goods are within
/// the EU's VAT area and have numbers of their own.
///
/// A VAT number starts with the country's prefix, which is ISO 3166-1's
/// code but in two places. Greece's is `EL`, the code the EU writes it
/// with, where ISO 3166 writes `GR`; and Northern Ireland's is `XI`, a code
/// ISO 3166 leaves for its users, where the country is part of the United
/// Kingdom, `GB`. [`prefix`](Self::prefix) and [`iso`](Self::iso) answer
/// each, and [`of_iso`](Self::of_iso) finds the country an address names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Country {
    /// `AT`.
    Austria,
    /// `BE`.
    Belgium,
    /// `BG`.
    Bulgaria,
    /// `CY`.
    Cyprus,
    /// `CZ`.
    Czechia,
    /// `DE`.
    Germany,
    /// `DK`.
    Denmark,
    /// `EE`.
    Estonia,
    /// `EL`, and `GR` in ISO 3166.
    Greece,
    /// `ES`.
    Spain,
    /// `FI`.
    Finland,
    /// `FR`.
    France,
    /// `HR`.
    Croatia,
    /// `HU`.
    Hungary,
    /// `IE`.
    Ireland,
    /// `IT`.
    Italy,
    /// `LT`.
    Lithuania,
    /// `LU`.
    Luxembourg,
    /// `LV`.
    Latvia,
    /// `MT`.
    Malta,
    /// `NL`.
    Netherlands,
    /// `PL`.
    Poland,
    /// `PT`.
    Portugal,
    /// `RO`.
    Romania,
    /// `SE`.
    Sweden,
    /// `SI`.
    Slovenia,
    /// `SK`.
    Slovakia,
    /// `XI`, and part of `GB` in ISO 3166.
    NorthernIreland,
}

impl Country {
    /// Every country, in the order of their prefixes.
    pub const ALL: [Self; 28] = [
        Self::Austria,
        Self::Belgium,
        Self::Bulgaria,
        Self::Cyprus,
        Self::Czechia,
        Self::Germany,
        Self::Denmark,
        Self::Estonia,
        Self::Greece,
        Self::Spain,
        Self::Finland,
        Self::France,
        Self::Croatia,
        Self::Hungary,
        Self::Ireland,
        Self::Italy,
        Self::Lithuania,
        Self::Luxembourg,
        Self::Latvia,
        Self::Malta,
        Self::Netherlands,
        Self::Poland,
        Self::Portugal,
        Self::Romania,
        Self::Sweden,
        Self::Slovenia,
        Self::Slovakia,
        Self::NorthernIreland,
    ];

    /// The two capitals a VAT number of the country starts with: `EL` for
    /// Greece, `XI` for Northern Ireland.
    #[must_use]
    pub const fn prefix(self) -> &'static str {
        match self {
            Self::Austria => "AT",
            Self::Belgium => "BE",
            Self::Bulgaria => "BG",
            Self::Cyprus => "CY",
            Self::Czechia => "CZ",
            Self::Germany => "DE",
            Self::Denmark => "DK",
            Self::Estonia => "EE",
            Self::Greece => "EL",
            Self::Spain => "ES",
            Self::Finland => "FI",
            Self::France => "FR",
            Self::Croatia => "HR",
            Self::Hungary => "HU",
            Self::Ireland => "IE",
            Self::Italy => "IT",
            Self::Lithuania => "LT",
            Self::Luxembourg => "LU",
            Self::Latvia => "LV",
            Self::Malta => "MT",
            Self::Netherlands => "NL",
            Self::Poland => "PL",
            Self::Portugal => "PT",
            Self::Romania => "RO",
            Self::Sweden => "SE",
            Self::Slovenia => "SI",
            Self::Slovakia => "SK",
            Self::NorthernIreland => "XI",
        }
    }

    /// The country's code in ISO 3166-1, as an address writes it: `GR` for
    /// Greece, `GB` for Northern Ireland, and the prefix for every other.
    #[must_use]
    pub const fn iso(self) -> &'static str {
        match self {
            Self::Greece => "GR",
            Self::NorthernIreland => "GB",
            _ => self.prefix(),
        }
    }

    /// The country whose VAT numbers start with `prefix`, in either case:
    /// `EL` and not `GR` for Greece.
    #[must_use]
    pub fn of_prefix(prefix: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|country| country.prefix().eq_ignore_ascii_case(prefix))
    }

    /// The country of the ISO 3166-1 code `code`, in either case, as an
    /// address names it: `GR` for Greece.
    ///
    /// `GB` is no country here: it is the United Kingdom, whose own VAT
    /// numbers are not the EU's, and a trader in Northern Ireland is told
    /// by its number's `XI`, which no address writes.
    #[must_use]
    pub fn of_iso(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .filter(|country| *country != Self::NorthernIreland)
            .find(|country| country.iso().eq_ignore_ascii_case(code))
    }
}

/// Its prefix: `EL`.
impl fmt::Display for Country {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.prefix())
    }
}

/// A VAT identification number of an EU member state, or of Northern
/// Ireland, held to the check its own state gives its numbers.
///
/// It is written as VIES takes one: the country's prefix and the number,
/// in capitals, without spaces, hyphens or dots, `NL000099998B57`. A
/// Belgian number of the old nine digits is written with the zero it has
/// gained, and a Greek one of eight likewise.
///
/// A number that passes is one its state could have given out. Whether it
/// has, and to whom, only VIES can say, and nothing here asks it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Vat {
    country: Country,
    text: String,
}

impl Vat {
    /// The VAT number `text` writes, its country's prefix first, in either
    /// case and with any spaces, hyphens and dots.
    ///
    /// A Greek number written with `GR`, ISO 3166's code, is read as
    /// Greece's and written with `EL`: no other country's numbers start
    /// with `GR`, and VIES knows Greece's by `EL` alone.
    ///
    /// # Errors
    ///
    /// Where the text holds a character no VAT number has, holds none, does
    /// not start with a country's prefix, or is not a number of that
    /// country by its length, its form, the parts it gives out or its
    /// check.
    pub fn read(text: &str) -> Result<Self, Error> {
        let text = compact(text, Scheme::Vat, Takes::Vat)?;
        let (Some(prefix), Some(number)) = (text.get(..2), text.get(2..)) else {
            return Err(Error::new(Scheme::Vat, Kind::Length));
        };
        let country = match prefix {
            "GR" => Some(Country::Greece),
            _ => Country::of_prefix(prefix),
        };
        let country = country.ok_or(Error::new(Scheme::Vat, Kind::Country))?;
        Self::checked(country, number)
    }

    /// The VAT number of `country` that `text` writes, with its prefix or
    /// without it: what a form that asks for the country beside the number
    /// is given. A Greek one may start with `EL` or `GR`.
    ///
    /// A number may itself start with its prefix's letters, as a French
    /// one whose key is `FR` does: where the text is no number once they
    /// are read as the prefix, it is read whole.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read) refuses one, but for its prefix: a text
    /// that starts with another country's is refused by `country`'s own
    /// form, as it is no number of `country`. A text that starts with the
    /// prefix and is no number either way is refused as it is without the
    /// prefix.
    pub fn read_in(country: Country, text: &str) -> Result<Self, Error> {
        let text = compact(text, Scheme::Vat, Takes::Vat)?;
        let own = text.strip_prefix(country.prefix());
        let greek = match country {
            Country::Greece => text.strip_prefix(Country::Greece.iso()),
            _ => None,
        };
        match own.or(greek) {
            Some(number) => Self::checked(country, number)
                .or_else(|refused| Self::checked(country, &text).map_err(|_| refused)),
            None => Self::checked(country, &text),
        }
    }

    /// The number of `country` written `number`, without its prefix, once
    /// it is in its normal form and holds to its state's check.
    fn checked(country: Country, number: &str) -> Result<Self, Error> {
        // The digits of a number given out before its state lengthened
        // them, with the zero they gained in front.
        let gained = match (country, number.len()) {
            (Country::Belgium, 9) | (Country::Greece, 8) => "0",
            _ => "",
        };
        let text = format!("{}{gained}{number}", country.prefix());
        let number = text.as_bytes().get(2..).unwrap_or_default();
        checks::check(country, number).map_err(|kind| Error::new(Scheme::Vat, kind))?;
        Ok(Self { country, text })
    }

    /// The country that gave it.
    #[must_use]
    pub const fn country(&self) -> Country {
        self.country
    }

    /// The whole number, its prefix first: `NL000099998B57`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The number after its prefix: `000099998B57`.
    #[must_use]
    pub fn number(&self) -> &str {
        self.text.get(2..).unwrap_or_default()
    }
}

/// The whole number, its prefix first.
impl fmt::Display for Vat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

#[cfg(test)]
mod tests;
