//! The shared vectors of `vectors/encoding/`, run through this crate.
//!
//! They hold what bytes are written as in base64, in hexadecimal and in
//! percent-encoding, and what a text in each is read as, or that it is
//! refused.
//!
//! # The shape
//!
//! A case's kind is the two directories its path begins with. Below
//! `base64/encode/` and `base64/decode/`, a spelling other than standard
//! base64 with padding or base64url without it is in a directory of its
//! own, `bcrypt/`, `unpadded/` or `url-padded/`; below `hex/encode/`,
//! upper case is in `upper/`, and below `hex/decode/`, the reader of lower
//! case alone is in `lower/`. A carrier that writes and reads only the
//! common spellings passes over those directories by its marker.
//!
//! A reader that refuses a text answers `{ "ok": null }`: nothing is said
//! of why, as nothing is said of a text that may be a secret.
//!
//! - `base64/encode/…`: `input` is `{ "hex", "url", "unpadded" }`: the
//!   bytes, as hex in lower case, whether they are written in the URL-safe
//!   alphabet and whether without padding, each `false` where it is left
//!   out. Or it is `{ "hex", "bcrypt": true }`, and they are written in
//!   bcrypt's alphabet, which has no padding. `expect` is
//!   `{ "ok": <text> }`.
//! - `base64/decode/…`: `input` is `{ "text", "url", "unpadded" }` or
//!   `{ "text", "bcrypt": true }`, the same choices of the strict reader
//!   asked. `expect` is
//!   `{ "ok": <hex> }`, the bytes in lower case, or `{ "ok": null }`.
//! - `base64/decode-into/…`: `input` is `{ "text", "room", "url" }`: the
//!   text, how many bytes of room the caller lends, and whether the text is
//!   read as base64url without padding rather than as standard base64 with
//!   it, `false` where it is left out. `expect` is `{ "ok": <hex> }`, the
//!   bytes written at the start of the room, or `{ "ok": null }` where the
//!   text is refused or its bytes do not fit.
//! - `base64/lenient/…`: `input` is `{ "text" }`, read by the lenient
//!   reader. `expect` is as `base64/decode/`'s.
//! - `hex/encode/…`: `input` is `{ "base64", "upper" }`: the bytes, in
//!   standard base64 with padding, and whether the digits are written in
//!   upper case, `false` where it is left out. `expect` is
//!   `{ "ok": <text> }`.
//! - `hex/decode/…`: `input` is `{ "text", "lower" }`: the text, and
//!   whether it is read in lower case alone, `false` where it is left out.
//!   `expect` is `{ "ok": <base64> }`, the bytes in standard base64 with
//!   padding, or `{ "ok": null }`.
//! - `percent/encode/…`: `input` is `{ "text", "kept", "form" }`: the text
//!   whose UTF-8 is encoded, ASCII characters kept as well as the
//!   unreserved ones, none where it is left out, and whether a form's set
//!   is the one added to, `false` where it is left out. `expect` is
//!   `{ "ok": <text> }`.
//! - `percent/form/…`: `input` is `{ "text" }`. `expect` is
//!   `{ "ok": <text> }`, the text's UTF-8 as a form writes a value.
//! - `percent/decode/…`: `input` is `{ "text" }`. `expect` is
//!   `{ "ok": [ … ] }`, the bytes the text decodes to, each a number from 0
//!   to 255.

#[cfg(test)]
mod runner {
    use lunarlight_encoding::percent::{self, Kept};
    use lunarlight_encoding::{
        decode_base64, decode_base64_bcrypt, decode_base64_into, decode_base64_lenient,
        decode_base64_unpadded, decode_base64url, decode_base64url_into, decode_base64url_padded,
        decode_hex, decode_hex_lower, encode_base64, encode_base64_bcrypt, encode_base64_unpadded,
        encode_base64url, encode_base64url_padded, encode_hex, encode_hex_upper,
    };
    use lunarlight_testkit::vectors::{self, Vector};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// The input of a case of `base64/encode/`.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Bytes {
        hex: String,
        #[serde(default)]
        url: bool,
        #[serde(default)]
        unpadded: bool,
        #[serde(default)]
        bcrypt: bool,
    }

    /// The input of a case of `base64/decode/`.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Base64 {
        text: String,
        #[serde(default)]
        url: bool,
        #[serde(default)]
        unpadded: bool,
        #[serde(default)]
        bcrypt: bool,
    }

    /// The input of a case of `base64/decode-into/`.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Lent {
        text: String,
        room: usize,
        #[serde(default)]
        url: bool,
    }

    /// The input of a case of `hex/encode/`.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Digits {
        base64: String,
        #[serde(default)]
        upper: bool,
    }

    /// The input of a case of `hex/decode/`.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Hex {
        text: String,
        #[serde(default)]
        lower: bool,
    }

    /// The input of a case of `percent/encode/`.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Escaped {
        text: String,
        #[serde(default)]
        kept: String,
        #[serde(default)]
        form: bool,
    }

    /// The input of a case that holds a text alone.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Text {
        text: String,
    }

    /// What a reader answered, written by `written`, or `null` where it
    /// refused.
    fn nothing_or(read: Option<Vec<u8>>, written: fn(&[u8]) -> String) -> Json {
        json!({ "ok": read.map(|bytes| written(&bytes)) })
    }

    fn answer(case: &str, input: Json) -> Json {
        // A case's kind is the two directories its path begins with: a third,
        // where there is one, is the spelling it asks for.
        let kind = case.splitn(3, '/').take(2).collect::<Vec<_>>().join("/");
        match kind.as_str() {
            "base64/encode" => {
                let asked: Bytes = serde_json::from_value(input).unwrap();
                let bytes = vectors::unhex(&asked.hex).unwrap();
                let written = match (asked.bcrypt, asked.url, asked.unpadded) {
                    (false, false, false) => encode_base64(&bytes),
                    (false, false, true) => encode_base64_unpadded(&bytes),
                    (false, true, false) => encode_base64url_padded(&bytes),
                    (false, true, true) => encode_base64url(&bytes),
                    (true, false, false) => encode_base64_bcrypt(&bytes),
                    (true, _, _) => panic!("bcrypt's base64 has no other spelling: {case}"),
                };
                json!({ "ok": written })
            }
            "base64/decode" => {
                let asked: Base64 = serde_json::from_value(input).unwrap();
                let read = match (asked.bcrypt, asked.url, asked.unpadded) {
                    (false, false, false) => decode_base64(&asked.text),
                    (false, false, true) => decode_base64_unpadded(&asked.text),
                    (false, true, false) => decode_base64url_padded(&asked.text),
                    (false, true, true) => decode_base64url(&asked.text),
                    (true, false, false) => decode_base64_bcrypt(&asked.text),
                    (true, _, _) => panic!("bcrypt's base64 has no other spelling: {case}"),
                };
                nothing_or(read, vectors::hex)
            }
            "base64/decode-into" => {
                let asked: Lent = serde_json::from_value(input).unwrap();
                // The room is filled with a byte no case expects first, so a
                // length answered past what was written shows.
                let mut room = vec![0xa5; asked.room];
                let length = if asked.url {
                    decode_base64url_into(&asked.text, &mut room)
                } else {
                    decode_base64_into(&asked.text, &mut room)
                };
                let read = length.map(|length| room[..length].to_vec());
                nothing_or(read, vectors::hex)
            }
            "base64/lenient" => {
                let asked: Text = serde_json::from_value(input).unwrap();
                nothing_or(decode_base64_lenient(asked.text.as_bytes()), vectors::hex)
            }
            "hex/encode" => {
                let asked: Digits = serde_json::from_value(input).unwrap();
                let bytes = decode_base64(&asked.base64).unwrap();
                let written = if asked.upper {
                    encode_hex_upper(&bytes)
                } else {
                    encode_hex(&bytes)
                };
                json!({ "ok": written })
            }
            "hex/decode" => {
                let asked: Hex = serde_json::from_value(input).unwrap();
                let read = if asked.lower {
                    decode_hex_lower(&asked.text)
                } else {
                    decode_hex(&asked.text)
                };
                nothing_or(read, encode_base64)
            }
            "percent/encode" => {
                let asked: Escaped = serde_json::from_value(input).unwrap();
                let kept = if asked.form {
                    Kept::FORM
                } else {
                    Kept::UNRESERVED
                };
                let kept = kept.with(asked.kept.as_bytes());
                json!({ "ok": percent::encode(asked.text.as_bytes(), kept) })
            }
            "percent/form" => {
                let asked: Text = serde_json::from_value(input).unwrap();
                json!({ "ok": percent::form(asked.text.as_bytes()) })
            }
            "percent/decode" => {
                let asked: Text = serde_json::from_value(input).unwrap();
                json!({ "ok": percent::decode(&asked.text) })
            }
            _ => panic!("no kind of case {case}"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/encoding"),
            "encoding",
            |vector: Vector| {
                let answered = answer(&vector.case, vector.input);
                (vector.expect, answered)
            },
        )
        .unwrap();
    }
}
