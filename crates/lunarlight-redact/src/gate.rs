//! The gate a text passes before anyone is handed it, and the proof that it
//! did.
//!
//! A redactor removes what it knows, and what it does not know stays. So a
//! text that must not hold a secret is checked once more, for the secrets
//! the caller holds, before it is written. The gate shares no code with the
//! [`Redactor`]: a fault in what removes a secret must not also hide it. And
//! it reads a text in every way a secret may have been written into it.

use std::fmt;

use aho_corasick::AhoCorasick;
use base64::Engine as _;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use lunarlight_http::percent;
use lunarlight_secret::Secret;
use serde::{Serialize, Serializer};

use crate::error::RuleError;
use crate::redactor::Redactor;
use crate::rules;

/// How often a text is decoded again, and read once more: a secret that is
/// escaped in JSON that is Base64 in JSON is three deep.
pub const MOST_LAYERS: usize = 3;

/// What looks for known secrets.
///
/// It reads a text as it is, and as JSON, a URL, a form, XML and HTML,
/// Base64 in either alphabet and hexadecimal write one, each of them as many
/// as [`MOST_LAYERS`] deep. A secret it was not given, in a place nothing
/// tells of, it does not find: it answers for the secrets it holds.
///
/// Its `Debug` says how many secrets it holds, and none of them.
#[derive(Clone)]
pub struct Gate {
    secrets: AhoCorasick,
    /// How many it holds.
    count: usize,
    /// The length of the shortest, or nothing where there is none.
    shortest: Option<usize>,
}

impl fmt::Debug for Gate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Gate")
            .field("secrets", &self.count)
            .finish_non_exhaustive()
    }
}

impl Gate {
    /// A gate for `secrets`. A blank one is left out: it is in every text.
    ///
    /// # Errors
    ///
    /// [`RuleError::Known`] where they are too many, or too long, to be
    /// looked for at once.
    pub fn new(secrets: &[Secret<String>]) -> Result<Self, RuleError> {
        let values = || {
            secrets
                .iter()
                .map(Secret::expose)
                .filter(|value| !value.trim().is_empty())
                .map(String::as_bytes)
        };
        Ok(Self {
            secrets: rules::exact(&values().collect::<Vec<_>>())?,
            count: values().count(),
            shortest: values().map(<[u8]>::len).min(),
        })
    }

    /// Whether `text` holds a secret, however it is written in it.
    #[must_use]
    pub fn finds(&self, text: &[u8]) -> bool {
        self.shortest
            .is_some_and(|shortest| self.within(text, shortest, MOST_LAYERS))
    }

    fn within(&self, text: &[u8], shortest: usize, depth: usize) -> bool {
        self.secrets.is_match(text)
            || (depth > 0
                && readings(text, shortest)
                    .iter()
                    .any(|reading| self.within(reading, shortest, depth.saturating_sub(1))))
    }

    /// `text`, as checked: the proof that the gate found no secret in it.
    ///
    /// # Errors
    ///
    /// [`Leak`] where it holds one, which says nothing of which or where.
    pub fn check(&self, text: &str) -> Result<Checked, Leak> {
        if self.finds(text.as_bytes()) {
            Err(Leak)
        } else {
            Ok(Checked(text.to_owned()))
        }
    }

    /// `text` as `redactor` writes it, and then checked: what a caller that
    /// writes a text where others read it does.
    ///
    /// # Errors
    ///
    /// [`Leak`] where the redactor left a secret in it.
    pub fn redacted(&self, redactor: &Redactor, text: &str) -> Result<Checked, Leak> {
        self.check(&redactor.text(text))
    }
}

/// A text the [`Gate`] found no secret in.
///
/// It has no `From`, no `Default` and no `Deserialize`: the one way to one is
/// through a gate, so a type that holds its texts as `Checked` holds nothing
/// that was not checked. It serialises as the text.
///
/// ```compile_fail
/// let checked = lunarlight_redact::Checked(String::from("anything"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Checked(String);

impl Checked {
    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The text, owned.
    #[must_use]
    pub fn into_string(self) -> String {
        self.0
    }
}

impl AsRef<str> for Checked {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Checked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for Checked {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

/// Why a text is not [`Checked`]: the gate found a secret in it.
///
/// It says neither which nor where, so that passing it on tells nobody what
/// the secret is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Leak;

impl Leak {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        "leak"
    }
}

impl fmt::Display for Leak {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the text holds a known secret")
    }
}

impl std::error::Error for Leak {}

/// `text` read in each way a secret may be written in it, where that is
/// another text. A secret is at least `shortest` long.
fn readings(text: &[u8], shortest: usize) -> Vec<Vec<u8>> {
    let spaced = text
        .iter()
        .map(|byte| if *byte == b'+' { b' ' } else { *byte });
    let mut readings = vec![
        decoded(text, escape),
        percent::decode(text),
        decoded(text, entity),
        spaced.collect(),
    ];
    readings.retain(|reading| reading != text);
    readings.extend((0..4).map(|skip| from_base64(text, shortest, skip)));
    readings.extend((0..2).map(|skip| from_hex(text, shortest, skip)));
    readings.retain(|reading| !reading.is_empty());
    readings
}

/// What an escape says, and what is after it.
type Escaped<'t> = Option<(Vec<u8>, &'t [u8])>;

/// `text` with what `one` reads in place of each escape it starts with.
fn decoded(mut text: &[u8], one: fn(&[u8]) -> Escaped<'_>) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    while let Some((first, after)) = text.split_first() {
        if let Some((said, after)) = one(text) {
            out.extend(said);
            text = after;
        } else {
            out.push(*first);
            text = after;
        }
    }
    out
}

/// The number `digits` write in hexadecimal, in either case; nothing where
/// one is no hexadecimal digit. Every escape the crate reads that names a
/// byte or a character by its number is read here.
pub(crate) fn hex(digits: &[u8]) -> Option<u32> {
    digits.iter().try_fold(0_u32, |number, digit| {
        Some(
            number
                .saturating_mul(16)
                .saturating_add(char::from(*digit).to_digit(16)?),
        )
    })
}

fn character(code: u32) -> Option<Vec<u8>> {
    Some(char::from_u32(code)?.to_string().into_bytes())
}

/// `\/` and `/`, as JSON writes a character.
fn escape(text: &[u8]) -> Escaped<'_> {
    match text {
        [b'\\', b'u', a, b, c, d, after @ ..] => Some((character(hex(&[*a, *b, *c, *d])?)?, after)),
        [b'\\', sign, after @ ..] => {
            let said = match sign {
                b'n' => b'\n',
                b'r' => b'\r',
                b't' => b'\t',
                _ => *sign,
            };
            Some((vec![said], after))
        }
        _ => None,
    }
}

/// `&amp;` and `&#x2F;`, as XML and HTML write a character.
fn entity(text: &[u8]) -> Escaped<'_> {
    const LONGEST: usize = 8;
    let written = text.strip_prefix(b"&")?;
    let end = written
        .iter()
        .take(LONGEST)
        .position(|byte| *byte == b';')?;
    let (name, after) = written.split_at(end);
    let said = match std::str::from_utf8(name).ok()? {
        "amp" => "&".into(),
        "lt" => "<".into(),
        "gt" => ">".into(),
        "quot" => "\"".into(),
        "apos" => "'".into(),
        name => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(digits) => hex(digits.as_bytes())?,
                None => number.parse().ok()?,
            };
            character(code)?
        }
    };
    Some((said, after.strip_prefix(b";")?))
}

/// What the runs of Base64 in `text` say, read from the character `skip` of
/// each: a run may start before the secret's own does, as after a `/`, and one
/// of four places is where that begins a byte.
fn from_base64(text: &[u8], shortest: usize, skip: usize) -> Vec<u8> {
    const LENIENT: GeneralPurpose = GeneralPurpose::new(
        &alphabet::STANDARD,
        GeneralPurposeConfig::new()
            .with_decode_allow_trailing_bits(true)
            .with_decode_padding_mode(DecodePaddingMode::Indifferent),
    );
    // A mail breaks its Base64 in lines, and a URL has signs of its own for it.
    let written = text.iter().filter(|byte| !matches!(byte, b'\r' | b'\n'));
    let written: Vec<u8> = written
        .map(|byte| match byte {
            b'-' => b'+',
            b'_' => b'/',
            other => *other,
        })
        .collect();
    written
        .split(|byte| !(byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/')))
        .filter(|run| run.len() >= shortest)
        .filter_map(|run| run.get(skip..))
        .flat_map(|run| {
            // One character is not enough for a byte.
            let whole = run.len().saturating_sub(usize::from(run.len() % 4 == 1));
            let run = run.get(..whole).unwrap_or_default();
            LENIENT.decode(run).unwrap_or_default()
        })
        .collect()
}

/// What the runs of hexadecimal digits in `text` say, read from the digit
/// `skip` of each.
fn from_hex(text: &[u8], shortest: usize, skip: usize) -> Vec<u8> {
    text.split(|byte| !byte.is_ascii_hexdigit())
        .filter(|run| run.len() >= shortest)
        .filter_map(|run| run.get(skip..))
        .flat_map(|run| run.as_chunks::<2>().0)
        .filter_map(|pair| u8::try_from(hex(pair)?).ok())
        .collect()
}

#[cfg(test)]
mod tests;
