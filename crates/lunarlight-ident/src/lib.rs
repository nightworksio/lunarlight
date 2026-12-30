//! Layer 1, values: the standard identifiers a business is given or asked
//! for, each checked and written in its normal form.
//!
//! A product's barcode, a bank account, a VAT number, a Chamber of
//! Commerce number, a postcode and a phone number are typed into forms,
//! pasted from letters and read from files, each spelt a dozen ways, and
//! every project that takes one writes a pattern of its own. A pattern
//! takes a number with a mistyped digit, and two spellings of one number
//! are stored as two.
//!
//! Here each is read by the rule its issuer gives, with the spaces, hyphens
//! and dots people write between its groups, in either case, and written
//! one way, so that two spellings of one number are one value:
//!
//! - [`Gtin`]: the 8, 12, 13 or 14 digits under a barcode, by GS1's check
//!   digit, and whether GS1 keeps it out of open trade ([`Restricted`]),
//!   as a shop's own number for what it weighs is.
//! - [`Iban`]: a bank account by ISO 13616, its country's length in SWIFT's
//!   IBAN Registry and MOD 97-10, written electronically or printed in
//!   groups of four.
//! - [`Vat`]: the VAT number of an EU member state or of Northern Ireland,
//!   by the check its own state gives its numbers ([`Country`]).
//! - [`Kvk`]: the eight digits of the Dutch Chamber of Commerce.
//! - [`Postcode`]: a Dutch postcode, `2601 DC`.
//! - [`Phone`]: a phone number in ITU-T E.164's international form, from
//!   `+`, from a country's exit prefix, or from its own form after its
//!   trunk prefix, as a [`Dialling`] says that country dials.
//! - [`email`]: the grammar of an email address's local part, a dot-atom
//!   of `atext` and of the characters beyond ASCII that hide nothing,
//!   which `schema`, `mail` and `prose` each read an address by.
//!
//! # The two country codes
//!
//! A VAT number starts with its country's code, which is ISO 3166-1's in
//! all but two: Greece writes `EL`, where an address writes `GR`, and
//! Northern Ireland `XI`, where an address is in the United Kingdom, `GB`.
//! [`Country`] holds both codes, finds a country by either, and reads a
//! Greek number written with `GR` as the `EL` that VIES knows it by.
//!
//! # A Dutch VAT number's two checks
//!
//! A Dutch VAT number is nine digits, `B` and two digits. One given out
//! before 2020 is a company's RSIN or a sole trader's citizen service
//! number, and holds to the 11-test; one given to a sole trader since is a
//! number of its own, so that it holds no person's citizen service number,
//! and the whole of it holds to MOD 97-10 instead. A number holds to one of
//! the two.
//!
//! # A phone number without a numbering plan
//!
//! A phone number is read without any country's numbering plan, the
//! tables that say how long its numbers are and where its calling code
//! ends, which change with every country's regulator. What every number
//! holds to is checked: digits after a `+`, the first not a zero, seven to
//! E.164's fifteen of them.
//!
//! The `(0)` a number written for both kinds of caller has, `+31 (0)6 …`,
//! is the trunk digit a caller from abroad does not dial, and is left out.
//!
//! What a plan would tell is not told: a number too short for its country,
//! a number not given out, and `+31 06 …`, a trunk zero written without its
//! brackets, from a country whose numbers keep their zero. A zero is kept as
//! it is written.
//!
//! # The sums
//!
//! Two of the sums the identifiers are checked by are open to a caller
//! that checks a value of its own by one, as a scanner does of a run of
//! characters it finds:
//!
//! - [`eleven_test`], the 11-test of a Dutch citizen service number and of
//!   a company's RSIN;
//! - [`mod_97_10`], ISO 7064's MOD 97-10 of an IBAN and of a creditor's
//!   reference.
//!
//! Each answers the sum alone: a length, a country and check digits that
//! are given out are the reader's to check. [`real_date`] is open as well:
//! whether a day is one of the Gregorian calendar's, which the birth date a
//! personal number begins with is held to, and a timestamp a scanner reads
//! may be.
//!
//! # What is not checked
//!
//! A number that passes is one its issuer could have given out. Whether it
//! has, and to whom, only the issuer's register says: VIES for a VAT
//! number, the Chamber of Commerce for its number, the Dutch post for a postcode,
//! the bank for an account. Nothing here asks any of them, and nothing here
//! reads the clock.
//!
//! An error is the identifier and the kind of fault, and holds nothing of
//! the text: an account, a phone number and a sole trader's VAT number are
//! a person's data, and an error is the thing most often printed. With the
//! `problem` feature, which is off by default, an [`Error`] explains itself
//! as a `lunarlight_problem::Problem`.
//!
//! ```
//! use lunarlight_ident::{Country, Dialling, Gtin, Iban, Kind, Phone, Postcode, Restricted, Vat};
//!
//! assert_eq!(Iban::read("nl91 abna 0417 1643 00").unwrap().as_str(), "NL91ABNA0417164300");
//! assert_eq!(Vat::read("GR 094 259 216").unwrap().as_str(), "EL094259216");
//! assert_eq!(Vat::read_in(Country::Netherlands, "000099998B57").unwrap().as_str(), "NL000099998B57");
//! assert_eq!(Postcode::read("2601dc").unwrap().as_str(), "2601 DC");
//! assert_eq!(Gtin::read("2012345678903").unwrap().restricted(), Some(Restricted::Region));
//!
//! let dutch = Dialling::new(31).unwrap();
//! assert_eq!(Phone::read_in("+31 (0)6 1234 5678", &dutch).unwrap().as_str(), "+31612345678");
//! assert_eq!(Phone::read_in("06-12345678", &dutch).unwrap().as_str(), "+31612345678");
//! assert_eq!(Phone::read("06-12345678").unwrap_err().reason(), Kind::National);
//! ```
//!
//! The answers are in `vectors/ident/`, for every implementation that
//! reads them.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one. Every sum
// here is of a few dozen digits, so none comes near its bound: each
// saturates, which says so and cannot panic.
#![deny(clippy::arithmetic_side_effects)]

pub mod email;
mod error;
mod gtin;
mod iban;
mod kvk;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod phone;
mod postcode;
#[cfg(feature = "problem")]
mod problem;
#[cfg(test)]
mod tables;
mod text;
mod vat;

pub use error::{Error, Kind, Scheme};
pub use gtin::{GTIN_LENGTHS, Gtin, Restricted};
pub use iban::{IBAN_LENGTHS, Iban};
pub use kvk::Kvk;
pub use phone::{Dialling, MOST_PREFIX_DIGITS, PHONE_SEPARATORS, Phone, TRUNK_DIGIT};
pub use postcode::{POSTCODE_UNISSUED, Postcode};
pub use text::{MOST_BYTES, SEPARATORS, SPACES, eleven_test, mod_97_10, real_date};
pub use vat::{Country, Vat};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused identifier into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
