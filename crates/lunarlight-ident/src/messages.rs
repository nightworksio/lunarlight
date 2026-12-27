//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A GTIN is the number under a barcode. It ends the first half of `refused`.
pub(crate) const fn scheme_gtin() -> Message<'static> {
    Message::plain("ident.scheme.gtin", "a GTIN")
}

/// An IBAN is the number of a bank account. It ends the first half of `refused`.
pub(crate) const fn scheme_iban() -> Message<'static> {
    Message::plain("ident.scheme.iban", "an IBAN")
}

/// A VAT number is the one a business pays its tax under. It ends the first half of `refused`.
pub(crate) const fn scheme_vat() -> Message<'static> {
    Message::plain("ident.scheme.vat", "an EU VAT number")
}

/// A `KvK` number is given by the Dutch Chamber of Commerce. It ends the first half of `refused`.
pub(crate) const fn scheme_kvk() -> Message<'static> {
    Message::plain("ident.scheme.kvk", "a KvK number")
}

/// A postcode is a part of an address. It ends the first half of `refused`.
pub(crate) const fn scheme_postcode() -> Message<'static> {
    Message::plain("ident.scheme.postcode", "a Dutch postcode")
}

/// It ends the first half of `refused`.
pub(crate) const fn scheme_phone() -> Message<'static> {
    Message::plain("ident.scheme.phone", "a phone number")
}

/// An identifier is a number or a code such as an IBAN, a VAT number or a postcode; it is not shown.
pub(crate) const fn kind_too_long() -> Message<'static> {
    Message::plain("ident.kind.too_long", "the text is longer than any is written")
}

/// An identifier is a number or a code such as an IBAN, a VAT number or a postcode; it is not shown.
pub(crate) const fn kind_character() -> Message<'static> {
    Message::plain("ident.kind.character", "it holds a character none is written with")
}

/// An identifier is a number or a code such as an IBAN, a VAT number or a postcode; it is not shown.
pub(crate) const fn kind_empty() -> Message<'static> {
    Message::plain("ident.kind.empty", "it holds nothing but spaces and separators")
}

/// An identifier is a number or a code such as an IBAN, a VAT number or a postcode; it is not shown. Some begin with the letters of a country.
pub(crate) const fn kind_country() -> Message<'static> {
    Message::plain("ident.kind.country", "its country's code is not one that has them")
}

/// An identifier is a number or a code such as an IBAN, a VAT number or a postcode; it is not shown.
pub(crate) const fn kind_length() -> Message<'static> {
    Message::plain("ident.kind.length", "it has more or fewer characters than one has")
}

/// An identifier is a number or a code such as an IBAN, a VAT number or a postcode; it is not shown. A letter is where a digit goes, say.
pub(crate) const fn kind_form() -> Message<'static> {
    Message::plain("ident.kind.form", "a character is not of the kind its place takes")
}

/// An identifier is a number or a code such as an IBAN, a VAT number or a postcode; it is not shown. It is written as one, and no such one exists.
pub(crate) const fn kind_unissued() -> Message<'static> {
    Message::plain("ident.kind.unissued", "a part of it is one that is never given out")
}

/// An identifier is a number or a code such as an IBAN, a VAT number or a postcode; it is not shown. Check digits are worked out from the others, so that a mistake is seen.
pub(crate) const fn kind_check() -> Message<'static> {
    Message::plain("ident.kind.check", "its check digits do not hold")
}

/// It is said of a phone number; one in international form begins with a plus sign.
pub(crate) const fn kind_national() -> Message<'static> {
    Message::plain("ident.kind.national", "it is not written in international form, and is no national number where it is read")
}

/// What it is not is one of the messages under `scheme`, and why one of those under `kind`.
pub(crate) fn refused<'m>(scheme: &'m dyn Says, fault: &'m dyn Says) -> Message<'m> {
    let english = format!("not {scheme}: {fault}");
    Message::new("ident.refused", english)
        .public("scheme", scheme.said())
        .public("fault", fault.said())
}

/// A GTIN is the number under a barcode.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_gtin() -> Sentence<'static> {
    Sentence::plain("ident.explained.what.gtin", "The GTIN is not valid.")
}

/// An IBAN is the number of a bank account.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_iban() -> Sentence<'static> {
    Sentence::plain("ident.explained.what.iban", "The IBAN is not valid.")
}

/// A VAT number is the one a business pays its tax under.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_vat() -> Sentence<'static> {
    Sentence::plain("ident.explained.what.vat", "The VAT number is not valid.")
}

/// A `KvK` number is given by the Dutch Chamber of Commerce.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_kvk() -> Sentence<'static> {
    Sentence::plain("ident.explained.what.kvk", "The KvK number is not valid.")
}

/// A postcode is a part of an address.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_postcode() -> Sentence<'static> {
    Sentence::plain("ident.explained.what.postcode", "The postcode is not valid.")
}

/// It is that of a person or a business.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_phone() -> Sentence<'static> {
    Sentence::plain("ident.explained.what.phone", "The phone number is not valid.")
}

/// It is said of the identifier.
#[cfg(feature = "problem")]
pub(crate) const fn explained_means() -> Sentence<'static> {
    Sentence::plain("ident.explained.means", "It was not taken, and nothing was done with it.")
}

/// It is said to whoever typed the identifier.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_check() -> Sentence<'static> {
    Sentence::plain("ident.explained.todo.check", "Check it against where it is written: a character is most likely mistyped, or two are swapped.")
}

/// The identifier begins with the letters of a country, such as NL.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_country() -> Sentence<'static> {
    Sentence::plain("ident.explained.todo.country", "Check the country's letters it starts with.")
}

/// It is said of a phone number; the calling code of a country is such as 31.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_national() -> Sentence<'static> {
    Sentence::plain("ident.explained.todo.national", "Write it in international form, with + and the country's calling code.")
}

/// It is said to whoever typed the identifier.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_other() -> Sentence<'static> {
    Sentence::plain("ident.explained.todo.other", "Give it as it is written where it comes from, its letters and digits and nothing else.")
}
