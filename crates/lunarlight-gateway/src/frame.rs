//! A frame read as one JSON object, and the JSON a frame is written in.

use lunarlight_json::{Document, Kind, Node, Options, Value, parse};
use zeroize::Zeroizing;

use crate::error::{Error, Reason};

/// The most a session reads of one frame it receives: how many bytes, and
/// how deep.
///
/// By default 4 MiB, nested 128 deep. Discord's largest dispatch is the
/// guild a bot is in, with its channels, roles and members, which runs to a
/// few hundred kilobytes for a large community and past a megabyte only for
/// the largest; Slack's envelopes are smaller still. 128 is the depth most
/// JSON readers stop at, so whatever reads a dispatch's data next reads it
/// too. A caller that holds a connection to a larger guild raises it.
pub type Limits = lunarlight_lines::Limits<{ 4 * 1024 * 1024 }, 128>;

/// `text` read as one JSON object within `limits`, no member of which, at
/// any depth, is named twice.
///
/// A member named twice is read as the first by some readers and the last
/// by others, so a frame that has one means two things, and is refused.
pub(crate) fn read(text: &str, limits: Limits) -> Result<Document<'_>, Error> {
    let options =
        Options::new().limits(lunarlight_json::Limits::new(limits.bytes(), limits.depth()));
    let document = parse(text, &options).map_err(|error| {
        let reason = match error.reason() {
            Kind::TooLarge { .. } => Reason::TooLarge,
            Kind::TooDeep { .. } => Reason::TooDeep,
            _ => Reason::Unreadable,
        };
        Error::new(reason).at(error.at())
    })?;
    if let Some((_, again)) = document.duplicates().next() {
        let at = again
            .key()
            .map_or(again.span().start, |key| key.span().start);
        return Err(Error::new(Reason::Repeated).at(at));
    }
    if !matches!(document.root().value(), Value::Object(_)) {
        return Err(Error::new(Reason::Malformed).at(0));
    }
    Ok(document)
}

/// The member `key` of `object`, where it is an object that has one.
pub(crate) fn member<'a>(object: &Node<'a>, key: &str) -> Option<Node<'a>> {
    match object.value() {
        Value::Object(members) => members.get(key),
        _ => None,
    }
}

/// What a member that may be missing or `null` holds, read by `read`: none
/// where it is missing or `null`, or a refusal at the member where `read`
/// finds it of another type.
pub(crate) fn optional<'a, T>(
    object: &Node<'a>,
    key: &str,
    read: impl FnOnce(Value<'a>) -> Option<T>,
) -> Result<Option<T>, Error> {
    match member(object, key) {
        None => Ok(None),
        Some(node) if node.value() == Value::Null => Ok(None),
        Some(node) => read(node.value())
            .map(Some)
            .ok_or_else(|| Error::new(Reason::Malformed).at(node.span().start)),
    }
}

/// A whole number from 0 to 2⁶⁴ − 1, as JSON writes one: digits alone.
pub(crate) fn count(value: Value<'_>) -> Option<u64> {
    match value {
        Value::Number(written) if written.bytes().all(|byte| byte.is_ascii_digit()) => {
            written.parse().ok()
        }
        _ => None,
    }
}

/// A string.
pub(crate) fn text(value: Value<'_>) -> Option<&str> {
    match value {
        Value::String(said) => Some(said),
        _ => None,
    }
}

/// `text`, written as a JSON string, quotes included.
pub(crate) fn quoted(text: &str) -> String {
    let mut written = String::with_capacity(text.len().saturating_add(2));
    quote_into(&mut written, text);
    written
}

/// `secret`, written as a JSON string in a buffer that is zeroed when it is
/// dropped, so no copy of it is left behind.
pub(crate) fn quoted_secret(secret: &str) -> Zeroizing<String> {
    // Escapes make it longer, and a buffer that grows leaves its shorter
    // copy behind, so the room is made for the longest it can be.
    let mut written = Zeroizing::new(String::with_capacity(
        secret.len().saturating_mul(6).saturating_add(2),
    ));
    quote_into(&mut written, secret);
    written
}

/// Writes `text` into `written` as a JSON string: a quote, a backslash and
/// a control character escaped, as RFC 8259 asks, and everything else as it
/// is.
fn quote_into(written: &mut String, text: &str) {
    written.push('"');
    for character in text.chars() {
        match character {
            '"' => written.push_str("\\\""),
            '\\' => written.push_str("\\\\"),
            '\n' => written.push_str("\\n"),
            '\r' => written.push_str("\\r"),
            '\t' => written.push_str("\\t"),
            control if u32::from(control) < 0x20 => {
                // Below 0x20, so two hexadecimal digits after `\u00`.
                let code = u32::from(control);
                written.push_str("\\u00");
                for digit in [code >> 4, code & 0xf] {
                    written.extend(char::from_digit(digit, 16));
                }
            }
            other => written.push(other),
        }
    }
    written.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(text: &str) -> (&'static str, Option<usize>) {
        let error = read(text, Limits::default()).err().unwrap();
        (error.kind(), error.offset())
    }

    #[test]
    fn a_frame_is_one_object_within_its_limits_with_each_member_once() {
        assert!(read(r#"{"op": 1}"#, Limits::default()).is_ok());
        assert_eq!(refused("{"), ("unreadable", Some(1)));
        assert_eq!(refused("[]"), ("malformed", Some(0)));
        assert_eq!(refused(r#"{"op": 1, "op": 2}"#), ("repeated", Some(10)));
        assert_eq!(
            refused(r#"{"d": {"a": 1, "a": 1}}"#),
            ("repeated", Some(15))
        );
        let small = Limits::new(8, 1);
        assert_eq!(
            read(r#"{"op": 10}"#, small).err().map(|error| error.kind()),
            Some("too_large")
        );
        assert_eq!(
            read(r#"{"d":{}}"#, small).err().map(|error| error.kind()),
            Some("too_deep")
        );
        assert_eq!(Limits::default().bytes(), 4 * 1024 * 1024);
        assert_eq!(Limits::default().depth(), 128);
    }

    #[test]
    fn a_member_is_read_where_it_is_of_its_type_and_none_where_missing_or_null() {
        let document = read(
            r#"{"s": 7, "t": null, "n": -1, "f": 1.5, "x": "a\"b", "big": 18446744073709551616}"#,
            Limits::default(),
        )
        .unwrap();
        let root = document.root();
        assert_eq!(optional(&root, "s", count), Ok(Some(7)));
        assert_eq!(optional(&root, "t", count), Ok(None));
        assert_eq!(optional(&root, "missing", count), Ok(None));
        assert_eq!(optional(&root, "x", text), Ok(Some("a\"b")));
        for key in ["n", "f", "big", "x"] {
            assert_eq!(
                optional(&root, key, count).map_err(|error| error.kind()),
                Err("malformed"),
                "{key}"
            );
        }
        assert_eq!(
            optional(&root, "s", text).map_err(|error| error.offset()),
            Err(Some(6))
        );
        let s = member(&root, "s").unwrap();
        assert!(member(&s, "anything").is_none());
    }

    #[test]
    fn a_string_is_written_as_json_writes_it() {
        assert_eq!(quoted("plain"), r#""plain""#);
        assert_eq!(
            quoted("a\"b\\c\nd\re\tf\u{1}g\u{1f}h\u{7f}é"),
            "\"a\\\"b\\\\c\\nd\\re\\tf\\u0001g\\u001fh\u{7f}é\""
        );
        assert_eq!(quoted_secret("to\"ken").as_str(), r#""to\"ken""#);
        let escaped = quoted_secret("\u{1}");
        assert!(escaped.capacity() >= 8, "room for the longest escape");
    }
}
