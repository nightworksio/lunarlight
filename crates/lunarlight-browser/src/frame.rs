//! A frame read as one JSON object, what a frame of either protocol is,
//! and the frame a run sends.

use std::fmt;

use lunarlight_json::{Document, Node, Step, Value, parse_frame};

use crate::error::{Error, Reason};

/// The most a run reads of one frame it receives: how many bytes, and how
/// deep.
///
/// By default 64 MiB, nested 64 deep. A screenshot arrives whole in one
/// frame, as base64: a page of a few screens is a megabyte or two, and one
/// of the longest side a run captures, full of photographs, a few tens. 64
/// is deeper than either protocol nests what it answers a run with. A
/// caller that shoots small pages lowers the bytes, so that a browser gone
/// wrong cannot make it hold more.
pub type Limits = lunarlight_lines::Limits<{ 64 * 1024 * 1024 }, 64>;

/// `text` read as one JSON object within `limits`, no member of which, at
/// any depth, is named twice: the document a frame of either protocol is
/// read from, by [`cdp::message`](crate::cdp::message) or
/// [`bidi::message`](crate::bidi::message).
///
/// A member named twice is read as the first by some readers and the last
/// by others, so a frame that has one means two things, and is refused at
/// the later of the two keys.
///
/// # Errors
///
/// [`Reason::TooLarge`], [`Reason::TooDeep`], [`Reason::Repeated`] and
/// [`Reason::Unreadable`] at the byte where the text is wrong, and
/// [`Reason::Malformed`] where it is JSON and no object.
pub fn read(text: &str, limits: Limits) -> Result<Document<'_>, Error> {
    Ok(parse_frame::<Reason, _, _>(text, limits)?)
}

/// What a frame a browser sent is, in either protocol.
///
/// Both protocols say the same three things: a command was carried out,
/// with its result; a command was not; or something happened. What differs
/// is how each is written, which [`cdp::message`](crate::cdp::message) and
/// [`bidi::message`](crate::bidi::message) read. There is no fourth, so it is
/// matched whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message<'a> {
    /// The command of this id was carried out.
    Reply {
        /// The id the command was sent with.
        id: u64,
        /// The session it was sent in, which only the `DevTools` Protocol
        /// names.
        session: Option<&'a str>,
        /// Its result, an object.
        result: Node<'a>,
    },
    /// A command was not carried out.
    Failure {
        /// The id the command was sent with; none where the browser could
        /// not tell, which only `BiDi` writes.
        id: Option<u64>,
        /// The session it was sent in, which only the `DevTools` Protocol
        /// names.
        session: Option<&'a str>,
        /// The error's code: `BiDi`'s word for it, or the number the
        /// `DevTools` Protocol gives it, as it is written. None where the
        /// `DevTools` Protocol gave none.
        code: Option<&'a str>,
    },
    /// Something happened.
    Event {
        /// What, as the protocol names it.
        method: &'a str,
        /// The session it happened in, which only the `DevTools` Protocol
        /// names.
        session: Option<&'a str>,
        /// What it carries, an object, where it carries one.
        params: Option<Node<'a>>,
    },
}

/// The member `key` of `object`, where it is an object.
pub(crate) fn object<'a>(object: &Node<'a>, key: &str) -> Option<Node<'a>> {
    object
        .get(Step::Key(key))
        .filter(|node| matches!(node.value(), Value::Object(_)))
}

/// What the member `key` of `object` says, where it is a string.
pub(crate) fn string<'a>(object: &Node<'a>, key: &str) -> Option<&'a str> {
    object.get(Step::Key(key)).and_then(|node| node.as_str())
}

/// A member that may be missing, read by `read`: none where it is missing,
/// and a refusal at the member where `read` finds it of another type.
pub(crate) fn optional<'a, T>(
    object: &Node<'a>,
    key: &str,
    read: impl FnOnce(&Node<'a>) -> Option<T>,
) -> Result<Option<T>, Error> {
    match object.get(Step::Key(key)) {
        None => Ok(None),
        Some(node) => read(&node)
            .map(Some)
            .ok_or_else(|| Error::new(Reason::Malformed).at(node.span().start)),
    }
}

/// A frame a run sends: one command, as JSON text.
///
/// A command that opens a page carries the page's address, whose query may
/// hold a token, so `Debug` shows its length and never what it says.
#[derive(Clone, PartialEq, Eq)]
pub struct Frame(String);

impl Frame {
    /// The frame that is `text`.
    pub(crate) const fn new(text: String) -> Self {
        Self(text)
    }

    /// The text to send.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The text to send, as its own.
    #[must_use]
    pub fn into_string(self) -> String {
        self.0
    }
}

impl fmt::Debug for Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let unit = if self.0.len() == 1 { "byte" } else { "bytes" };
        write!(f, "Frame({} {unit})", self.0.len())
    }
}

/// `hundredths` of a whole, written as JSON writes the number: `150` is
/// `1.5`, `200` is `2` and `125` is `1.25`.
pub(crate) fn hundredths(value: u32) -> String {
    let whole = value / 100;
    let part = value % 100;
    if part == 0 {
        whole.to_string()
    } else if part.is_multiple_of(10) {
        format!("{whole}.{}", part / 10)
    } else {
        format!("{whole}.{part:02}")
    }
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
        assert!(read(r#"{"id": 1}"#, Limits::default()).is_ok());
        assert_eq!(refused("{"), ("unreadable", Some(1)));
        assert_eq!(refused("[]"), ("malformed", Some(0)));
        assert_eq!(refused(r#"{"id": 1, "id": 2}"#), ("repeated", Some(10)));
        let small = Limits::default().bytes(8).depth(1);
        assert_eq!(
            read(r#"{"id": 10}"#, small).err().map(|error| error.kind()),
            Some("too_large")
        );
        assert_eq!(
            read(r#"{"d":{}}"#, small).err().map(|error| error.kind()),
            Some("too_deep")
        );
        assert!(read(r#"{"d":1}"#, small).is_ok());
        assert_eq!(Limits::default().most_bytes(), 64 * 1024 * 1024);
        assert_eq!(Limits::default().most_depth(), 64);
    }

    #[test]
    fn a_member_is_read_where_it_is_of_its_type() {
        let document = read(
            r#"{"n": 7, "s": "a", "o": {"k": "v"}, "neg": -1, "f": 1.5}"#,
            Limits::default(),
        )
        .unwrap();
        let root = document.root();
        assert_eq!(
            root.get(Step::Key("n")).map(|node| node.as_u64()),
            Some(Some(7))
        );
        assert!(root.get(Step::Key("missing")).is_none());
        assert_eq!(string(&root, "s"), Some("a"));
        assert_eq!(string(&root, "n"), None);
        assert_eq!(string(&root, "missing"), None);
        let inner = object(&root, "o").unwrap();
        assert_eq!(string(&inner, "k"), Some("v"));
        assert!(object(&root, "s").is_none());
        assert!(object(&root, "missing").is_none());
        assert!(
            inner
                .get(Step::Key("k"))
                .is_some_and(|node| node.get(Step::Key("x")).is_none())
        );
        assert_eq!(optional(&root, "n", Node::as_u64), Ok(Some(7)));
        assert_eq!(optional(&root, "missing", Node::as_u64), Ok(None));
        for key in ["neg", "f", "s"] {
            assert_eq!(
                optional(&root, key, Node::as_u64).map_err(|error| error.kind()),
                Err("malformed"),
                "{key}"
            );
        }
        assert_eq!(
            optional(&root, "n", Node::as_str).map_err(|error| error.offset()),
            Err(Some(6))
        );
    }

    #[test]
    fn a_frame_shows_its_length_and_never_what_it_says() {
        let frame = Frame::new("{\"url\":\"https://a.example/?token=t-1\"}".to_owned());
        assert_eq!(format!("{frame:?}"), "Frame(38 bytes)");
        assert_eq!(format!("{:?}", Frame::new("1".to_owned())), "Frame(1 byte)");
        assert_eq!(format!("{:?}", Frame::new(String::new())), "Frame(0 bytes)");
        assert!(frame.as_str().contains("t-1"));
        assert_eq!(frame.clone().into_string(), frame.as_str());
    }

    #[test]
    fn hundredths_are_written_as_json_writes_a_number() {
        let written: Vec<String> = [25, 100, 110, 125, 150, 200, 205, 800]
            .into_iter()
            .map(hundredths)
            .collect();
        assert_eq!(
            written,
            ["0.25", "1", "1.1", "1.25", "1.5", "2", "2.05", "8"]
        );
    }
}
