//! A known value in each way a text carries it.
//!
//! A redactor looks for a known value as it is written. A service that echoes
//! it back has often written it again: into a URL, a form, a JSON string or
//! Base64. Each of those is a value of its own to look for, and these are
//! the ones a caller hands to [`Builder::known`](crate::Builder::known)
//! beside the value.

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use lunarlight_secret::Secret;

/// One way a text carries a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Spelling {
    /// As it is.
    Written,
    /// Percent-encoded as RFC 3986 has a URL's query or path carry it: every
    /// byte but a letter, a digit, `-`, `.`, `_` and `~` as `%` and two
    /// upper-case hexadecimal digits.
    Url,
    /// As a form carries it, `application/x-www-form-urlencoded`: a space as
    /// `+`, and every byte but a letter, a digit, `*`, `-`, `.` and `_` as
    /// `%` and two upper-case hexadecimal digits.
    Form,
    /// As a form carries it, but with a space as `%20` and not as `+`, as
    /// some clients write one: every byte but a letter, a digit, `*`, `-`,
    /// `.` and `_` as `%` and two upper-case hexadecimal digits.
    FormSpaced,
    /// Inside a JSON string, without its quotes: `"` and `\` escaped, a
    /// control character as `\n`, `\r`, `\t`, `\b`, `\f` or `\u` and four
    /// lower-case hexadecimal digits, and nothing else escaped.
    Json,
    /// Base64 with `+` and `/`, padded with `=`.
    Base64,
    /// Base64 with `+` and `/`, without padding.
    Base64Unpadded,
    /// Base64 with `-` and `_`, as a URL carries it, padded with `=`.
    Base64Url,
    /// Base64 with `-` and `_`, without padding, as a JWT carries it.
    Base64UrlUnpadded,
}

impl Spelling {
    /// Every spelling, in the order [`spellings`] answers them in.
    pub const ALL: [Self; 9] = [
        Self::Written,
        Self::Url,
        Self::Form,
        Self::FormSpaced,
        Self::Json,
        Self::Base64,
        Self::Base64Unpadded,
        Self::Base64Url,
        Self::Base64UrlUnpadded,
    ];

    /// The spelling's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Written => "written",
            Self::Url => "url",
            Self::Form => "form",
            Self::FormSpaced => "form_spaced",
            Self::Json => "json",
            Self::Base64 => "base64",
            Self::Base64Unpadded => "base64_unpadded",
            Self::Base64Url => "base64url",
            Self::Base64UrlUnpadded => "base64url_unpadded",
        }
    }

    /// `value` in this spelling.
    #[must_use]
    pub fn of(self, value: &str) -> String {
        let bytes = value.as_bytes();
        match self {
            Self::Written => value.to_owned(),
            Self::Url => percent(bytes, |byte| matches!(byte, b'-' | b'.' | b'_' | b'~')),
            Self::Form => form(bytes),
            Self::FormSpaced => percent(bytes, kept_by_a_form),
            Self::Json => json(value),
            Self::Base64 => STANDARD.encode(bytes),
            Self::Base64Unpadded => STANDARD_NO_PAD.encode(bytes),
            Self::Base64Url => URL_SAFE.encode(bytes),
            Self::Base64UrlUnpadded => URL_SAFE_NO_PAD.encode(bytes),
        }
    }
}

/// `secret` in every [`Spelling`], each text once, in the order of
/// [`Spelling::ALL`]. Each carries the secret's name, so a report counts it
/// under the name the secret has.
///
/// A blank secret has no spellings: it is in every text.
#[must_use]
pub fn spellings(secret: &Secret<String>) -> Vec<Secret<String>> {
    spelled(secret, |spelling| vec![spelling])
}

/// The same as [`spellings`], with each spelling also in lower case and in
/// upper case, for a service that writes back what it was sent in a case of
/// its own: a hexadecimal token, or the digits of a percent-encoding. Each
/// spelling is followed by its lower case and then its upper case, and each
/// text is kept the first time it comes.
///
/// The case is changed for the letters `A` to `Z` alone. Which other letters
/// have a case, and what it is, differs between languages and their
/// versions, and the answer must be the same in each.
#[must_use]
pub fn spellings_in_either_case(secret: &Secret<String>) -> Vec<Secret<String>> {
    spelled(secret, |spelling| {
        let lower = spelling.to_ascii_lowercase();
        let upper = spelling.to_ascii_uppercase();
        vec![spelling, lower, upper]
    })
}

/// Every spelling of `secret`, as `cased` writes each, once each.
fn spelled(secret: &Secret<String>, cased: impl Fn(String) -> Vec<String>) -> Vec<Secret<String>> {
    let value = secret.expose();
    if value.trim().is_empty() {
        return Vec::new();
    }
    let mut texts: Vec<String> = Vec::new();
    for text in Spelling::ALL
        .into_iter()
        .flat_map(|spelling| cased(spelling.of(value)))
    {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
    texts
        .into_iter()
        .map(|text| match secret.name() {
            Some(name) => Secret::named(name, text),
            None => Secret::new(text),
        })
        .collect()
}

/// `half` of a byte as the hexadecimal digit a percent-encoding writes,
/// upper case.
fn digit(half: u8) -> char {
    char::from_digit(u32::from(half), 16).map_or('0', |digit| digit.to_ascii_uppercase())
}

/// `bytes` with each but a letter, a digit and those `kept` allows as `%XX`.
fn percent(bytes: &[u8], kept: impl Fn(u8) -> bool) -> String {
    bytes.iter().fold(String::new(), |mut out, &byte| {
        if byte.is_ascii_alphanumeric() || kept(byte) {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.extend([byte >> 4, byte & 0x0F].map(digit));
        }
        out
    })
}

/// Whether a form writes `byte` as it is, beside the letters and the digits.
fn kept_by_a_form(byte: u8) -> bool {
    matches!(byte, b'*' | b'-' | b'.' | b'_')
}

/// `bytes` as a form writes them: a space as `+`.
fn form(bytes: &[u8]) -> String {
    bytes
        .split(|byte| *byte == b' ')
        .map(|part| percent(part, kept_by_a_form))
        .collect::<Vec<_>>()
        .join("+")
}

/// `value` as the inside of a JSON string.
fn json(value: &str) -> String {
    let written = serde_json::Value::from(value).to_string();
    // A JSON string starts and ends with a quote, which is one byte each.
    let inner = written
        .strip_prefix('"')
        .and_then(|written| written.strip_suffix('"'));
    inner.unwrap_or_default().to_owned()
}

#[cfg(test)]
mod tests;
