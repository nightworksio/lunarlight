//! Layer 0, base: bytes written as text and read back, in base64, in
//! hexadecimal and in percent-encoding, each in one place.
//!
//! A key, a signature, a digest, a body and a part of a URL are each bytes
//! that travel as text. Every component that writes or reads one does it
//! through here, so a spelling is written one way wherever it is written,
//! and a reader is as strict in one component as in the next.
//!
//! A value that is kept, compared or signed as text has to be the same
//! text each time. So each strict reader refuses what its encoder would
//! not have written, and each is a function with a name that says which
//! spelling it reads: there is no setting to hand over, and so none to
//! hand over wrongly.
//!
//! ```rust
//! use lunarlight_encoding::{decode_base64, decode_hex, encode_base64url, encode_hex};
//!
//! assert_eq!(encode_hex(b"foo"), "666f6f");
//! assert_eq!(decode_hex("666F6f").as_deref(), Some(&b"foo"[..]));
//! assert_eq!(encode_base64url(&[0xfb, 0xff]), "-_8");
//! assert_eq!(decode_base64("Zm9v").as_deref(), Some(&b"foo"[..]));
//! // One spelling: a missing pad is another text, and is refused.
//! assert_eq!(decode_base64("Zg"), None);
//! ```
//!
//! - Base64 (RFC 4648) in four spellings, each written by one function and
//!   read back by its twin alone: [`encode_base64`] and [`decode_base64`],
//!   the standard alphabet with its padding; [`encode_base64_unpadded`] and
//!   [`decode_base64_unpadded`], without it; [`encode_base64url`] and
//!   [`decode_base64url`], the URL-safe alphabet without padding;
//!   [`encode_base64url_padded`] and [`decode_base64url_padded`], with it.
//! - [`encode_base64_bcrypt`] and [`decode_base64_bcrypt`], the alphabet of
//!   bcrypt's own a bcrypt hash is written in, without padding.
//! - [`decode_base64_into`] and [`decode_base64url_into`], the same
//!   readers writing into the caller's buffer, and [`encode_base64_onto`],
//!   the writer writing after a text: for a secret kept in room that is
//!   wiped, and a body written in lines. [`encoded_base64_length`] and
//!   [`decoded_base64_room`] count the room first.
//! - [`decode_base64_lenient`], the one reader that takes more than its
//!   encoder writes: padding whole, in part or missing, and bits set past
//!   the last byte, in the standard alphabet, and nothing else.
//! - Hexadecimal: [`encode_hex`] in lower case and [`encode_hex_upper`] in
//!   upper; [`decode_hex`], read in either case; [`decode_hex_lower`] and
//!   [`decode_hex_lower_into`], read in lower case alone. Each reads and
//!   writes a digit in the same time whatever it is, so a key or a
//!   signature read before it is compared tells no timer what it holds.
//!   [`hex_digit`] is one digit's value, for a reader of escapes, and
//!   makes no such promise.
//! - [`percent`]-encoding over bytes: [`percent::encode`] keeps the bytes
//!   a [`percent::Kept`] set names and escapes every other,
//!   [`percent::form`] writes a form's value, and [`percent::decode`]
//!   reads an escape as its byte and anything else as itself.
//!   [`percent::write_escape`] and [`percent::unescape`] are the one
//!   escape, for a rule of what to escape that is a caller's own.
//!
//! Base64 is read and written in time that may depend on the bytes: a
//! caller that must not tell a timer what a text holds compares what it
//! reads in constant time. Nothing here allocates more than the text or
//! the bytes it answers with. It names nothing. The answers are in
//! `vectors/encoding/`, for every implementation that reads them.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod base64;
mod hex;
pub mod percent;

pub use base64::{
    decode_base64, decode_base64_bcrypt, decode_base64_into, decode_base64_lenient,
    decode_base64_unpadded, decode_base64url, decode_base64url_into, decode_base64url_padded,
    decoded_base64_room, encode_base64, encode_base64_bcrypt, encode_base64_onto,
    encode_base64_unpadded, encode_base64url, encode_base64url_padded, encoded_base64_length,
};
pub use hex::{
    decode_hex, decode_hex_lower, decode_hex_lower_into, encode_hex, encode_hex_upper, hex_digit,
};

#[cfg(test)]
mod tables;
