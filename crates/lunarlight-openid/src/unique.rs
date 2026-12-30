//! JSON a stranger wrote, read as one value only where no object in it
//! names a key twice.
//!
//! Of two members with one key, `serde_json` keeps the later and other
//! readers the first, so a token whose `aud` is written twice says one
//! thing here and another to whoever reads it next. `lunarlight-json`
//! reads the text first and refuses such a one, and `serde_json` then
//! reads the value: the two steps of its `strict::unique`.

use lunarlight_json::strict::{self, Mark};
use lunarlight_json::{Kind, Limits};
use serde_json::Value;

/// Why JSON a stranger wrote was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unread {
    /// It is no JSON value, or one `serde_json` does not read: nested 128
    /// arrays and objects deep or more, after a byte order mark, or with a
    /// number no double holds.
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
    strict::unique(text, limits, Mark::Refused).map_err(|unread| match unread {
        strict::Unread::Json(error) if error.reason() == Kind::Repeated => Unread::Repeated,
        _ => Unread::NotJson,
    })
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

    #[test]
    fn what_serde_json_does_not_read_is_no_json() {
        let nested = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        assert!(read(nested(127).as_bytes()).is_ok());
        assert_eq!(read(nested(128).as_bytes()), Err(Unread::NotJson));
        assert_eq!(read(nested(129).as_bytes()), Err(Unread::NotJson));
        assert_eq!(read("\u{feff}{}".as_bytes()), Err(Unread::NotJson));
        assert_eq!(read(b"1e999"), Err(Unread::NotJson));
        assert_eq!(read(b"{} {}"), Err(Unread::NotJson));
        assert_eq!(read(b" [1.5]\n").unwrap()[0], 1.5);
    }

    #[test]
    fn a_body_is_read_whatever_its_length() {
        // Longer than the megabyte the bounded reader takes by default.
        let long = format!("[\"{}\"]", "a".repeat(1024 * 1024));
        assert_eq!(
            read(long.as_bytes()).unwrap()[0].as_str().map(str::len),
            Some(1024 * 1024)
        );
    }
}
