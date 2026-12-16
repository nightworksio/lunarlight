//! `Lunarlight\Ident\Reading`, what every identifier is read past, and
//! `Lunarlight\Ident\Sums`, two of the sums identifiers are checked by and
//! the calendar a birth date in one is held to.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::thrown::made_by_factories;

/// What every identifier is read with: no more than `MOST_BYTES` bytes,
/// and the spaces and separators people write between its groups left out.
/// It has static members alone.
#[php_class]
#[php(name = "Lunarlight\\Ident\\Reading")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Reading;

#[php_impl]
impl Reading {
    /// The longest text read, in bytes: the longest identifier is an IBAN of
    /// 34 characters, 42 with a space between each group of four, so a
    /// text past this is no identifier however it is spaced.
    const MOST_BYTES: i64 = 64;

    /// What is read as a space, wherever it stands: what a person types,
    /// what a paste from a cell brings, and the no-break and thin spaces a
    /// document groups digits with.
    pub fn spaces() -> Vec<String> {
        lunarlight_ident::SPACES.map(String::from).to_vec()
    }

    /// What a person writes between the groups of an identifier, beside a
    /// space.
    pub fn separators() -> Vec<String> {
        lunarlight_ident::SEPARATORS.map(String::from).to_vec()
    }
}

/// Two of the sums identifiers are checked by, open to a caller that checks
/// a value of its own by one, as a scanner does of a run of characters it
/// finds, and the calendar the birth date a personal number begins with is
/// held to. Each answers the sum alone: a length, a country and check
/// digits that are given out are the reader's to check. It has static
/// methods alone.
#[php_class]
#[php(name = "Lunarlight\\Ident\\Sums")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Sums;

#[php_impl]
impl Sums {
    /// Whether `digits` are nine ASCII digits that pass the 11-test of a
    /// Dutch citizen service number and of a company's RSIN. Nine zeros
    /// pass the sum, and are no number anyone is given.
    #[php(sensitive(digits))]
    pub fn eleven_test(digits: BinarySlice<u8>) -> bool {
        lunarlight_ident::eleven_test(digits.into())
    }

    /// What is left modulo 97 of `characters` read as ISO 7064's MOD 97-10
    /// reads them, a digit as itself and a capital as the two digits of its
    /// place after the digits; `null` where one is neither.
    #[php(name = "mod97And10", sensitive(characters))]
    pub fn mod_97_10(characters: BinarySlice<u8>) -> Option<u32> {
        lunarlight_ident::mod_97_10(characters.into())
    }

    /// Whether `day` of `month`, from 1 to 12, in `year` is a day of the
    /// Gregorian calendar, run back past the year it was taken up in. A
    /// number below zero is of no day.
    pub fn real_date(year: i64, month: i64, day: i64) -> bool {
        match (
            u32::try_from(year),
            u32::try_from(month),
            u32::try_from(day),
        ) {
            (Ok(year), Ok(month), Ok(day)) => lunarlight_ident::real_date(year, month, day),
            _ => false,
        }
    }
}
