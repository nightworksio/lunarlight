//! The limits a frame is read within, the members of one, and the JSON a
//! frame is written in.

use lunarlight_json::{Node, Value, quote_into};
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
    read: impl FnOnce(&Node<'a>) -> Option<T>,
) -> Result<Option<T>, Error> {
    match member(object, key) {
        None => Ok(None),
        Some(node) if node.value() == Value::Null => Ok(None),
        Some(node) => read(&node)
            .map(Some)
            .ok_or_else(|| Error::new(Reason::Malformed).at(node.span().start)),
    }
}

/// `text`, written as a JSON string, quotes included, as `lunarlight-json`
/// writes one for every language.
pub(crate) fn quoted(text: &str) -> String {
    lunarlight_json::quoted(text)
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

#[cfg(test)]
mod tests {
    use lunarlight_json::parse_frame;

    use super::*;

    /// A frame as a session reads one, refused in the gateway's reasons.
    fn refused(text: &str, limits: Limits) -> (&'static str, Option<usize>) {
        let refused = parse_frame::<Reason, _, _>(text, limits).err().unwrap();
        let error = Error::from(refused);
        (error.kind(), error.offset())
    }

    #[test]
    fn a_frame_is_one_object_within_its_limits_with_each_member_once() {
        let limits = Limits::default();
        assert!(parse_frame::<Reason, _, _>(r#"{"op": 1}"#, limits).is_ok());
        assert_eq!(refused("{", limits), ("unreadable", Some(1)));
        assert_eq!(refused("[]", limits), ("malformed", Some(0)));
        assert_eq!(
            refused(r#"{"op": 1, "op": 2}"#, limits),
            ("repeated", Some(10))
        );
        assert_eq!(
            refused(r#"{"d": {"a": 1, "a": 1}}"#, limits),
            ("repeated", Some(15))
        );
        let small = Limits::default().bytes(8).depth(1);
        assert_eq!(refused(r#"{"op": 10}"#, small).0, "too_large");
        assert_eq!(refused(r#"{"d":{}}"#, small).0, "too_deep");
        assert_eq!(Limits::default().most_bytes(), 4 * 1024 * 1024);
        assert_eq!(Limits::default().most_depth(), 128);
    }

    #[test]
    fn a_member_is_read_where_it_is_of_its_type_and_none_where_missing_or_null() {
        let document = parse_frame::<Reason, _, _>(
            r#"{"s": 7, "t": null, "n": -1, "f": 1.5, "x": "a\"b", "big": 18446744073709551616}"#,
            Limits::default(),
        )
        .unwrap();
        let root = document.root();
        assert_eq!(optional(&root, "s", Node::as_u64), Ok(Some(7)));
        assert_eq!(optional(&root, "t", Node::as_u64), Ok(None));
        assert_eq!(optional(&root, "missing", Node::as_u64), Ok(None));
        assert_eq!(optional(&root, "x", Node::as_str), Ok(Some("a\"b")));
        for key in ["n", "f", "big", "x"] {
            assert_eq!(
                optional(&root, key, Node::as_u64).map_err(|error| error.kind()),
                Err("malformed"),
                "{key}"
            );
        }
        assert_eq!(
            optional(&root, "s", Node::as_str).map_err(|error| error.offset()),
            Err(Some(6))
        );
        let s = member(&root, "s").unwrap();
        assert!(member(&s, "anything").is_none());
    }

    #[test]
    fn a_string_is_written_as_json_writes_it() {
        assert_eq!(quoted("plain"), r#""plain""#);
        assert_eq!(
            quoted("a\"b\\c\nd\re\tf\u{1}g\u{1f}h\u{7f}é\u{8}\u{c}"),
            "\"a\\\"b\\\\c\\nd\\re\\tf\\u0001g\\u001fh\u{7f}é\\b\\f\""
        );
        assert_eq!(quoted_secret("to\"ken").as_str(), r#""to\"ken""#);
        let escaped = quoted_secret("\u{1}");
        assert!(escaped.capacity() >= 8, "room for the longest escape");
    }
}
