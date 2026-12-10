//! The sums a value's characters hold to, which a number in prose rarely does.

/// The length of an IBAN in each country that has one, by the country's code
/// of ISO 3166-1: SWIFT's IBAN Registry, release 101. SWIFT keeps the registry
/// for ISO 13616, and a code it does not list has no IBAN.
///
/// The length is what keeps an IBAN from being read out of a longer run: a run
/// whose first characters are an IBAN of its country and which goes on is no
/// IBAN, and one of a country without IBANs is none at all.
pub(crate) const IBAN_LENGTHS: [(&str, usize); 89] = [
    ("AD", 24),
    ("AE", 23),
    ("AL", 28),
    ("AT", 20),
    ("AZ", 28),
    ("BA", 20),
    ("BE", 16),
    ("BG", 22),
    ("BH", 22),
    ("BI", 27),
    ("BR", 29),
    ("BY", 28),
    ("CH", 21),
    ("CR", 22),
    ("CY", 28),
    ("CZ", 24),
    ("DE", 22),
    ("DJ", 27),
    ("DK", 18),
    ("DO", 28),
    ("EE", 20),
    ("EG", 29),
    ("ES", 24),
    ("FI", 18),
    ("FK", 18),
    ("FO", 18),
    ("FR", 27),
    ("GB", 22),
    ("GE", 22),
    ("GI", 23),
    ("GL", 18),
    ("GR", 27),
    ("GT", 28),
    ("HN", 28),
    ("HR", 21),
    ("HU", 28),
    ("IE", 22),
    ("IL", 23),
    ("IQ", 23),
    ("IS", 26),
    ("IT", 27),
    ("JO", 30),
    ("KW", 30),
    ("KZ", 20),
    ("LB", 28),
    ("LC", 32),
    ("LI", 21),
    ("LT", 20),
    ("LU", 20),
    ("LV", 21),
    ("LY", 25),
    ("MC", 27),
    ("MD", 24),
    ("ME", 22),
    ("MK", 19),
    ("MN", 20),
    ("MR", 27),
    ("MT", 31),
    ("MU", 30),
    ("NI", 28),
    ("NL", 18),
    ("NO", 15),
    ("OM", 23),
    ("PK", 24),
    ("PL", 28),
    ("PS", 29),
    ("PT", 25),
    ("QA", 29),
    ("RO", 24),
    ("RS", 22),
    ("RU", 33),
    ("SA", 24),
    ("SC", 31),
    ("SD", 18),
    ("SE", 24),
    ("SI", 19),
    ("SK", 24),
    ("SM", 27),
    ("SO", 23),
    ("ST", 25),
    ("SV", 28),
    ("TL", 23),
    ("TN", 24),
    ("TR", 26),
    ("UA", 29),
    ("VA", 22),
    ("VG", 24),
    ("XK", 20),
    ("YE", 30),
];

/// The weights of the 11-test, from the first digit of a BSN to its last.
/// The last digit's weight is -1, written as 10, which is the same modulo 11
/// and keeps the sum from going below nothing.
const BSN_WEIGHTS: [u32; 9] = [9, 8, 7, 6, 5, 4, 3, 2, 10];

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
    (value.len() == *length && ends && digits.iter().all(u8::is_ascii_digit) && mod_97(&value) == 1)
        .then_some(end)
}

/// What is left of `value` modulo 97, with its first four characters moved
/// to its end and each letter read as the two digits of its place after the
/// digits: `A` is 10.
fn mod_97(value: &[u8]) -> u32 {
    let (front, rest) = value.split_at(value.len().min(4));
    rest.iter().chain(front).fold(0, |left, byte| {
        // Every character here is a digit or a capital, so each is one of 36.
        let digit = char::from(*byte).to_digit(36).unwrap_or_default();
        // What is left is below 97, so neither step comes near the bound.
        let shift = if digit < 10 { 10 } else { 100 };
        left.saturating_mul(shift).saturating_add(digit) % 97
    })
}

/// Nine, where `found` is nine digits that pass the 11-test.
fn bsn(found: &[u8]) -> Option<usize> {
    let digits: Vec<u32> = found
        .iter()
        .map(|byte| char::from(*byte).to_digit(10))
        .collect::<Option<_>>()?;
    let sum = digits
        .iter()
        .zip(BSN_WEIGHTS)
        .fold(0_u32, |sum, (digit, weight)| {
            sum.saturating_add(digit.saturating_mul(weight))
        });
    (digits.len() == BSN_WEIGHTS.len() && sum % 11 == 0 && digits.iter().any(|digit| *digit != 0))
        .then_some(found.len())
}

#[cfg(test)]
mod tests;
