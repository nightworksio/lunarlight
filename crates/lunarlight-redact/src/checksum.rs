//! The sums a value's characters hold to, which a number in prose rarely does.
//!
//! Each sum, and the length of each country's IBAN, is `lunarlight-ident`'s,
//! which reads these identifiers. What is here is how much of a run of text
//! one of them is: an IBAN in capitals, electronically or in groups of four,
//! and a BSN of nine digits on its own.

use lunarlight_ident::{IBAN_LENGTHS, eleven_test, mod_97_10};

/// A sum the characters of a value hold to, asked of what a [`Shape`]'s
/// pattern finds before it is removed.
///
/// A pattern finds a number of the right length; a checksum tells a number
/// that is one from a number that only looks like one. Most of what a log or
/// a letter writes in nine digits is an amount, a count or an order, and about
/// one in eleven of those passes the 11-test; most of what starts with a
/// country's letters and two digits is a code, and one in 97 passes mod 97.
///
/// [`Shape`]: crate::Shape
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Checksum {
    /// An IBAN, by ISO 13616: the length its country's code gives it, its
    /// check digits two digits, and what is left over modulo 97 one, with the
    /// first four characters moved to the end and each letter read as two
    /// digits (`A` is 10, `Z` 35). It is read in capitals, as ISO 13616 writes
    /// one, electronically or in groups of four with a space between them,
    /// and what follows it is a space or nothing: a run that goes on past its
    /// length is a longer code that only starts like an IBAN.
    Iban,
    /// A Dutch citizen service number (BSN), by the 11-test: nine digits,
    /// not all of them zero, the first eight weighed from 9 down to 2 and the
    /// last by -1, whose sum divides by eleven.
    Bsn,
}

// `Checksum::named`, the checksum whose name is the one asked for, and
// `Checksum::nearest`, the one a misspelt name most likely meant.
lunarlight_named::named!(Checksum);

impl Checksum {
    /// Every checksum, in the order of their names.
    pub const ALL: [Self; 2] = [Self::Bsn, Self::Iban];

    /// What it is called in every language: `iban` or `bsn`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Iban => "iban",
            Self::Bsn => "bsn",
        }
    }

    /// Why there is no checksum called `name`, which says the one it most
    /// likely meant where one is near it: the words every binding refuses such
    /// a name in.
    #[must_use]
    pub fn unknown(name: &str) -> String {
        match Self::nearest(name) {
            Some(meant) => format!(
                "there is no checksum {name}; the nearest is {}",
                meant.name()
            ),
            None => format!("there is no checksum {name}"),
        }
    }

    /// How much of `found`, from its start, is a value whose sum holds, or
    /// nothing where none is.
    ///
    /// The value may be shorter than what was found. An IBAN written in
    /// groups of four is found with what follows in more groups, as a pattern
    /// does not know how long the country's IBAN is: `BE68 5390 0754 7034
    /// 2026` is a Belgian IBAN and a year.
    pub(crate) fn kept(self, found: &[u8]) -> Option<usize> {
        match self {
            Self::Iban => iban(found),
            Self::Bsn => bsn(found),
        }
    }
}

/// How long the IBAN at the start of `found` is, written with its spaces, if
/// one is there.
fn iban(found: &[u8]) -> Option<usize> {
    let (_, length) = IBAN_LENGTHS
        .iter()
        .find(|(country, _)| found.starts_with(country.as_bytes()))?;
    // The IBAN's characters, which are 34 at the most.
    let mut value = Vec::with_capacity(*length);
    let mut end = 0;
    let mut spaced = false;
    for (at, byte) in found.iter().enumerate() {
        if value.len() == *length {
            break;
        }
        match byte {
            // A space stands between groups of four, and one at a time. The
            // country's letters are before the first.
            b' ' if !spaced && value.len() % 4 == 0 => spaced = true,
            b'A'..=b'Z' | b'0'..=b'9' => {
                value.push(*byte);
                spaced = false;
            }
            _ => return None,
        }
        end = at.saturating_add(1);
    }
    let digits = value.get(2..4).unwrap_or_default();
    let ends = found.get(end).is_none_or(|byte| *byte == b' ');
    // The country and the check digits moved to the end, as MOD 97-10 reads
    // an IBAN. Check digits that are never given out, `00`, `01` and `99`,
    // pass where `97`, `98` and `02` do, and a value with them is removed as
    // one with those is: what holds to the sum is removed, whether a bank
    // gave it out or not.
    let moved: Vec<u8> = value
        .iter()
        .skip(4)
        .chain(value.iter().take(4))
        .copied()
        .collect();
    (value.len() == *length
        && ends
        && digits.iter().all(u8::is_ascii_digit)
        && mod_97_10(&moved) == Some(1))
    .then_some(end)
}

/// Nine, where `found` is nine digits that pass the 11-test and are not all
/// zeros, which pass the sum and are no one's number.
fn bsn(found: &[u8]) -> Option<usize> {
    (eleven_test(found) && found.iter().any(|digit| *digit != b'0')).then_some(found.len())
}

#[cfg(test)]
mod tests;
