//! A body's digest as the `Digest` header of RFC 3230 writes it,
//! `SHA-256=` and then base64, which a signature of the draft covers in
//! place of the body. RFC 9530 replaced the header with `Content-Digest`,
//! which [`crate::digest`] writes and checks; senders of the draft's
//! signatures send this one.

use lunarlight_encoding::{decode_base64, encode_base64};

pub use crate::digest::{DigestError, Hash};

/// The header the digest travels in.
pub const DIGEST: &str = "digest";

/// The name RFC 3230 gives `hash`: its key in upper case.
fn name(hash: Hash) -> String {
    hash.key().to_ascii_uppercase()
}

/// The header's value naming `body` by `hash`, such as
/// `SHA-256=RK/0qy18MlBSVnWgjwz6lZEWjP/lF5HF9bvEF8FabDg=`.
#[must_use]
pub fn field(hash: Hash, body: &[u8]) -> String {
    format!("{}={}", name(hash), encode_base64(&hash.digest(body)))
}

/// Whether the `Digest` header `field`, all its lines joined by `, `,
/// names `body`: it holds at most `most` bytes, at least one digest by a
/// [`Hash`](enum@Hash), and every such digest is `body`'s. Digests by other
/// algorithms are passed over. An algorithm's name is read in any case, as
/// RFC 3230 has it.
///
/// # Errors
///
/// Why it does not, as [`DigestError`] says: the first digest that differs is
/// named.
pub fn check(field: &str, body: &[u8], most: usize) -> Result<Hash, DigestError> {
    if field.len() > most {
        return Err(DigestError::TooLong { most });
    }
    let mut checked = None;
    for entry in field.split(',') {
        let (algorithm, written) = entry
            .trim_matches([' ', '\t'])
            .split_once('=')
            .ok_or(DigestError::Malformed)?;
        let Some(hash) = [Hash::Sha256, Hash::Sha512]
            .into_iter()
            .find(|hash| algorithm.eq_ignore_ascii_case(hash.key()))
        else {
            continue;
        };
        let written = decode_base64(written).ok_or(DigestError::Malformed)?;
        if written != hash.digest(body) {
            return Err(DigestError::Mismatch { hash });
        }
        checked = checked.or(Some(hash));
    }
    checked.ok_or(DigestError::Unknown)
}

#[cfg(test)]
mod tests;
