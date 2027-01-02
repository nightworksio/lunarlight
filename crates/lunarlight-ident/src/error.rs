//! Why a text is not the identifier it was read as.

use lunarlight_said::Message;

use crate::messages;

/// The identifiers this crate reads, each by the name a caller and a vector
/// know it by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Scheme {
    /// A GS1 Global Trade Item Number, the digits under a barcode.
    Gtin,
    /// An International Bank Account Number, ISO 13616.
    Iban,
    /// The VAT identification number of an EU member state, or of Northern
    /// Ireland.
    Vat,
    /// The number the Dutch Chamber of Commerce gives a business it
    /// registers.
    Kvk,
    /// A Dutch postcode.
    Postcode,
    /// A phone number, ITU-T E.164.
    Phone,
}

impl Scheme {
    /// Every scheme, in the order they are declared.
    pub const ALL: [Self; 6] = [
        Self::Gtin,
        Self::Iban,
        Self::Vat,
        Self::Kvk,
        Self::Postcode,
        Self::Phone,
    ];

    /// Its name, in `snake_case`: what a caller matches on and what a
    /// vector names.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Gtin => "gtin",
            Self::Iban => "iban",
            Self::Vat => "vat",
            Self::Kvk => "kvk",
            Self::Postcode => "postcode",
            Self::Phone => "phone",
        }
    }

    /// What it is called after "the": `IBAN`, `VAT number`.
    #[must_use]
    pub const fn called(self) -> &'static str {
        match self {
            Self::Gtin => "GTIN",
            Self::Iban => "IBAN",
            Self::Vat => "VAT number",
            Self::Kvk => "KvK number",
            Self::Postcode => "postcode",
            Self::Phone => "phone number",
        }
    }
}

lunarlight_named::named!(Scheme);

/// What one is called in a sentence: `an IBAN`, `a Dutch postcode`.
impl Scheme {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Gtin => messages::scheme_gtin(),
            Self::Iban => messages::scheme_iban(),
            Self::Vat => messages::scheme_vat(),
            Self::Kvk => messages::scheme_kvk(),
            Self::Postcode => messages::scheme_postcode(),
            Self::Phone => messages::scheme_phone(),
        }
    }
}

lunarlight_said::says!(Scheme);

/// What is wrong with a text, in the order the checks are made: the first
/// that fails is the one named.
///
/// None holds a part of the text. An account, a phone number or the VAT
/// number of a sole trader is a person's data, and an error is the thing
/// most often printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The text is longer than [`MOST_BYTES`](crate::MOST_BYTES), and was
    /// not read.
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
    /// A character is not of the kind its place takes: a letter where a
    /// digit goes, or the wrong letter where one is fixed.
    Form,
    /// Its characters are of the right kinds, and a part of it is one that
    /// is never given out: a leading zero, a postcode's banned letters, a
    /// birth date that does not exist.
    Unissued,
    /// Its check digits do not hold.
    Check,
    /// A phone number is not written in international form, and is no
    /// national number where it is read.
    National,
}

impl Kind {
    /// Every kind, in the order the checks are made.
    pub const ALL: [Self; 9] = [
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

    /// The kind's name, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::Character => "character",
            Self::Empty => "empty",
            Self::Country => "country",
            Self::Length => "length",
            Self::Form => "form",
            Self::Unissued => "unissued",
            Self::Check => "check",
            Self::National => "national",
        }
    }
}

lunarlight_named::named!(Kind);

/// What is wrong, without which identifier: `its check digits do not
/// hold`.
impl Kind {
    const fn message(self) -> Message<'static> {
        match self {
            Self::TooLong => messages::kind_too_long(),
            Self::Character => messages::kind_character(),
            Self::Empty => messages::kind_empty(),
            Self::Country => messages::kind_country(),
            Self::Length => messages::kind_length(),
            Self::Form => messages::kind_form(),
            Self::Unissued => messages::kind_unissued(),
            Self::Check => messages::kind_check(),
            Self::National => messages::kind_national(),
        }
    }
}

lunarlight_said::says!(Kind);

/// Why a text is not the identifier it was read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Error {
    scheme: Scheme,
    kind: Kind,
}

impl Error {
    /// The text is not one of `scheme`, for `kind`: what a binding that
    /// holds a refusal by its scheme and its kind makes again, to have it
    /// explained.
    #[must_use]
    pub const fn new(scheme: Scheme, kind: Kind) -> Self {
        Self { scheme, kind }
    }

    /// The identifier the text was read as.
    #[must_use]
    pub const fn scheme(&self) -> Scheme {
        self.scheme
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// What is wrong, in `snake_case`: the [`name`](Kind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }
}

/// `not an IBAN: its check digits do not hold`.
impl Error {
    fn message(&self) -> Message<'_> {
        messages::refused(&self.scheme, &self.kind)
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_identifier_and_a_kind_are_read_back_by_their_names() {
        for scheme in Scheme::ALL {
            assert_eq!(Scheme::named(scheme.name()), Some(scheme));
        }
        for kind in Kind::ALL {
            assert_eq!(Kind::named(kind.name()), Some(kind));
        }
        assert_eq!(Scheme::named("IBAN"), None);
        assert_eq!(Scheme::nearest("postcde"), Some(Scheme::Postcode));
        assert_eq!(Kind::named("TooLong"), None);
        assert_eq!(Kind::nearest("character_"), Some(Kind::Character));
    }

    #[test]
    fn each_refusal_says_which_identifier_and_what_without_the_text() {
        let error = Error::new(Scheme::Iban, Kind::Check);
        assert_eq!(
            error.to_string(),
            "not an IBAN: its check digits do not hold"
        );
        assert_eq!(error.kind(), "check");
        assert_eq!(error.reason(), Kind::Check);
        assert_eq!(error.scheme(), Scheme::Iban);
        let boxed: Box<dyn std::error::Error> = Box::new(error);
        assert_eq!(boxed.to_string(), error.to_string());
        assert_eq!(format!("{error:?}"), "Error { scheme: Iban, kind: Check }");
        let words: Vec<String> = Scheme::ALL.iter().map(ToString::to_string).collect();
        assert_eq!(
            words,
            [
                "a GTIN",
                "an IBAN",
                "an EU VAT number",
                "a KvK number",
                "a Dutch postcode",
                "a phone number"
            ]
        );
        let called: Vec<&str> = Scheme::ALL.iter().map(|scheme| scheme.called()).collect();
        assert_eq!(
            called,
            [
                "GTIN",
                "IBAN",
                "VAT number",
                "KvK number",
                "postcode",
                "phone number"
            ]
        );
    }

    #[test]
    fn every_name_is_its_own() {
        let mut kinds: Vec<&str> = Kind::ALL.iter().map(|kind| kind.name()).collect();
        let mut schemes: Vec<&str> = Scheme::ALL.iter().map(|scheme| scheme.name()).collect();
        let (all_kinds, all_schemes) = (kinds.len(), schemes.len());
        kinds.sort_unstable();
        kinds.dedup();
        schemes.sort_unstable();
        schemes.dedup();
        assert_eq!((kinds.len(), schemes.len()), (all_kinds, all_schemes));
    }
}
