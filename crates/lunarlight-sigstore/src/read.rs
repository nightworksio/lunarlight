//! What a bundle's and a trusted root's JSON write their values as: the
//! JSON form of Protocol Buffers, where bytes are base64, a 64-bit integer
//! is a string, a moment is RFC 3339, and a value that is its type's
//! default is left out.

use jiff::Timestamp;
use lunarlight_crypto::Hash;
use lunarlight_encoding::{decode_base64, decode_base64url_padded};
use lunarlight_json::strict::{self, Mark};
use serde::Deserialize;
use serde::de::DeserializeOwned;

/// `json` read as a `T` within `most` bytes, each key of an object once.
pub(crate) fn json<T: DeserializeOwned>(json: &[u8], most: usize) -> Option<T> {
    let text = std::str::from_utf8(json).ok()?;
    let limits = lunarlight_json::Limits::default().bytes(most);
    strict::unique(text, limits, Mark::Refused).ok()
}

/// The bytes `text` writes in base64, in either alphabet, as DSSE has a
/// verifier take either.
pub(crate) fn bytes(text: &str) -> Option<Vec<u8>> {
    decode_base64(text).or_else(|| decode_base64url_padded(text))
}

/// An integer of 64 bits, as a string or as a number, which a writer may
/// use for either.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub(crate) enum Int {
    /// Written as a number.
    Number(i64),
    /// Written as a string.
    Text(String),
}

impl Int {
    /// The value, where it is not negative: no index, size or time a bundle
    /// holds is. One left out is 0.
    pub(crate) fn of(int: Option<&Self>) -> Option<u64> {
        match int {
            None => Some(0),
            Some(Self::Number(number)) => u64::try_from(*number).ok(),
            Some(Self::Text(text)) => u64::try_from(text.parse::<i64>().ok()?).ok(),
        }
    }
}

/// The hash the name `name` of Protocol Buffers' `HashAlgorithm` names.
pub(crate) fn hash_of(name: &str) -> Option<Hash> {
    match name {
        "SHA2_256" => Some(Hash::Sha256),
        "SHA2_384" => Some(Hash::Sha384),
        "SHA2_512" => Some(Hash::Sha512),
        _ => None,
    }
}

/// The hash `name` names in a log's entry and an in-toto digest set.
pub(crate) fn hash_named(name: &str) -> Option<Hash> {
    match name {
        "sha256" => Some(Hash::Sha256),
        "sha384" => Some(Hash::Sha384),
        "sha512" => Some(Hash::Sha512),
        _ => None,
    }
}

/// When something is trusted: from its start through its end, both
/// included, or without an end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Period {
    start: Timestamp,
    end: Option<Timestamp>,
}

/// A period as JSON writes it.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct WrittenPeriod {
    start: Option<String>,
    end: Option<String>,
}

impl Period {
    /// The period `written` writes, which must say when it starts.
    pub(crate) fn of(written: &WrittenPeriod) -> Option<Self> {
        let start = written.start.as_deref()?.parse().ok()?;
        let end = match written.end.as_deref() {
            None => None,
            Some(end) => Some(end.parse().ok()?),
        };
        Some(Self { start, end })
    }

    /// Whether `at` is in it.
    pub(crate) fn holds(&self, at: Timestamp) -> bool {
        self.start <= at && self.end.is_none_or(|end| at <= end)
    }
}

#[cfg(test)]
mod tests;
