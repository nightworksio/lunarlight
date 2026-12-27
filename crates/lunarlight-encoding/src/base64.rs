//! Base64 (RFC 4648), in each spelling a value is written in: the standard
//! alphabet and the URL-safe one, each with its padding and without. And
//! bcrypt's, which counts the same groups of six bits in an alphabet of its
//! own.
//!
//! A value that is kept, compared or signed as text has to be the same
//! text each time, so every reader here but one refuses what its encoder
//! would not have written: a pad that is missing or one too many, a space,
//! a line end, a character of another alphabet, and a bit set past the last
//! byte. The one that does not, [`decode_base64_lenient`], is for a text
//! whose writer is not held to one spelling, and says exactly what it
//! takes beside.
//!
//! No reader here promises how long it takes: a caller that must not tell a
//! timer what a text holds compares the bytes it reads in constant time,
//! and reads a key written in hexadecimal through this crate's hexadecimal
//! readers, which do.

use base64::Engine;
use base64::alphabet;
use base64::engine::general_purpose::{
    NO_PAD, STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD,
};
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};

/// The standard alphabet read with its padding or without, and with bits
/// set past the last byte: what [`decode_base64_lenient`] reads through.
const LENIENT: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true),
);

/// The alphabet bcrypt writes in, `./A–Za–z0–9`, without padding: what
/// [`encode_base64_bcrypt`] writes and [`decode_base64_bcrypt`] reads.
const BCRYPT: GeneralPurpose = GeneralPurpose::new(&alphabet::BCRYPT, NO_PAD);

/// `bytes` in standard base64 (RFC 4648, section 4) with its padding: the
/// one spelling [`decode_base64`] reads back, as a PEM body, a certificate
/// carried in a header and most kept secrets are written.
#[must_use]
pub fn encode_base64(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

/// `bytes` in standard base64 with its padding, written after what `onto`
/// holds: what [`encode_base64`] writes, without a text of its own, for a
/// caller that writes a body in lines or into room it wipes.
pub fn encode_base64_onto(bytes: &[u8], onto: &mut String) {
    STANDARD.encode_string(bytes, onto);
}

/// The bytes `text` writes in standard base64, where it writes them as an
/// encoder does: padded to a whole number of groups of four, no character
/// outside the alphabet, no space or line end, and no bit set past the last
/// byte. A value then has one spelling, so none is taken under a second one
/// that a signature or a stored copy does not cover.
#[must_use]
pub fn decode_base64(text: &str) -> Option<Vec<u8>> {
    // The engine requires the padding an encoder writes, and refuses a bit
    // set past the last byte and every character outside its alphabet.
    decoded(&STANDARD, text)
}

/// The bytes `text` writes in standard base64, written at the start of
/// `into`, and how many there are: what [`decode_base64`] reads, read as
/// strictly, without a byte allocated, for a caller that reads a DER block
/// or a key into a buffer of its own.
///
/// Nothing where `text` is not standard base64 as an encoder writes it, or
/// where its bytes do not fit in `into`. A buffer of exactly as many bytes
/// as `text` writes is enough, and one of [`decoded_base64_room`] bytes
/// holds whatever a text of that length writes. Where the answer is
/// nothing, `into` may hold part of the bytes, so it is read only up to the
/// length answered.
///
/// ```
/// let mut der = [0_u8; 3];
/// assert_eq!(lunarlight_encoding::decode_base64_into("Zm9v", &mut der), Some(3));
/// assert_eq!(&der, b"foo");
/// assert_eq!(lunarlight_encoding::decode_base64_into("Zm9vYg==", &mut der), None);
/// ```
#[must_use]
pub fn decode_base64_into(text: &str, into: &mut [u8]) -> Option<usize> {
    decoded_into(&STANDARD, text, into)
}

/// `bytes` in standard base64 without its padding: the one spelling
/// [`decode_base64_unpadded`] reads back, as the PHC string format writes a
/// salt and a hash.
#[must_use]
pub fn encode_base64_unpadded(bytes: &[u8]) -> String {
    STANDARD_NO_PAD.encode(bytes)
}

/// The bytes `text` writes in standard base64 without its padding, where it
/// writes them as an encoder does: no padding, no other character, and no
/// bit set past the last byte.
#[must_use]
pub fn decode_base64_unpadded(text: &str) -> Option<Vec<u8>> {
    // The engine refuses padding, a length no bytes have, and a bit set past
    // the last byte.
    decoded(&STANDARD_NO_PAD, text)
}

/// `bytes` in base64url (RFC 4648, section 5) without padding: the one
/// spelling [`decode_base64url`] reads back, as a JWS, a JWK and Web Push
/// write bytes.
#[must_use]
pub fn encode_base64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// The bytes `text` writes in base64url without padding, where it writes
/// them as an encoder does: no padding, no other character, and no bit set
/// past the last byte. Each value then has one spelling, so a token, a
/// challenge or a credential's id compared as text is compared as its
/// bytes, and none is taken under a second spelling a signature does not
/// cover.
#[must_use]
pub fn decode_base64url(text: &str) -> Option<Vec<u8>> {
    // The engine refuses padding, a length no bytes have, and a bit set past
    // the last byte.
    decoded(&URL_SAFE_NO_PAD, text)
}

/// The bytes `text` writes in base64url without padding, written at the
/// start of `into`, and how many there are: what [`decode_base64url`]
/// reads, read as strictly, without a byte allocated.
///
/// Nothing where `text` is not base64url without padding as an encoder
/// writes it, or where its bytes do not fit in `into`. A buffer of exactly
/// as many bytes as `text` writes is enough. Where the answer is nothing,
/// `into` may hold part of the bytes, so it is read only up to the length
/// answered.
///
/// ```
/// let mut challenge = [0_u8; 2];
/// assert_eq!(lunarlight_encoding::decode_base64url_into("-_8", &mut challenge), Some(2));
/// assert_eq!(challenge, [0xfb, 0xff]);
/// assert_eq!(lunarlight_encoding::decode_base64url_into("-_8=", &mut challenge), None);
/// ```
#[must_use]
pub fn decode_base64url_into(text: &str, into: &mut [u8]) -> Option<usize> {
    decoded_into(&URL_SAFE_NO_PAD, text, into)
}

/// `bytes` in base64url with its padding: the one spelling
/// [`decode_base64url_padded`] reads back, for the writers that keep the
/// `=` in a URL's alphabet.
#[must_use]
pub fn encode_base64url_padded(bytes: &[u8]) -> String {
    URL_SAFE.encode(bytes)
}

/// The bytes `text` writes in base64url with its padding, where it writes
/// them as an encoder does: padded to a whole number of groups of four, no
/// other character, and no bit set past the last byte.
#[must_use]
pub fn decode_base64url_padded(text: &str) -> Option<Vec<u8>> {
    decoded(&URL_SAFE, text)
}

/// `bytes` in bcrypt's own base64, `.` and `/` before the letters and the
/// digits, without padding: the one spelling [`decode_base64_bcrypt`] reads
/// back, as a bcrypt hash writes its salt and its hash.
///
/// ```
/// assert_eq!(lunarlight_encoding::encode_base64_bcrypt(b"foobar"), "Xk7tWkDw");
/// ```
#[must_use]
pub fn encode_base64_bcrypt(bytes: &[u8]) -> String {
    BCRYPT.encode(bytes)
}

/// The bytes `text` writes in bcrypt's own base64, where it writes them as
/// an encoder does: no padding, no other character, and no bit set past the
/// last byte.
#[must_use]
pub fn decode_base64_bcrypt(text: &str) -> Option<Vec<u8>> {
    decoded(&BCRYPT, text)
}

/// The bytes `text` writes in the standard alphabet, read as a reader
/// takes what writers that differ wrote, since the bytes are the same.
///
/// Two things a strict reader refuses are taken, and nothing else:
///
/// - the `=` padding that fills the last group of four may be whole, in
///   part or missing, so `Zg==`, `Zg=` and `Zg` are one byte;
/// - bits set past the last byte are passed over, so `Zh==` reads as
///   `Zg==` does.
///
/// Everything else is refused as [`decode_base64`] refuses it: a character
/// outside the standard alphabet, the URL-safe `-` and `_` among them, a
/// space or a line end, a pad anywhere but at the end of the last group, a
/// pad after a whole group or after one character of a group, and a
/// length no bytes have (one character past a whole group). A caller that
/// takes the URL-safe alphabet or line ends as well maps or removes them
/// first.
///
/// RFC 9651 asks a reader of a structured field's byte sequence to read it
/// so, and a text that is searched for a secret written in base64 is read
/// so, as no writer of it is known.
#[must_use]
pub fn decode_base64_lenient(text: &[u8]) -> Option<Vec<u8>> {
    LENIENT.decode(text).ok()
}

/// How many characters `bytes` bytes are written in as base64 with its
/// padding, or nothing where that is more than a length can count.
#[must_use]
pub fn encoded_base64_length(bytes: usize) -> Option<usize> {
    base64::encoded_len(bytes, true)
}

/// A number of bytes that holds whatever a text of `characters` characters
/// writes in base64, in any spelling here: the room
/// [`decode_base64_into`] is handed where the text's own length is all that
/// is known of it. It is at most two bytes more than the text writes.
#[must_use]
pub fn decoded_base64_room(characters: usize) -> usize {
    base64::decoded_len_estimate(characters)
}

/// The bytes `text` writes in `engine`'s alphabet, read into a buffer as
/// long as the most the text can write, then cut to what it wrote. Each
/// decoder that allocates reads through [`decoded_into`], so it and the one
/// that writes into the caller's buffer can never read a text two ways.
fn decoded(engine: &impl Engine, text: &str) -> Option<Vec<u8>> {
    let mut bytes = vec![0; base64::decoded_len_estimate(text.len())];
    let written = decoded_into(engine, text, &mut bytes)?;
    bytes.truncate(written);
    Some(bytes)
}

/// The bytes `text` writes in `engine`'s alphabet, written at the start of
/// `into`, and how many: nothing where the text is refused or they do not
/// fit. The engine checks the room it has as it writes each byte, so a
/// buffer of exactly the length is enough.
fn decoded_into(engine: &impl Engine, text: &str, into: &mut [u8]) -> Option<usize> {
    engine.decode_slice(text, into).ok()
}

#[cfg(test)]
mod tests;
