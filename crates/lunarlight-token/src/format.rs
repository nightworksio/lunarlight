//! A token's parts, written and read one way.
//!
//! Every part is URL-safe ASCII, so a token goes into an address as it is,
//! and every part has one spelling, so a token has one hash: a number has
//! no leading zero, and a base64url part has no padding and no bit set
//! past its last byte.

use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use crate::error::Kind;

/// The first part of a token of this form: [`VERSION_PREFIX`] and the version.
pub const VERSION: &str = "llt1";

/// What the first part of a token of any version starts with, before the
/// version's digits: letters no word starts with, so a secret scanner that
/// meets them knows a token is there.
pub const VERSION_PREFIX: &str = "llt";

/// What a token's signature is made over before the token up to its last
/// `.`: a signature made with the same key for another protocol does not
/// pass for a token's.
pub const LABEL: &[u8] = b"lunarlight-token\n";

/// The most bytes a token is read from. The longest a token of this form
/// can be is 440, with an Ed25519 signature and the longest subject.
pub const MOST_TOKEN_BYTES: usize = 512;

/// The most bytes of a key id or a purpose.
pub const MOST_NAME_BYTES: usize = 64;

/// The most bytes of a subject. It travels in an address, so it is kept
/// small: an id, not a record.
pub const MOST_SUBJECT_BYTES: usize = 128;

/// The random bytes of a token's nonce: 128 bits, so no two tokens are
/// alike and the hash kept of one cannot be guessed back.
pub const NONCE_BYTES: usize = 16;

/// The bytes of an HMAC-SHA-256 signature.
pub const HMAC_BYTES: usize = 32;

/// The bytes of an Ed25519 signature.
pub const ED25519_BYTES: usize = 64;

/// The longest a token lasts: 400 days, past the thirteen months a consent
/// is asked again after, and short enough that a token is not a password.
pub const MOST_LIFE: Duration = Duration::from_secs(MOST_LIFE_SECONDS.unsigned_abs());

/// The latest second a token is issued or expires at: the most eleven
/// digits write, in the year 5138, so every language holds it exactly and
/// every sum of it and a leeway stays within a 64-bit integer.
pub const MOST_SECOND: i64 = 99_999_999_999;

/// The digits of [`MOST_SECOND`].
const MOST_DIGITS: usize = 11;

/// [`MOST_LIFE`] in seconds, as the times are written: 400 days of 86 400.
const MOST_LIFE_SECONDS: i64 = 34_560_000;

/// The parts of a token that was read, before anything it says is
/// believed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Parts<'a> {
    /// The id of the key it is signed under.
    pub(crate) key_id: &'a str,
    /// What it is for.
    pub(crate) purpose: &'a str,
    /// When it was issued, in seconds since 1970.
    pub(crate) issued: i64,
    /// When it expires, in seconds since 1970.
    pub(crate) expires: i64,
    /// The caller's subject, where it has one.
    pub(crate) subject: Option<String>,
    /// The token up to its last `.`, which the signature is made over
    /// after [`LABEL`].
    pub(crate) signed: &'a str,
    /// The signature's bytes.
    pub(crate) signature: Vec<u8>,
}

/// The parts of `token`.
///
/// # Errors
///
/// [`Kind::UnknownVersion`] where its first part is [`VERSION_PREFIX`] and digits
/// other than [`VERSION`]'s, and [`Kind::Malformed`] where it is no token of this
/// form.
pub(crate) fn read(token: &str) -> Result<Parts<'_>, Kind> {
    if token.len() > MOST_TOKEN_BYTES {
        return Err(Kind::Malformed);
    }
    let mut parts = token.split('.');
    let version = parts.next().unwrap_or_default();
    if version != VERSION {
        return Err(if versioned(version) {
            Kind::UnknownVersion
        } else {
            Kind::Malformed
        });
    }
    let parts: Vec<&str> = parts.collect();
    let Ok([key_id, purpose, issued, expires, nonce, subject, signature]) =
        <[&str; 7]>::try_from(parts)
    else {
        return Err(Kind::Malformed);
    };
    let (signed, _) = token.rsplit_once('.').ok_or(Kind::Malformed)?;
    if !name(key_id) || !name(purpose) {
        return Err(Kind::Malformed);
    }
    let issued = second(issued).ok_or(Kind::Malformed)?;
    let expires = second(expires).ok_or(Kind::Malformed)?;
    // Both are at most eleven digits, so the difference is far within an
    // `i64`.
    let lasts = expires.saturating_sub(issued);
    if !(1..=MOST_LIFE_SECONDS).contains(&lasts) {
        return Err(Kind::Malformed);
    }
    if decoded(nonce).is_none_or(|nonce| nonce.len() != NONCE_BYTES) {
        return Err(Kind::Malformed);
    }
    let subject = if subject.is_empty() {
        None
    } else {
        let bytes = decoded(subject)
            .filter(|bytes| !bytes.is_empty() && bytes.len() <= MOST_SUBJECT_BYTES)
            .ok_or(Kind::Malformed)?;
        Some(String::from_utf8(bytes).map_err(|_| Kind::Malformed)?)
    };
    let signature = decoded(signature)
        .filter(|signature| !signature.is_empty())
        .ok_or(Kind::Malformed)?;
    Ok(Parts {
        key_id,
        purpose,
        issued,
        expires,
        subject,
        signed,
        signature,
    })
}

/// The token's parts up to its signature, joined as a token writes them:
/// what is signed after [`LABEL`], and what the signature follows.
pub(crate) fn unsigned(
    key_id: &str,
    purpose: &str,
    issued: i64,
    expires: i64,
    nonce: &[u8],
    subject: Option<&str>,
) -> String {
    let subject = subject.map_or_else(String::new, |subject| encoded(subject.as_bytes()));
    format!(
        "{VERSION}.{key_id}.{purpose}.{issued}.{expires}.{}.{subject}",
        encoded(nonce)
    )
}

/// What a token's signature is made over: [`LABEL`], then `unsigned`.
pub(crate) fn signed(unsigned: &str) -> Vec<u8> {
    [LABEL, unsigned.as_bytes()].concat()
}

/// `bytes` in base64url without padding.
pub(crate) fn encoded(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Whether `text` is 1 to [`MOST_NAME_BYTES`] of the ASCII letters, digits,
/// `-` and `_`: a key id or a purpose.
pub(crate) fn name(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MOST_NAME_BYTES
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// Whether `text` is [`VERSION_PREFIX`] and digits, as the first part of a token
/// of any version is written.
fn versioned(text: &str) -> bool {
    text.strip_prefix(VERSION_PREFIX).is_some_and(|digits| {
        !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
    })
}

/// The second `text` writes in decimal, with no sign and no leading zero,
/// where it is at most [`MOST_SECOND`].
fn second(text: &str) -> Option<i64> {
    let digits = !text.is_empty()
        && text.len() <= MOST_DIGITS
        && text.bytes().all(|byte| byte.is_ascii_digit())
        && (text == "0" || !text.starts_with('0'));
    // Eleven digits are within an `i64`, so the parse cannot fail here.
    digits.then(|| text.parse().ok()).flatten()
}

/// The bytes `text` writes in base64url without padding, where it writes
/// them the one way they are written.
fn decoded(text: &str) -> Option<Vec<u8>> {
    // The engine refuses padding, a length no bytes have, and a bit set past
    // the last byte, so each value has the one spelling `encoded` writes.
    URL_SAFE_NO_PAD.decode(text).ok()
}

#[cfg(test)]
mod tests;
