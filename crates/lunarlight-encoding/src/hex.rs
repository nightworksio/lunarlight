//! Hexadecimal (RFC 4648, section 8): two digits to a byte, written in one
//! case and read back as strictly as it is written.
//!
//! Every function here that takes bytes or a text of them reads and writes
//! each digit with no branch and no table that depends on what the digit
//! is, so writing a key, or reading a key or a signature before it is
//! compared, tells no timer what it holds. What a timer can learn is the
//! length, and whether the text was read at all. [`hex_digit`] alone makes
//! no such promise, and says so.

/// `bytes` as hexadecimal digits in lower case, two to a byte, as a digest
/// is written. Each digit is written in the same time whatever it is.
#[must_use]
pub fn encode_hex(bytes: &[u8]) -> String {
    base16ct::lower::encode_string(bytes)
}

/// `bytes` as hexadecimal digits in upper case, two to a byte. Each digit
/// is written in the same time whatever it is.
#[must_use]
pub fn encode_hex_upper(bytes: &[u8]) -> String {
    base16ct::upper::encode_string(bytes)
}

/// The bytes `text` writes as hexadecimal digits, two to a byte, in either
/// case: an even number of digits and nothing else, no `0x`, no space and no
/// separator. Its digits are read in the same time whatever they are, so
/// reading a key or a signature before it is compared tells no timer what it
/// holds.
///
/// Read in either case since a digest or a fingerprint is handed out in
/// both, and the case of a digit says nothing of the bytes;
/// [`decode_hex_lower`] reads the one spelling where a value must have it.
#[must_use]
pub fn decode_hex(text: &str) -> Option<Vec<u8>> {
    base16ct::mixed::decode_vec(text).ok()
}

/// The bytes `text` writes as hexadecimal digits in lower case, two to a
/// byte, as [`encode_hex`] writes them: an even number of digits and
/// nothing else, and none in upper case, so a value that is kept or
/// compared as text has one spelling. Its digits are read in the same time
/// whatever they are.
#[must_use]
pub fn decode_hex_lower(text: &str) -> Option<Vec<u8>> {
    base16ct::lower::decode_vec(text).ok()
}

/// The bytes `text` writes as hexadecimal digits in lower case, written at
/// the start of `into`, and how many there are: what [`decode_hex_lower`]
/// reads, read as strictly and in the same time whatever the digits are,
/// without a byte allocated, for a digest or an id of a known length.
///
/// Nothing where `text` is not an even number of lower-case digits alone,
/// or where its bytes do not fit in `into`. A text that writes fewer bytes
/// than `into` holds is read, so a caller that wants a length holds the
/// answer to it. Where the answer is nothing, `into` may hold part of the
/// bytes.
///
/// ```
/// let mut id = [0_u8; 2];
/// assert_eq!(lunarlight_encoding::decode_hex_lower_into("00ff", &mut id), Some(2));
/// assert_eq!(id, [0x00, 0xff]);
/// assert_eq!(lunarlight_encoding::decode_hex_lower_into("00FF", &mut id), None);
/// assert_eq!(lunarlight_encoding::decode_hex_lower_into("00ff00", &mut id), None);
/// ```
#[must_use]
pub fn decode_hex_lower_into(text: &str, into: &mut [u8]) -> Option<usize> {
    base16ct::lower::decode(text, into).ok().map(<[u8]>::len)
}

/// The value of the hexadecimal digit `digit`, in either case, or nothing
/// where it is no digit: for a reader that takes one digit at a time, as
/// one of an escape or of a number does.
///
/// It branches on the digit, so it is not for a digit of a secret: a key
/// or a signature is read whole, through [`decode_hex`].
#[must_use]
pub const fn hex_digit(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => digit.checked_sub(b'0'),
        b'a'..=b'f' => digit.checked_sub(b'a' - 10),
        b'A'..=b'F' => digit.checked_sub(b'A' - 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
