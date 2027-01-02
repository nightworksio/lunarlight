//! Google's status list of the keys that attest Android keys: the
//! certificates it no longer vouches for.
//!
//! Google publishes the list at
//! `https://android.googleapis.com/attestation/status` as JSON, an object
//! whose `entries` name each certificate by its serial number, each with
//! its `status` and `reason`. A certificate it names, revoked or suspended,
//! vouches for nothing: its key leaked, or the phones it was given to are
//! not what they say. The list is the caller's to fetch, as often as it
//! likes, and to hand to the relying party as it hands the roots; nothing
//! here fetches it.
//!
//! # A serial number in digits alone
//!
//! Google documents each serial number as lower-case hexadecimal with no
//! leading zeros, as Java's `BigInteger.toString(16)` writes it, and one of
//! digits alone as hexadecimal too ("Certificate revocation status list",
//! <https://developer.android.com/privacy-and-security/security-key-attestation#certificate_status>).
//! The list itself leaves room for doubt. Of the 1,827 entries served on
//! 31 December 2026, 997 are digits alone, each of 17 to 20 digits and each
//! below 2^64 read in decimal, while every entry with a letter in it has 30
//! digits or more. Hexadecimal numbers of 17 to 20 digits would nearly all
//! hold a letter, so these were drawn as decimal numbers of 64 bits, and
//! the entry alone does not say which way its certificate writes one.
//!
//! So an entry of digits alone names the certificate of either reading. A
//! revoked key taken for a good one is the worse fault of the two, and the
//! other hardly happens: a serial number of 64 random bits is one of a
//! thousand such entries by chance once in some 10^16 certificates, and a
//! longer one never is. An authority that numbers its certificates from one
//! up, as Google's does not, would meet it where an entry is as short.
//!
//! A serial number is read case-blind and with any leading zeros, so a list
//! written otherwise names the same certificates. Members of the list and
//! of an entry that are not read here are passed over, so a list Google
//! adds to is read as it was.

use std::collections::BTreeSet;
use std::fmt;

use lunarlight_crypto::x509::Certificate;
use lunarlight_encoding::encode_hex;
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
        let value: Value = crate::encoding::json(json).ok_or(Kind::StatusList)?;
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

    /// Whether it names `certificate`, which then vouches for nothing: by
    /// its serial number in hexadecimal, or in decimal, as an entry of
    /// digits alone may be either.
    #[must_use]
    pub fn revokes(&self, certificate: &Certificate) -> bool {
        let sign = if certificate.negative_serial() {
            "-"
        } else {
            ""
        };
        let serial = certificate.serial();
        [encode_hex(serial), decimal(serial)]
            .iter()
            .filter_map(|digits| written(&format!("{sign}{digits}")))
            .any(|serial| self.serials.contains(&serial))
    }

    /// How many entries it holds, each of which names a certificate.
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

/// The number the bytes of `magnitude` write, the greatest first, in
/// decimal.
fn decimal(magnitude: &[u8]) -> String {
    // Its digits, the least first. Each stays below 10 and each carry below
    // 256, so no sum comes near the bound of its type.
    let mut digits = vec![0_u32];
    for byte in magnitude {
        let mut carry = u32::from(*byte);
        for digit in &mut digits {
            carry = digit.saturating_mul(256).saturating_add(carry);
            *digit = carry % 10;
            carry /= 10;
        }
        while carry > 0 {
            digits.push(carry % 10);
            carry /= 10;
        }
    }
    digits
        .iter()
        .rev()
        .filter_map(|digit| char::from_digit(*digit, 10))
        .collect()
}

#[cfg(test)]
mod tests;
