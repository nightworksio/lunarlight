//! `Lunarlight\Ident\IdentError`, the `Scheme` it names and its `Reason`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_ident::{Error, Kind};

use crate::entries::runtime_exception;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{Made, thrown_by_factories};
use crate::{enumeration, failure};

/// What is wrong with a text, in the order the checks are made, by the
/// name it has in every language. An object PHP makes with no constructor
/// holds the first, which PHP never makes of a final class of an extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The text is longer than any identifier is written, and was not read.
    #[default]
    TooLong,
    /// A character is neither a space, a separator nor one the identifier
    /// is written with.
    Character,
    /// The text holds nothing but spaces and separators.
    Empty,
    /// Its country's code is not one that has such an identifier.
    Country,
    /// It has more or fewer characters than one of its kind, or of its
    /// country, has.
    Length,
    /// A character is not of the kind its place takes.
    Form,
    /// A part of it is one that is never given out.
    Unissued,
    /// Its check digits do not hold.
    Check,
    /// A phone number is not written in international form, and is no
    /// national number where it is read.
    National,
}

impl Reason {
    /// Every case, in the order they are declared.
    const ALL: [Self; 9] = [
        Self::TooLong,
        Self::Character,
        Self::Empty,
        Self::Country,
        Self::Length,
        Self::Form,
        Self::Unissued,
        Self::Check,
        Self::National,
    ];

    /// The crate's kind this case is.
    pub(crate) const fn read(self) -> Kind {
        match self {
            Self::TooLong => Kind::TooLong,
            Self::Character => Kind::Character,
            Self::Empty => Kind::Empty,
            Self::Country => Kind::Country,
            Self::Length => Kind::Length,
            Self::Form => Kind::Form,
            Self::Unissued => Kind::Unissued,
            Self::Check => Kind::Check,
            Self::National => Kind::National,
        }
    }

    /// The case the crate's kind is, or none where the crate refuses for a
    /// kind PHP has no case for yet: the crate's kinds may grow.
    fn of(kind: Kind) -> Option<Self> {
        enumeration::case_of(&Self::ALL, Self::read, &kind)
    }
}

enumeration::enumeration!(Reason, "Lunarlight\\Ident\\Reason", [
    TooLong = "TooLong": "too_long",
    Character = "Character": "character",
    Empty = "Empty": "empty",
    Country = "Country": "country",
    Length = "Length": "length",
    Form = "Form": "form",
    Unissued = "Unissued": "unissued",
    Check = "Check": "check",
    National = "National": "national",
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

impl Scheme {
    /// Every case, in the order they are declared.
    const ALL: [Self; 6] = [
        Self::Gtin,
        Self::Iban,
        Self::Vat,
        Self::Kvk,
        Self::Postcode,
        Self::Phone,
    ];

    /// The crate's scheme this case is.
    pub(crate) const fn read(self) -> lunarlight_ident::Scheme {
        match self {
            Self::Gtin => lunarlight_ident::Scheme::Gtin,
            Self::Iban => lunarlight_ident::Scheme::Iban,
            Self::Vat => lunarlight_ident::Scheme::Vat,
            Self::Kvk => lunarlight_ident::Scheme::Kvk,
            Self::Postcode => lunarlight_ident::Scheme::Postcode,
            Self::Phone => lunarlight_ident::Scheme::Phone,
        }
    }

    /// The case the crate's scheme is, or none where PHP has no case for it
    /// yet: the crate's schemes may grow.
    fn of(scheme: lunarlight_ident::Scheme) -> Option<Self> {
        enumeration::case_of(&Self::ALL, Self::read, &scheme)
    }
}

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
