//! JSON a stranger wrote, read as one value only where no object in it
//! names a key twice.
//!
//! Of two members with one key, `serde_json` keeps the later and other
//! readers the first, so a token whose `aud` is written twice says one
//! thing here and another to whoever reads it next. `lunarlight-json`
//! reads the text first and refuses such a one, and `serde_json` then
//! reads the value.

use lunarlight_json::{Kind, Limits, Options, parse_unique};
use serde_json::Value;

/// Why JSON a stranger wrote was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unread {
    /// It is no JSON value, or one nested deeper than `serde_json` reads.
    NotJson,
    /// An object in it names a key twice.
    Repeated,
}

/// `bytes` read as one JSON value, where no object in it names a key
/// twice.
///
/// How many bytes are read is the caller's to bound before, as each
/// reader here does; how deep is the 128 that `serde_json` reads to.
pub(crate) fn read(bytes: &[u8]) -> Result<Value, Unread> {
    let text = std::str::from_utf8(bytes).map_err(|_| Unread::NotJson)?;
    let limits = Limits::default().bytes(bytes.len());
    match parse_unique(text, &Options::new().limits(limits)) {
        // Read from the text, which reads as the bytes do: a build then
        // carries the one reader of JSON its other text is read with.
        Ok(_) => serde_json::from_str(text).map_err(|_| Unread::NotJson),
        Err(error) if error.reason() == Kind::Repeated => Err(Unread::Repeated),
        Err(_) => Err(Unread::NotJson),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_named_twice_is_refused_and_anything_else_is_read_as_serde_reads_it() {
        assert_eq!(read(br#"{"a":1,"b":[{"c":2}]}"#).unwrap()["b"][0]["c"], 2);
        assert_eq!(read(br#"{"aud":"a","aud":"b"}"#), Err(Unread::Repeated));
        assert_eq!(
            read(br#"[{"x":1},{"y":{"z":1,"z":2}}]"#),
            Err(Unread::Repeated)
        );
        assert_eq!(read(br#"{"a":1,"a":2}"#), Err(Unread::Repeated));
        assert_eq!(read(br#"[{"a":1},{"a":2}]"#).unwrap()[1]["a"], 2);
        assert_eq!(read(b"{"), Err(Unread::NotJson));
        assert_eq!(read(b"\xff"), Err(Unread::NotJson));
        assert_eq!(read(b""), Err(Unread::NotJson));
        let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
        assert_eq!(read(deep.as_bytes()), Err(Unread::NotJson));
    }
}
