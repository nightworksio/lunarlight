//! Standard base64 and hexadecimal, beside base64url: each written in one
//! spelling, and read back as strictly as it is written.
//!
//! A value that is kept, compared or signed as text has to be the same
//! text each time, so every reader here refuses what an encoder would not
//! have written: a missing pad, a space, a line end, a character of another
//! alphabet, and a bit set past the last byte. Hexadecimal is the one
//! exception that is read in either case, since a digest or a fingerprint
//! is handed out in both, and the case of a digit says nothing of the bytes;
//! [`is_lower_hex`] tells the one spelling where a value must have it.
//!
//! Each is `lunarlight-encoding`'s, in the layer below, where every
//! component reads and writes them, handed on beside the keys and the
//! signatures they are the spelling of. Its hexadecimal reads and writes a
//! digit in the same time whatever it is, so reading a key or a signature
//! through [`decode_hex`] before it is compared tells no timer what it
//! holds.

/// Whether every character of `text` is a hexadecimal digit in lower case,
/// as [`encode_hex`] writes them: `lunarlight-bytes`' test, handed on beside
/// the encoders it is the one spelling of.
pub use lunarlight_bytes::is_lower_hex;
pub use lunarlight_encoding::{
    decode_base64, decode_base64_into, decode_hex, encode_base64, encode_hex,
};
