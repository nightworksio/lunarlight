//! `Lunarlight\Ident\Vat` and the `Country` whose number it is.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::IdentError;
use super::codes::text;
use crate::failure;
use crate::thrown::made_by_factories;

/// A country whose VAT numbers the EU's VIES system answers for: the 27
/// member states and Northern Ireland, each of the prefix its numbers start
/// with, `EL` for Greece and `XI` for Northern Ireland. Its `iso()` is the
/// code an address writes.
#[php_enum]
#[php(name = "Lunarlight\\Ident\\Country")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Country {
    /// `AT`.
    #[php(value = "AT")]
    Austria,
    /// `BE`.
    #[php(value = "BE")]
    Belgium,
    /// `BG`.
    #[php(value = "BG")]
    Bulgaria,
    /// `CY`.
    #[php(value = "CY")]
    Cyprus,
    /// `CZ`.
    #[php(value = "CZ")]
    Czechia,
    /// `DE`.
    #[php(value = "DE")]
    Germany,
    /// `DK`.
    #[php(value = "DK")]
    Denmark,
    /// `EE`.
    #[php(value = "EE")]
    Estonia,
    /// `EL`, and `GR` in ISO 3166.
    #[php(value = "EL")]
    Greece,
    /// `ES`.
    #[php(value = "ES")]
    Spain,
    /// `FI`.
    #[php(value = "FI")]
    Finland,
    /// `FR`.
    #[php(value = "FR")]
    France,
    /// `HR`.
    #[php(value = "HR")]
    Croatia,
    /// `HU`.
    #[php(value = "HU")]
    Hungary,
    /// `IE`.
    #[php(value = "IE")]
    Ireland,
    /// `IT`.
    #[php(value = "IT")]
    Italy,
    /// `LT`.
    #[php(value = "LT")]
    Lithuania,
    /// `LU`.
    #[php(value = "LU")]
    Luxembourg,
    /// `LV`.
    #[php(value = "LV")]
    Latvia,
    /// `MT`.
    #[php(value = "MT")]
    Malta,
    /// `NL`.
    #[php(value = "NL")]
    Netherlands,
    /// `PL`.
    #[php(value = "PL")]
    Poland,
    /// `PT`.
    #[php(value = "PT")]
    Portugal,
    /// `RO`.
    #[php(value = "RO")]
    Romania,
    /// `SE`.
    #[php(value = "SE")]
    Sweden,
    /// `SI`.
    #[php(value = "SI")]
    Slovenia,
    /// `SK`.
    #[php(value = "SK")]
    Slovakia,
    /// `XI`, and part of `GB` in ISO 3166.
    #[php(value = "XI")]
    NorthernIreland,
}

impl Country {
    /// The crate's country this case is, found by its prefix.
    ///
    /// # Errors
    ///
    /// An `Error` where the crate has no country of the prefix, which no
    /// case is declared without: it is made before it is known to be
    /// needed, as a closure for it would be code no case runs.
    pub(super) fn read(self) -> Result<lunarlight_ident::Country, PhpException> {
        let prefix: &str = self.into();
        let unknown = failure::failed("the crate has no country of the prefix", prefix);
        lunarlight_ident::Country::of_prefix(prefix).ok_or(unknown)
    }

    /// The case the crate's country is, by its prefix.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP has no case for it yet: the crate's countries
    /// may grow. It is made before it is known to be needed, as a closure
    /// for it would be code no read runs.
    fn of(country: lunarlight_ident::Country) -> Result<Self, PhpException> {
        let uncased = failure::uncased(country.prefix());
        Self::try_from(country.prefix()).or(Err(uncased))
    }
}

/// A VAT identification number of an EU member state, or of Northern
/// Ireland, held to the check its own state gives its numbers, written as
/// VIES takes one: the country's prefix and the number, in capitals,
/// `NL000099998B57`. Only `Vat::read()` and `Vat::readIn()` make one.
#[php_class]
#[php(name = "Lunarlight\\Ident\\Vat")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Vat {
    text: String,
    country: Country,
    number: String,
}

/// An empty number of Austria, which PHP never makes of a final class of
/// an extension with no constructor.
impl Default for Vat {
    fn default() -> Self {
        Self {
            text: String::new(),
            country: Country::Austria,
            number: String::new(),
        }
    }
}

impl Vat {
    /// The number the crate read.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP has no case for its country.
    fn of(vat: &lunarlight_ident::Vat) -> Result<Self, PhpException> {
        Ok(Self {
            text: vat.as_str().to_owned(),
            country: Country::of(vat.country())?,
            number: vat.number().to_owned(),
        })
    }
}

#[php_impl]
impl Vat {
    /// The VAT number `text` writes, its country's prefix first, in either
    /// case and with any spaces, hyphens and dots. A Greek number written
    /// with `GR` is read as Greece's and written with `EL`.
    ///
    /// # Errors
    ///
    /// An `IdentError` where it does not start with a country's prefix, or
    /// is no number of that country by its length, its form, the parts it
    /// gives out or its check.
    #[php(sensitive(text))]
    pub fn read(text: BinarySlice<u8>) -> Result<Self, PhpException> {
        let vat = lunarlight_ident::Vat::read(&self::text(text)).map_err(IdentError::thrown)?;
        Self::of(&vat)
    }

    /// The VAT number of `country` that `text` writes, with its prefix or
    /// without it: what a form that asks for the country beside the number
    /// is given. A Greek one may start with `EL` or `GR`.
    ///
    /// # Errors
    ///
    /// An `IdentError` where it is no number of `country`.
    #[php(sensitive(text))]
    pub fn read_in(country: Country, text: BinarySlice<u8>) -> Result<Self, PhpException> {
        let vat = lunarlight_ident::Vat::read_in(country.read()?, &self::text(text))
            .map_err(IdentError::thrown)?;
        Self::of(&vat)
    }

    /// The country whose VAT numbers start with `prefix`, in either case:
    /// `EL` and not `GR` for Greece.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP has no case for the crate's country.
    pub fn country_of_prefix(prefix: &str) -> Result<Option<Country>, PhpException> {
        lunarlight_ident::Country::of_prefix(prefix)
            .map(Country::of)
            .transpose()
    }

    /// The country of the ISO 3166-1 code `code`, in either case, as an
    /// address names it: `GR` for Greece. `GB` is no country here.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP has no case for the crate's country.
    pub fn country_of_iso(code: &str) -> Result<Option<Country>, PhpException> {
        lunarlight_ident::Country::of_iso(code)
            .map(Country::of)
            .transpose()
    }

    /// The whole number, its prefix first: `NL000099998B57`.
    #[php(getter)]
    pub fn get_text(&self) -> String {
        self.text.clone()
    }

    /// The country that gave it.
    #[php(getter)]
    pub fn get_country(&self) -> Country {
        self.country
    }

    /// The number after its prefix: `000099998B57`.
    #[php(getter)]
    pub fn get_number(&self) -> String {
        self.number.clone()
    }

    /// The whole number, its prefix first.
    pub fn __to_string(&self) -> String {
        self.text.clone()
    }
}
