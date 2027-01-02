//! `Lunarlight\Ident\IdentError`, the `Scheme` it names and its `Reason`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_ident::{Error, Kind};

use crate::entries::runtime_exception;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{Made, thrown_by_factories};
use crate::{enumeration, failure};

enumeration::enumeration!(
    /// What is wrong with a text, in the order the checks are made, by the
    /// name it has in every language. An object PHP makes with no constructor
    /// holds the first, which PHP never makes of a final class of an extension.
    Reason = "Lunarlight\\Ident\\Reason", default TooLong, [
        /// The text is longer than any identifier is written, and was not read.
        TooLong = "TooLong": "too_long",
        /// A character is neither a space, a separator nor one the identifier
        /// is written with.
        Character = "Character": "character",
        /// The text holds nothing but spaces and separators.
        Empty = "Empty": "empty",
        /// Its country's code is not one that has such an identifier.
        Country = "Country": "country",
        /// It has more or fewer characters than one of its kind, or of its
        /// country, has.
        Length = "Length": "length",
        /// A character is not of the kind its place takes.
        Form = "Form": "form",
        /// A part of it is one that is never given out.
        Unissued = "Unissued": "unissued",
        /// Its check digits do not hold.
        Check = "Check": "check",
        /// A phone number is not written in international form, and is no
        /// national number where it is read.
        National = "National": "national",
    ]
);

crate::mirrored::mirrored!(Reason, Kind, read and some of, [
    TooLong, Character, Empty, Country, Length, Form, Unissued, Check, National,
]);

/// The identifiers the component reads, each by the name it has in every
/// language.
#[php_enum]
#[php(name = "Lunarlight\\Ident\\Scheme")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scheme {
    /// A GS1 Global Trade Item Number, the digits under a barcode.
    #[default]
    #[php(value = "gtin")]
    Gtin,
    /// An International Bank Account Number, ISO 13616.
    #[php(value = "iban")]
    Iban,
    /// The VAT identification number of an EU member state, or of Northern
    /// Ireland.
    #[php(value = "vat")]
    Vat,
    /// The number the Dutch Chamber of Commerce gives a business.
    #[php(value = "kvk")]
    Kvk,
    /// A Dutch postcode.
    #[php(value = "postcode")]
    Postcode,
    /// A phone number, ITU-T E.164.
    #[php(value = "phone")]
    Phone,
}

crate::mirrored::mirrored!(Scheme, lunarlight_ident::Scheme, read and some of, [
    Gtin, Iban, Vat, Kvk, Postcode, Phone,
]);

/// Why a text is not the identifier it was read as: the identifier and
/// the kind of fault, and nothing else. It holds nothing of the text, so it
/// may be printed wherever the text may not.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Ident\\IdentError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct IdentError {
    scheme: Scheme,
    reason: Reason,
}

#[php_impl]
impl IdentError {
    /// The identifier the text was read as.
    #[php(getter)]
    pub fn get_scheme(&self) -> Scheme {
        self.scheme
    }

    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// What is wrong.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// What is wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.reason.read().name()
    }
}

impl IdentError {
    /// The crate's refusal, to be thrown, saying `not an IBAN: its check digits
    /// do not hold`. One of a scheme or a kind PHP has no case for yet is an
    /// `Error` that names it, which no build of the extension's own crate
    /// makes.
    pub(crate) fn thrown(error: Error) -> PhpException {
        let unknown = error.kind();
        let cased = Scheme::of(error.scheme()).zip(Reason::of(error.reason()));
        let made = cased.map(|(scheme, reason)| Made::of(Self { scheme, reason }, &error));
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for IdentError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(
            &Error::new(self.scheme.read(), self.reason.read()),
            code,
        ))
    }
}
