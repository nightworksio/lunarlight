//! Whether a text is the name of a secret, and plainly no secret itself.
//!
//! A configuration says where a secret lives by its name: `SERVER_TOKEN`,
//! `S3_KEY`. A redactor leaves such a name under a key the caller declares
//! with [`Builder::references`](crate::Builder::references), and in a marker
//! that names a secret, `[REDACTED:SERVER_TOKEN]`. A program that keeps
//! secrets by name holds its own names to the same form, so that each one
//! it writes is one a redactor leaves, and none is a value that a redactor
//! would have to take.
//!
//! The form is one no random value takes: words of capitals, each with
//! digits after it or none, or of digits alone, joined by `_` and beginning
//! with a capital. A value of small letters, of capitals and small letters,
//! of a digit before a capital, or of a word longer than [`MOST_WORD_BYTES`],
//! reads as a random one, and is none.

/// The longest name a reference is, in bytes: as long as the longest name a
/// marker shows, so that every reference can be written as
/// `[REDACTED:NAME]`.
pub const MOST_BYTES: usize = 64;

/// The longest word of a reference's name, in bytes. A value written in
/// capitals alone is a Base32 secret, and the shortest that is kept for one,
/// 80 bits, is 16 of them, so no such value is one word of a name.
pub const MOST_WORD_BYTES: usize = 15;

/// Whether `name` is plainly the name of a secret and no secret: words of
/// capitals, each with digits after it or none, or of digits alone, joined
/// by `_`, beginning with a capital: `SERVER_TOKEN`, `S3_KEY`,
/// `DISCORD_2_WEBHOOK`. Each word is at most [`MOST_WORD_BYTES`] bytes long and
/// the name at most [`MOST_BYTES`].
///
/// ```
/// use lunarlight_redact::reference::is_reference;
///
/// assert!(is_reference("SERVER_TOKEN"));
/// assert!(is_reference(b"DISCORD_2_WEBHOOK"));
/// // Small letters, a digit before a capital, and a Base32 seed.
/// assert!(!is_reference("server_token"));
/// assert!(!is_reference("2FA_KEY"));
/// assert!(!is_reference("JBSWY3DPEHPK3PXP"));
/// ```
pub fn is_reference(name: impl AsRef<[u8]>) -> bool {
    let name = name.as_ref();
    name.len() <= MOST_BYTES
        && name.first().is_some_and(u8::is_ascii_uppercase)
        && name.split(|byte| *byte == b'_').all(is_word)
}

/// Whether `word` is one word of a reference's name.
fn is_word(word: &[u8]) -> bool {
    let letters = word
        .iter()
        .position(|byte| !byte.is_ascii_uppercase())
        .unwrap_or(word.len());
    (1..=MOST_WORD_BYTES).contains(&word.len())
        && word
            .get(letters..)
            .is_some_and(|digits| digits.iter().all(u8::is_ascii_digit))
}

#[cfg(test)]
mod tests;
