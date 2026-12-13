//! A phone number, read into ITU-T E.164's international form without any
//! country's numbering plan.

use std::fmt;

use crate::text::{MOST_BYTES, SEPARATORS, SPACES};
use crate::{Error, Kind, Scheme};

/// What a person writes between the digits of a phone number, beside a
/// space and [`SEPARATORS`]: `(020) 123 4567`, `030/1234567`.
pub const PHONE_SEPARATORS: [char; 3] = ['(', ')', '/'];

/// The trunk digit written inside an international number, `+31 (0)6 …`:
/// the zero a caller in the country dials before the number, and a caller
/// from outside it does not. Written so, without a space in it.
pub const TRUNK_DIGIT: &str = "(0)";

/// A phone number in ITU-T E.164's international form: `+`, the country's
/// calling code, and the number within the country, `+31612345678`.
///
/// It is read without any country's numbering plan, the tables that say
/// how long a country's numbers are, which of them are mobile, and where
/// its calling code ends. So what it tells is what every number holds to:
/// digits after a `+`, the first of them not a zero, as no calling code
/// starts with one, and from [`LEAST_DIGITS`](Self::LEAST_DIGITS) to
/// E.164's [`MOST_DIGITS`](Self::MOST_DIGITS) of them. It cannot tell a
/// number that is given out from one that is not, nor one of too few
/// digits for its country from one of enough, and it cannot tell `+31 06
/// …`, where a trunk zero was written without its brackets, from a
/// country whose numbers keep their zero, as Italy's do: the zero is kept
/// as written. Where the number came from a country's own form, `06 1234
/// 5678`, the caller says how numbers are dialled there, by a
/// [`Dialling`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Phone {
    text: String,
}

/// How numbers are dialled in the country a number was written in: its
/// calling code, the trunk prefix dialled before a number within it, and
/// the exit prefix dialled before one abroad.
///
/// These are the three things a number written for a person of that
/// country leaves out, and nothing more of its numbering plan is needed
/// to write the number in international form.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Dialling {
    code: u16,
    trunk: String,
    exit: String,
}

/// The longest prefix a [`Dialling`] takes, in digits: Australia's exit
/// prefix, `0011`, is as long as one is.
pub const MOST_PREFIX_DIGITS: usize = 4;

impl Dialling {
    /// Dialling in the country of calling code `code`, from 1 to 999, with
    /// the prefixes ITU-T recommends and most countries dial: a trunk
    /// prefix of `0`, and an exit prefix of `00`.
    #[must_use]
    pub fn new(code: u16) -> Option<Self> {
        (1..=999).contains(&code).then(|| Self {
            code,
            trunk: "0".into(),
            exit: "00".into(),
        })
    }

    /// The same, with the trunk prefix `prefix`: one to four digits, or
    /// nothing for a country that dials none, as Italy and Spain do. A
    /// country whose prefix may be left out, as the `1` of North America,
    /// is read as one without it: which leading digit is a trunk prefix is
    /// what only its numbering plan says.
    #[must_use]
    pub fn trunk(self, prefix: &str) -> Option<Self> {
        (prefix.len() <= MOST_PREFIX_DIGITS && prefix.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| Self {
                trunk: prefix.into(),
                ..self
            })
    }

    /// The same, with the exit prefix `prefix`: one to four digits, as
    /// North America's `011`.
    #[must_use]
    pub fn exit(self, prefix: &str) -> Option<Self> {
        let digits = !prefix.is_empty() && prefix.bytes().all(|byte| byte.is_ascii_digit());
        (digits && prefix.len() <= MOST_PREFIX_DIGITS).then(|| Self {
            exit: prefix.into(),
            ..self
        })
    }

    /// The country's calling code.
    #[must_use]
    pub const fn code(&self) -> u16 {
        self.code
    }

    /// The trunk prefix, empty where the country dials none.
    #[must_use]
    pub fn trunk_prefix(&self) -> &str {
        &self.trunk
    }

    /// The exit prefix.
    #[must_use]
    pub fn exit_prefix(&self) -> &str {
        &self.exit
    }
}

impl Phone {
    /// The fewest digits a number has, its calling code among them: a
    /// number of Niue or Tokelau has four after a code of three.
    pub const LEAST_DIGITS: usize = 7;

    /// The most digits a number has, its calling code among them, as
    /// E.164 bounds them.
    pub const MOST_DIGITS: usize = 15;

    /// The number `text` writes in international form, `+` and its
    /// digits, with any spaces, hyphens, dots, brackets and slashes between
    /// them; a [`TRUNK_DIGIT`] in it is left out.
    ///
    /// # Errors
    ///
    /// Where the text holds anything else, holds no digits, has a `+` that
    /// is not its first, is not in international form, starts its digits
    /// with a zero, or has fewer or more digits than a number has.
    pub fn read(text: &str) -> Result<Self, Error> {
        Self::read_with(text, None)
    }

    /// The number `text` writes, as it is written in the country `plan`
    /// dials in: in international form, after `+` or after the exit
    /// prefix, or as a number within the country, after its trunk prefix
    /// or, where it dials none, as it is.
    ///
    /// A [`TRUNK_DIGIT`] is left out of a number in international form,
    /// and in a number within the country is the zero it is.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read) refuses one, and where a number not in
    /// international form does not start with the trunk prefix.
    pub fn read_in(text: &str, plan: &Dialling) -> Result<Self, Error> {
        Self::read_with(text, Some(plan))
    }

    /// The number `text` writes, as read in `plan`'s country where there is
    /// one.
    fn read_with(text: &str, plan: Option<&Dialling>) -> Result<Self, Error> {
        let refused = |kind| Error::new(Scheme::Phone, kind);
        if text.len() > MOST_BYTES {
            return Err(refused(Kind::TooLong));
        }
        // Each digit, and whether it is a trunk digit in brackets.
        let mut written: Vec<(char, bool)> = Vec::with_capacity(text.len());
        let mut plus = false;
        let mut rest = text;
        while let Some(character) = rest.chars().next() {
            if let Some(after) = rest.strip_prefix(TRUNK_DIGIT) {
                written.push(('0', true));
                rest = after;
                continue;
            }
            rest = rest.get(character.len_utf8()..).unwrap_or_default();
            match character {
                '0'..='9' => written.push((character, false)),
                '+' if !plus && written.is_empty() => plus = true,
                '+' => return Err(refused(Kind::Form)),
                _ if SPACES.contains(&character)
                    || SEPARATORS.contains(&character)
                    || PHONE_SEPARATORS.contains(&character) => {}
                _ => return Err(refused(Kind::Character)),
            }
        }
        if written.is_empty() {
            return Err(refused(Kind::Empty));
        }
        let digits = match plan {
            _ if plus => international(&written),
            None => return Err(refused(Kind::National)),
            Some(plan) => match written.split_at_checked(plan.exit.len()) {
                Some((exit, number)) if plain(exit).eq(plan.exit.chars()) => international(number),
                _ => {
                    let all: String = written.iter().map(|(digit, _)| *digit).collect();
                    let national = all.strip_prefix(plan.trunk.as_str());
                    let national = national.ok_or(refused(Kind::National))?;
                    format!("{}{national}", plan.code)
                }
            },
        };
        if digits.starts_with('0') {
            return Err(refused(Kind::Form));
        }
        if !(Self::LEAST_DIGITS..=Self::MOST_DIGITS).contains(&digits.len()) {
            return Err(refused(Kind::Length));
        }
        Ok(Self {
            text: format!("+{digits}"),
        })
    }

    /// Its international form: `+31612345678`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Its digits without the `+`, `31612345678`: what a service that
    /// matches people by a hash of their number most often hashes.
    #[must_use]
    pub fn digits(&self) -> &str {
        self.text.get(1..).unwrap_or_default()
    }

    /// The digits dialled for it in `plan`'s country: its trunk prefix and
    /// the number within the country where the number is of that country,
    /// `0612345678`, and its exit prefix and every digit where it is of
    /// another, `0032470123456`.
    ///
    /// No calling code is the start of another, so a number is of the
    /// country whose code it starts with, where that code is one ITU-T has
    /// given out.
    #[must_use]
    pub fn dialled_from(&self, plan: &Dialling) -> String {
        let digits = self.digits();
        match digits.strip_prefix(&plan.code.to_string()) {
            Some(national) => format!("{}{national}", plan.trunk),
            None => format!("{}{digits}", plan.exit),
        }
    }
}

/// Its international form.
impl fmt::Display for Phone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// The digits written, but no trunk digit in brackets.
fn plain(written: &[(char, bool)]) -> impl Iterator<Item = char> + '_ {
    written
        .iter()
        .filter(|(_, bracketed)| !bracketed)
        .map(|(digit, _)| *digit)
}

/// The digits of a number in international form: every one written, but a
/// trunk digit in brackets, which a caller from abroad does not dial.
fn international(written: &[(char, bool)]) -> String {
    plain(written).collect()
}

#[cfg(test)]
mod tests;
