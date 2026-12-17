//! `Lunarlight\Ident\Gtin` and the `Restricted` kinds GS1 keeps out of open
//! trade, `Iban`, `Kvk` and `Postcode`: identifiers each read whole, with
//! their parts read once, when they are read.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;

use super::IdentError;
use crate::failure;
use crate::thrown::made_by_factories;

/// `text` as the crate reads it: UTF-8, each piece that is none U+FFFD.
pub(super) fn text(text: BinarySlice<u8>) -> String {
    String::from_utf8_lossy(text.into()).into_owned()
}

/// The kinds of number GS1 keeps out of open trade, for a store or a
/// company to give its own items, which name no item outside it, by the
/// name each has in every language.
#[php_enum]
#[php(name = "Lunarlight\\Ident\\Restricted")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restricted {
    /// Within a region: prefixes `02` and `20` to `29`.
    #[php(value = "region")]
    Region,
    /// Within one company: prefix `04`, and a GTIN-8's `0` and `2`.
    #[php(value = "company")]
    Company,
}

/// A GS1 Global Trade Item Number: the 8, 12, 13 or 14 digits under a
/// trade item's barcode, written at the length it was given in. Only
/// `Gtin::read()` makes one.
#[php_class]
#[php(name = "Lunarlight\\Ident\\Gtin")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Gtin {
    text: String,
    fourteen: String,
    restricted: Option<Restricted>,
}

#[php_impl]
impl Gtin {
    /// The GTIN `text` writes, its spaces, hyphens and dots left out.
    ///
    /// # Errors
    ///
    /// An `IdentError` where it holds anything but digits and those, has
    /// none, is none of `lengths()` long, or its check digit does not hold.
    #[php(sensitive(text))]
    pub fn read(text: BinarySlice<u8>) -> Result<Self, PhpException> {
        let gtin = lunarlight_ident::Gtin::read(&self::text(text)).map_err(IdentError::thrown)?;
        let restricted = match gtin.restricted() {
            None => None,
            // The refusal is made before it is known to be needed, as a
            // closure for it would be code no read runs: the crate's
            // numbers are each a case.
            Some(restricted) => {
                let uncased = failure::uncased(restricted.name());
                Some(Restricted::try_from(restricted.name()).or(Err(uncased))?)
            }
        };
        Ok(Self {
            text: gtin.as_str().to_owned(),
            fourteen: gtin.fourteen(),
            restricted,
        })
    }

    /// The lengths a GTIN has: GTIN-8, GTIN-12 (UPC-A), GTIN-13 (EAN-13)
    /// and GTIN-14.
    pub fn lengths() -> Vec<usize> {
        lunarlight_ident::GTIN_LENGTHS.to_vec()
    }

    /// Its digits, at the length it was given in.
    #[php(getter)]
    pub fn get_text(&self) -> String {
        self.text.clone()
    }

    /// Its 14 digits, left-padded with zeros: the form GS1 keeps every GTIN
    /// in, so that each item has one of them whatever its label's length.
    pub fn fourteen(&self) -> String {
        self.fourteen.clone()
    }

    /// Whether GS1 keeps it out of open trade, and for whom: `null` for a
    /// number that may name an item anywhere.
    pub fn restricted(&self) -> Option<Restricted> {
        self.restricted
    }

    /// Its digits, at the length it was given in.
    pub fn __to_string(&self) -> String {
        self.text.clone()
    }
}

/// An International Bank Account Number, in the electronic form ISO 13616
/// gives it, capitals without spaces. Only `Iban::read()` makes one.
#[php_class]
#[php(name = "Lunarlight\\Ident\\Iban")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Iban {
    text: String,
    country: String,
    bban: String,
    printed: String,
}

#[php_impl]
impl Iban {
    /// The IBAN `text` writes, in either case, its spaces, hyphens and dots
    /// left out.
    ///
    /// # Errors
    ///
    /// An `IdentError` where it holds anything but letters, digits and
    /// those, has none, names a country without IBANs, is not that
    /// country's length, or its check does not hold.
    #[php(sensitive(text))]
    pub fn read(text: BinarySlice<u8>) -> Result<Self, PhpException> {
        let iban = lunarlight_ident::Iban::read(&self::text(text)).map_err(IdentError::thrown)?;
        Ok(Self {
            text: iban.as_str().to_owned(),
            country: iban.country().to_owned(),
            bban: iban.bban().to_owned(),
            printed: iban.printed(),
        })
    }

    /// The length of an IBAN in each country that has one, by the country's
    /// code, in the order of the codes: SWIFT's IBAN Registry.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the array.
    pub fn lengths() -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut lengths = ZendHashTable::new();
        for (code, length) in lunarlight_ident::IBAN_LENGTHS {
            lengths.insert(code, length)?;
        }
        Ok(lengths)
    }

    /// Its electronic form: capitals, no spaces.
    #[php(getter)]
    pub fn get_text(&self) -> String {
        self.text.clone()
    }

    /// The code of its country, ISO 3166-1's: `NL`.
    #[php(getter)]
    pub fn get_country(&self) -> String {
        self.country.clone()
    }

    /// The account in its country's own form, after the country and the
    /// check digits.
    #[php(getter)]
    pub fn get_bban(&self) -> String {
        self.bban.clone()
    }

    /// Its print form, the one a person reads: groups of four with a space
    /// between them, `NL91 ABNA 0417 1643 00`.
    pub fn printed(&self) -> String {
        self.printed.clone()
    }

    /// Its electronic form.
    pub fn __to_string(&self) -> String {
        self.text.clone()
    }
}

/// The eight digits the Dutch Chamber of Commerce gives a business, a
/// leading zero kept. Only `Kvk::read()` makes one.
#[php_class]
#[php(name = "Lunarlight\\Ident\\Kvk")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Kvk {
    text: String,
}

#[php_impl]
impl Kvk {
    /// The Chamber of Commerce number `text` writes, its spaces, hyphens
    /// and dots left out.
    ///
    /// # Errors
    ///
    /// An `IdentError` where it holds anything but digits and those, holds
    /// none, or is not eight digits.
    #[php(sensitive(text))]
    pub fn read(text: BinarySlice<u8>) -> Result<Self, PhpException> {
        let kvk = lunarlight_ident::Kvk::read(&self::text(text)).map_err(IdentError::thrown)?;
        Ok(Self {
            text: kvk.as_str().to_owned(),
        })
    }

    /// Its eight digits.
    #[php(getter)]
    pub fn get_text(&self) -> String {
        self.text.clone()
    }

    /// Its eight digits.
    pub fn __to_string(&self) -> String {
        self.text.clone()
    }
}

/// A Dutch postcode, written as the Dutch post writes one, `2601 DC`. Only
/// `Postcode::read()` makes one.
#[php_class]
#[php(name = "Lunarlight\\Ident\\Postcode")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Postcode {
    text: String,
    digits: String,
    letters: String,
}

#[php_impl]
impl Postcode {
    /// The postcode `text` writes, in either case, its spaces, hyphens and
    /// dots left out.
    ///
    /// # Errors
    ///
    /// An `IdentError` where it is not four digits and two letters, starts
    /// with a zero, or ends in letters never given out.
    #[php(sensitive(text))]
    pub fn read(text: BinarySlice<u8>) -> Result<Self, PhpException> {
        let postcode =
            lunarlight_ident::Postcode::read(&self::text(text)).map_err(IdentError::thrown)?;
        Ok(Self {
            text: postcode.as_str().to_owned(),
            digits: postcode.digits().to_owned(),
            letters: postcode.letters().to_owned(),
        })
    }

    /// The pairs of letters the Dutch post never gives a postcode.
    pub fn unissued() -> Vec<&'static str> {
        lunarlight_ident::POSTCODE_UNISSUED.to_vec()
    }

    /// Its digits and its letters with one space between them: `2601 DC`.
    #[php(getter)]
    pub fn get_text(&self) -> String {
        self.text.clone()
    }

    /// Its four digits, which say the town and the part of it: `2601`.
    #[php(getter)]
    pub fn get_digits(&self) -> String {
        self.digits.clone()
    }

    /// Its two letters, which say the street within it: `DC`.
    #[php(getter)]
    pub fn get_letters(&self) -> String {
        self.letters.clone()
    }

    /// Its digits and its letters with one space between them.
    pub fn __to_string(&self) -> String {
        self.text.clone()
    }
}
