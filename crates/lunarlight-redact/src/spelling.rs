//! A known value in each way a text carries it that a redactor does not
//! read by itself.
//!
//! A redactor looks for a known value as it is written, and in each line as
//! it reads with its escapes decoded: as a URL, a form and a JSON string
//! write it, whichever bytes an encoder escaped and in whichever case it
//! wrote the digits. A value in Base64 is no escape of it but another text,
//! one for each alphabet and padding. These are the ones a caller hands to
//! [`Builder::known`](crate::Builder::known) beside the value.

use lunarlight_encoding::percent::{self, Kept};
use lunarlight_encoding::{
    encode_base64, encode_base64_unpadded, encode_base64url, encode_base64url_padded,
};
use lunarlight_secret::Secret;

/// One way a text carries a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Spelling {
    /// As it is.
    Written,
    /// Base64 with `+` and `/`, padded with `=`.
    Base64,
    /// Base64 with `+` and `/`, without padding.
    Base64Unpadded,
    /// Base64 with `-` and `_`, as a URL carries it, padded with `=`.
    Base64Url,
    /// Base64 with `-` and `_`, without padding, as a JWT carries it.
    Base64UrlUnpadded,
}

// `Spelling::named`, the spelling whose name is the one asked for.
lunarlight_named::named!(Spelling);

impl Spelling {
    /// Every spelling, in the order [`spellings`] answers them in.
    pub const ALL: [Self; 5] = [
        Self::Written,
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
            Self::Base64 => encode_base64(bytes),
            Self::Base64Unpadded => encode_base64_unpadded(bytes),
            Self::Base64Url => encode_base64url_padded(bytes),
            Self::Base64UrlUnpadded => encode_base64url(bytes),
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
/// its own, as a hexadecimal token may be. Each spelling is followed by its
/// lower case and then its upper case, and each text is kept the first time
/// it comes.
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
    texts.into_iter().map(|text| secret.derived(text)).collect()
}

#[cfg(test)]
mod tests;
