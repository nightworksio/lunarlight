//! Google's status list of the keys that attest Android keys: the
//! certificates it no longer vouches for.
//!
//! Google publishes the list at
//! `https://android.googleapis.com/attestation/status` as JSON, an object
//! whose `entries` name each certificate by its serial number in
//! lower-case hexadecimal, with no leading zeros, as Java's
//! `BigInteger.toString(16)` writes it, each with its `status` and
//! `reason`. A certificate it names, revoked or suspended, vouches for
//! nothing: its key leaked, or the phones it was given to are not what
//! they say. The list is the caller's to fetch, as often as it likes, and
//! to hand to the relying party as it hands the roots; nothing here
//! fetches it.
//!
//! A serial number is read case-blind and with any leading zeros, so a list
//! written otherwise names the same certificates. Members of the list and
//! of an entry that are not read here are passed over, so a list Google
//! adds to is read as it was.

use std::collections::BTreeSet;
use std::fmt;
use std::fmt::Write as _;

use lunarlight_crypto::x509::Certificate;
use serde_json::Value;

use crate::error::{Error, Kind};
use crate::party::MOST_CONFIGURATION_BYTES;

/// The certificates Google's status list names, by their serial numbers.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct StatusList {
    serials: BTreeSet<String>,
}

impl StatusList {
    /// The list `json` holds, as Google writes it, within
    /// [`MOST_CONFIGURATION_BYTES`].
    ///
    /// # Errors
    ///
    /// [`Kind::StatusList`] where `json` is longer, is not an object whose
    /// `entries` is an object of objects, or names an entry by what is no
    /// serial number in hexadecimal.
    pub fn read(json: &[u8]) -> Result<Self, Error> {
        if json.len() > MOST_CONFIGURATION_BYTES {
            return Err(Kind::StatusList.into());
        }
        let value: Value =
            serde_json::from_slice(json).map_err(|_| Error::new(Kind::StatusList))?;
        Self::of(&value)
    }

    /// The list `value` is, as [`StatusList::read`] reads it.
    pub(crate) fn of(value: &Value) -> Result<Self, Error> {
        let entries = value
            .get("entries")
            .and_then(Value::as_object)
            .ok_or(Kind::StatusList)?;
        let mut serials = BTreeSet::new();
        for (serial, entry) in entries {
            if !entry.is_object() {
                return Err(Kind::StatusList.into());
            }
            serials.insert(written(serial).ok_or(Kind::StatusList)?);
        }
        Ok(Self { serials })
    }

    /// Whether it names `certificate`, which then vouches for nothing.
    #[must_use]
    pub fn revokes(&self, certificate: &Certificate) -> bool {
        let mut serial = String::new();
        if certificate.negative_serial() {
            serial.push('-');
        }
        for byte in certificate.serial() {
            // Writing to a `String` does not fail.
            let _ = write!(serial, "{byte:02x}");
        }
        written(&serial).is_some_and(|serial| self.serials.contains(&serial))
    }

    /// How many certificates it names.
    #[must_use]
    pub fn len(&self) -> usize {
        self.serials.len()
    }

    /// Whether it names none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.serials.is_empty()
    }
}

/// Shows how many certificates it names: a list of thousands of serial
/// numbers says nothing to a reader of a log.
impl fmt::Debug for StatusList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StatusList")
            .field("serials", &self.serials.len())
            .finish()
    }
}

/// The serial number `text` writes, a `-` and hexadecimal digits or the
/// digits alone, as the list writes it: in lower case, with no leading
/// zeros. Nothing where it is no such number.
fn written(text: &str) -> Option<String> {
    let (sign, digits) = text
        .strip_prefix('-')
        .map_or(("", text), |rest| ("-", rest));
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let digits = digits.trim_start_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    Some(format!("{sign}{}", digits.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests;
