//! The number the Dutch Chamber of Commerce gives a business.

use std::fmt;

use crate::text::{Takes, compact};
use crate::{Error, Kind, Scheme};

/// The number of the Dutch Chamber of Commerce: the eight digits the Kamer
/// van Koophandel gives a business it registers, which a Dutch invoice,
/// website and letter must show.
///
/// Eight digits are all it holds to. The numbers once held to an 11-test,
/// and the ones the chamber gives out now do not: a test that refuses them
/// refuses real businesses. A leading zero is a digit of its own, as the
/// numbers once began with the code of the chamber that gave them, and is
/// kept; a number a spreadsheet wrote without it is seven digits, and
/// refused rather than guessed at.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Kvk {
    digits: String,
}

impl Kvk {
    /// The Chamber of Commerce number `text` writes, its spaces, hyphens and dots left out.
    ///
    /// # Errors
    ///
    /// Where the text holds anything but digits and those, holds none, or
    /// is not eight digits.
    pub fn read(text: &str) -> Result<Self, Error> {
        let digits = compact(text, Scheme::Kvk, Takes::Digits)?;
        if digits.len() != 8 {
            return Err(Error::new(Scheme::Kvk, Kind::Length));
        }
        Ok(Self { digits })
    }

    /// Its eight digits.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.digits
    }
}

/// Its eight digits.
impl fmt::Display for Kvk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.digits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eight_digits_are_a_kvk_number_whatever_their_sum() {
        for (text, read) in [
            ("69599084", "69599084"),
            ("6959 9084", "69599084"),
            ("69.59.90.84", "69599084"),
            ("01234567", "01234567"),
            // Neither holds to the 11-test, which the newer numbers do not.
            ("12345678", "12345678"),
            ("87654321", "87654321"),
        ] {
            let kvk = Kvk::read(text).unwrap();
            assert_eq!(kvk.as_str(), read);
            assert_eq!(kvk.to_string(), read);
        }
    }

    #[test]
    fn anything_else_is_refused() {
        for (text, kind) in [
            ("", Kind::Empty),
            ("1234567", Kind::Length),
            ("123456789", Kind::Length),
            ("KvK 12345678", Kind::Character),
            ("1234567O", Kind::Character),
        ] {
            assert_eq!(Kvk::read(text).unwrap_err().reason(), kind, "{text}");
        }
        assert_eq!(Kvk::read("1").unwrap_err().scheme(), Scheme::Kvk);
    }
}
