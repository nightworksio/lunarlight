//! Markers drawn from the value they stand for, so that two places that
//! held one secret can be told to be the same without showing it.
//!
//! A drawn marker is an HMAC of the value under a key, cut short. The key
//! is the point. A plain hash of a PIN is found by hashing the ten thousand
//! there are, and a password's by hashing a list of them: whoever read the
//! log would hold the secret. Under a key the reader does not have, no
//! guess can be tried.

use std::ops::Range;

use lunarlight_crypto::{Hash, SharedKey, hmac};
use lunarlight_encoding::encode_hex;
use lunarlight_rand::{Random, RandomError};
use lunarlight_secret::Secret;

use crate::error::RuleError;
use crate::fields::{ONE_WORD, is_one_of};
use crate::scan::{is_space, run};

/// What a drawn marker begins with. No name shown in a marker holds a `~`,
/// so a drawn marker is never read as one that names a secret.
pub(crate) const DRAWN: &str = "[REDACTED:~";

/// How many bytes of the HMAC a marker writes, as twice as many digits.
///
/// Enough that two secrets of one log share a marker by accident about once
/// in four thousand million pairs, and no more, as whoever comes to hold the
/// key learns the less of a value the less of its HMAC there is.
pub(crate) const DRAWN_BYTES: usize = 4;

/// How long a drawn marker is: what it begins with, its digits and `]`.
pub(crate) const DRAWN_LENGTH: usize = DRAWN.len() + 2 * DRAWN_BYTES + 1;

/// What the key markers are drawn with is made for, so that one key an
/// application also signs with never shows a part of a signature.
const PURPOSE: &[u8] = b"lunarlight-redact marker";

/// The key markers are drawn with, for
/// [`Builder::marker_key`](crate::Builder::marker_key).
///
/// Keep it as any secret is kept, and apart from the logs: whoever has both
/// can try guesses against a marker, and finds a short secret. A key
/// [drawn](Self::random) when the process starts tells the places of one
/// process alone; one the caller [gives](Self::new) tells those of every
/// process that has it.
///
/// Its `Debug` shows the name of the secret it was made of and no byte.
#[derive(Debug, Clone)]
pub struct MarkerKey(SharedKey);

impl MarkerKey {
    /// The fewest bytes of a key: as many as the hash under it has, which
    /// is what RFC 2104 asks of an HMAC's key.
    pub const SHORTEST: usize = 32;

    /// The key whose bytes are `key`'s: random ones, not a password, as a
    /// key that can be guessed lets every marker be.
    ///
    /// # Errors
    ///
    /// [`RuleError::MarkerKey`] where it is shorter than
    /// [`SHORTEST`](Self::SHORTEST) bytes.
    pub fn new(key: Secret<Vec<u8>>) -> Result<Self, RuleError> {
        if key.expose().len() < Self::SHORTEST {
            return Err(RuleError::MarkerKey);
        }
        let given = SharedKey::new(key).or(Err(RuleError::MarkerKey))?;
        let made = hmac(&given, Hash::Sha256, PURPOSE);
        SharedKey::new(given.secret().derived(made))
            .map(Self)
            .or(Err(RuleError::MarkerKey))
    }

    /// A key drawn from `random`, for a process that tells its own places
    /// apart and no other's: it is written nowhere, so its markers say
    /// nothing to anybody once the process has ended.
    ///
    /// # Errors
    ///
    /// Where the source has no bytes to give, or gives fewer than it was
    /// asked for.
    pub fn random<R: Random + ?Sized>(random: &R) -> Result<Self, RandomError> {
        let key = random.bytes(Self::SHORTEST)?;
        Self::new(Secret::new(key)).map_err(|_| RandomError::Unavailable {
            detail: "the source gave fewer bytes than it was asked for".to_owned(),
        })
    }

    /// The marker drawn from `value`, without the scheme of a header before
    /// it: a token is one in `Authorization: Bearer` and in a query alike.
    pub(crate) fn marker(&self, value: &[u8]) -> String {
        let tag = hmac(&self.0, Hash::Sha256, bare(value));
        let shown = tag.get(..DRAWN_BYTES).unwrap_or_default();
        format!("{DRAWN}{}]", encode_hex(shown))
    }
}

/// `value` without one of [`ONE_WORD`]'s schemes, and the spaces after it,
/// where it begins with one.
fn bare(value: &[u8]) -> &[u8] {
    let (scheme, after) = value.split_at(run(value, |byte| !is_space(byte)));
    let spaces = run(after, is_space);
    match after.get(spaces..) {
        Some(token) if spaces > 0 && is_one_of(ONE_WORD, scheme) => token,
        _ => value,
    }
}

/// Where the drawn marker that begins at `start` of `text` is, where one
/// does: whoever's key drew it, as a text redacted elsewhere is left too.
pub(crate) fn drawn_at(text: &[u8], start: usize) -> Option<Range<usize>> {
    let marker = start..start.saturating_add(DRAWN_LENGTH);
    let digits = text
        .get(marker.clone())?
        .strip_prefix(DRAWN.as_bytes())?
        .strip_suffix(b"]")?;
    digits
        .iter()
        .all(|digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f'))
        .then_some(marker)
}

#[cfg(test)]
mod tests;
