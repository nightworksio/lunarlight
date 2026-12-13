//! A poll's cursor as a case writes it, and the conditional headers of the
//! first request a poll sends.
//!
//! A crate that reads a listing back with `lunarlight-http`'s poll is
//! handed, in a case's input, the cursor the poll before left, and expects
//! the one this poll leaves, written the same way in every crate. So every
//! runner reads and writes it here. The input writes the mark as a time,
//! `2026-01-01T00:00:00Z`; the expect writes it as its nanoseconds since
//! 1970, as a string, since a number that large is not read exactly in
//! every language.

use jiff::Timestamp;
use lunarlight_http::{Cursor, Request, Validators};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};

/// The headers a poll's first request asks only for what changed by.
const CONDITIONAL: [&str; 2] = ["If-None-Match", "If-Modified-Since"];

/// The cursor the poll before a read left, as a case's input writes it.
///
/// ```
/// use lunarlight_testkit::vectors::PollCursor;
/// use serde_json::json;
///
/// let written = json!({
///     "etag": "\"2\"",
///     "last_modified": null,
///     "mark": "2026-01-01T00:00:00Z",
///     "seen": ["a"],
/// });
/// let before: PollCursor = serde_json::from_value(written).unwrap();
/// let cursor = before.cursor();
/// assert_eq!(cursor.seen(), ["a"]);
/// assert_eq!(
///     PollCursor::written(&cursor)["mark"],
///     json!("1767225600000000000")
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PollCursor {
    etag: Option<String>,
    last_modified: Option<String>,
    /// Read as it is deserialised, so a case whose mark is no time is
    /// refused with the rest of what it got wrong.
    #[serde(default, deserialize_with = "time")]
    mark: Option<Timestamp>,
    seen: Vec<String>,
}

impl PollCursor {
    /// The cursor it writes, to hand the poll.
    #[must_use]
    pub fn cursor(&self) -> Cursor {
        let validators = Validators::given(self.etag.as_deref(), self.last_modified.as_deref());
        Cursor::new(validators, self.mark, self.seen.clone())
    }

    /// `cursor`, the one a poll left, as a case's expect writes it: its
    /// validators, its mark in nanoseconds and the ids it has seen.
    #[must_use]
    pub fn written(cursor: &Cursor) -> Value {
        json!({
            "etag": cursor.validators().etag(),
            "last_modified": cursor.validators().last_modified(),
            "mark": cursor.mark().map(|mark| mark.as_nanosecond().to_string()),
            "seen": cursor.seen(),
        })
    }
}

/// The conditional headers `first`, a poll's first request, was sent with,
/// as a case's expect writes them: each `[name, value]`, `If-None-Match`
/// before `If-Modified-Since`, and none it was not sent with.
#[must_use]
pub fn conditional_headers(first: &Request) -> Value {
    let sent = CONDITIONAL.into_iter().filter_map(|name| {
        let value = first.headers.get(name)?;
        Some(json!([name, value.expose().as_str()]))
    });
    Value::Array(sent.collect())
}

/// A mark as an input writes it: a time, or `null` for none.
fn time<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Timestamp>, D::Error> {
    let written = Option::<String>::deserialize(deserializer)?;
    let read = written.map(|time| time.parse().map_err(D::Error::custom));
    read.transpose()
}

#[cfg(test)]
mod tests {
    use lunarlight_http::Method;
    use lunarlight_secret::SecretText;

    use super::*;

    fn read(written: Value) -> Result<PollCursor, serde_json::Error> {
        serde_json::from_value(written)
    }

    #[test]
    fn a_cursor_is_read_as_its_parts_and_written_back_with_its_mark_in_nanoseconds() {
        let before = read(json!({
            "etag": "\"2\"",
            "last_modified": "Thu, 01 Jan 2026 00:00:00 GMT",
            "mark": "2026-01-01T00:00:01.5Z",
            "seen": ["b", "a"],
        }))
        .unwrap();
        let cursor = before.cursor();
        assert_eq!(cursor.validators().etag(), Some("\"2\""));
        assert_eq!(
            cursor.validators().last_modified(),
            Some("Thu, 01 Jan 2026 00:00:00 GMT")
        );
        let mark: Timestamp = "2026-01-01T00:00:01.5Z".parse().unwrap();
        assert_eq!(cursor.mark(), Some(mark));
        assert_eq!(cursor.seen(), ["b", "a"]);
        assert_eq!(
            PollCursor::written(&cursor),
            json!({
                "etag": "\"2\"",
                "last_modified": "Thu, 01 Jan 2026 00:00:00 GMT",
                "mark": "1767225601500000000",
                "seen": ["b", "a"],
            })
        );
    }

    #[test]
    fn a_cursor_that_has_read_nothing_is_written_as_nulls() {
        let none = json!({ "etag": null, "last_modified": null, "mark": null, "seen": [] });
        let before = read(none.clone()).unwrap();
        assert_eq!(before.cursor(), Cursor::default());
        assert_eq!(PollCursor::written(&Cursor::default()), none);
        let unmarked = read(json!({ "etag": null, "last_modified": null, "seen": [] }));
        assert_eq!(unmarked.unwrap().cursor(), Cursor::default());
    }

    #[test]
    fn a_cursor_with_a_mark_that_is_no_time_or_a_part_it_lacks_is_refused() {
        let untimed = json!({ "etag": null, "last_modified": null, "mark": "soon", "seen": [] });
        assert!(read(untimed).is_err());
        let more = json!({ "etag": null, "last_modified": null, "seen": [], "more": 1 });
        assert!(read(more).is_err());
        assert!(read(json!({ "etag": null, "last_modified": null, "mark": null })).is_err());
    }

    #[test]
    fn the_conditional_headers_are_written_in_one_order_and_only_where_sent() {
        let request = Request::new(Method::Get, SecretText::plain("https://api.example/"));
        assert_eq!(conditional_headers(&request), json!([]));
        let both = request
            .clone()
            .header("If-Modified-Since", SecretText::plain("then"))
            .header("Accept", SecretText::plain("*/*"))
            .header("If-None-Match", SecretText::plain("\"2\""));
        assert_eq!(
            conditional_headers(&both),
            json!([["If-None-Match", "\"2\""], ["If-Modified-Since", "then"]])
        );
        let one = request.header("If-Modified-Since", SecretText::plain("then"));
        assert_eq!(
            conditional_headers(&one),
            json!([["If-Modified-Since", "then"]])
        );
    }
}
