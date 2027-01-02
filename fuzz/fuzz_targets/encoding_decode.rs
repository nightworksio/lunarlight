//! `lunarlight_encoding` reads any text in each of its spellings without
//! stopping the process, and no text two ways.
//!
//! A reader of one spelling takes what its encoder writes and nothing else,
//! so what it reads is written back as the text. The reader that writes into
//! the caller's buffer reads what the one that allocates does, and the
//! lenient one reads what every strict reader of its alphabet does. What is
//! percent-encoded is read back as the bytes it was, whatever they are.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_encoding::percent::{self, Kept};
use lunarlight_encoding::{
    decode_base64, decode_base64_bcrypt, decode_base64_into, decode_base64_lenient,
    decode_base64_unpadded, decode_base64url, decode_base64url_into, decode_base64url_padded,
    decode_hex, decode_hex_lower, decode_hex_lower_into, decoded_base64_room, encode_base64,
    encode_base64_bcrypt, encode_base64_unpadded, encode_base64url, encode_base64url_padded,
    encode_hex,
};

fuzz_target!(|data: &[u8]| {
    for kept in [Kept::UNRESERVED, Kept::FORM] {
        assert_eq!(percent::decode(&percent::encode(data, kept)), data);
    }
    assert!(percent::decode(data).len() <= data.len());
    let lenient = decode_base64_lenient(data);
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let spellings: [(Option<Vec<u8>>, fn(&[u8]) -> String); 6] = [
        (decode_base64(text), encode_base64),
        (decode_base64_unpadded(text), encode_base64_unpadded),
        (decode_base64url(text), encode_base64url),
        (decode_base64url_padded(text), encode_base64url_padded),
        (decode_base64_bcrypt(text), encode_base64_bcrypt),
        (decode_hex_lower(text), encode_hex),
    ];
    for (read, written) in spellings {
        if let Some(bytes) = read {
            assert_eq!(written(&bytes), text);
        }
    }
    for read in [decode_base64(text), decode_base64_unpadded(text)] {
        assert!(read.is_none() || read == lenient);
    }
    if let Some(bytes) = decode_hex(text) {
        assert_eq!(encode_hex(&bytes), text.to_ascii_lowercase());
    }
    let mut into = vec![0; decoded_base64_room(text.len())];
    let length = decode_base64_into(text, &mut into);
    assert_eq!(
        length.map(|length| into[..length].to_vec()),
        decode_base64(text)
    );
    let length = decode_base64url_into(text, &mut into);
    assert_eq!(
        length.map(|length| into[..length].to_vec()),
        decode_base64url(text)
    );
    let length = decode_hex_lower_into(text, &mut into);
    assert_eq!(
        length.map(|length| into[..length].to_vec()),
        decode_hex_lower(text)
    );
});
