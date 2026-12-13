//! A Dutch postcode.

use std::fmt;

use crate::text::{Takes, compact, digits};
use crate::{Error, Kind, Scheme};

/// The pairs of letters the Dutch post never gives a postcode, for what they
/// stood for in the Second World War.
pub const POSTCODE_UNISSUED: [&str; 3] = ["SA", "SD", "SS"];

/// A Dutch postcode: four digits, the first of them not a zero, and two
/// capitals.
///
/// It is written as the Dutch post writes one, with one space between its digits
/// and its letters, `2601 DC`. Whether a code is one the post has given out,
/// and to which street, only its register says.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Postcode {
    text: String,
}

impl Postcode {
    /// The postcode `text` writes, in either case, its spaces, hyphens and
    /// dots left out.
    ///
    /// # Errors
    ///
    /// Where the text holds anything but letters, digits and those, holds
    /// none, is not six of them, is not four digits and two letters, starts
    /// with a zero, or ends in letters never given out.
    pub fn read(text: &str) -> Result<Self, Error> {
        let kept = compact(text, Scheme::Postcode, Takes::Alphanumeric)?;
        let refused = |kind| Err(Error::new(Scheme::Postcode, kind));
        if kept.len() != 6 {
            return refused(Kind::Length);
        }
        let (number, letters) = kept.split_at(4);
        if !digits(number.as_bytes()) || !letters.bytes().all(|byte| byte.is_ascii_uppercase()) {
            return refused(Kind::Form);
        }
        if number.starts_with('0') || POSTCODE_UNISSUED.contains(&letters) {
            return refused(Kind::Unissued);
        }
        Ok(Self {
            text: format!("{number} {letters}"),
        })
    }

    /// Its digits and its letters with one space between them: `2601 DC`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Its four digits, which say the town and the part of it: `2601`.
    #[must_use]
    pub fn digits(&self) -> &str {
        self.text.get(..4).unwrap_or_default()
    }

    /// Its two letters, which say the street within it: `DC`.
    #[must_use]
    pub fn letters(&self) -> &str {
        self.text.get(5..).unwrap_or_default()
    }
}

/// Its digits and its letters with one space between them.
impl fmt::Display for Postcode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_postcode_is_written_with_one_space() {
        for text in [
            "2601 DC",
            "2601DC",
            "2601 dc",
            " 2601  dc ",
            "2601-DC",
            "9999 ZZ",
            "1000 AA",
        ] {
            let postcode = Postcode::read(text).unwrap();
            assert_eq!(postcode.as_str().len(), 7, "{text}");
            assert_eq!(postcode.to_string(), postcode.as_str());
        }
        let postcode = Postcode::read("2601dc").unwrap();
        assert_eq!(postcode.as_str(), "2601 DC");
        assert_eq!(postcode.digits(), "2601");
        assert_eq!(postcode.letters(), "DC");
    }

    #[test]
    fn a_wrong_form_and_what_is_never_given_out_are_refused() {
        for (text, kind) in [
            ("", Kind::Empty),
            ("2601 D", Kind::Length),
            ("26012 DC", Kind::Length),
            ("2601 DCX", Kind::Length),
            ("DC 2601", Kind::Form),
            ("26O1 DC", Kind::Form),
            ("2601 D1", Kind::Form),
            ("0601 DC", Kind::Unissued),
            ("2611 SS", Kind::Unissued),
            ("2611 SA", Kind::Unissued),
            ("2611 sd", Kind::Unissued),
            ("2601 DÇ", Kind::Character),
            ("NL-2601 DC", Kind::Length),
        ] {
            assert_eq!(Postcode::read(text).unwrap_err().reason(), kind, "{text}");
        }
        assert!(Postcode::read("2611 SB").is_ok());
        assert!(Postcode::read("2611 AS").is_ok());
    }
}
