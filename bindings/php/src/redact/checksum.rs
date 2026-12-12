//! `Lunarlight\Redact\Checksum`: the sums a shape asks of what its pattern
//! finds before it is removed.

use ext_php_rs::prelude::*;

/// A sum the characters of a value hold to. A pattern finds a number of
/// the right length; a checksum tells a number that is one from a number
/// that only looks like one.
#[php_enum]
#[php(name = "Lunarlight\\Redact\\Checksum")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checksum {
    /// An IBAN, by ISO 13616: the length its country gives it, and what is
    /// left over modulo 97 one.
    #[php(value = "iban")]
    Iban,
    /// A Dutch citizen service number (BSN), by the 11-test.
    #[php(value = "bsn")]
    Bsn,
}
