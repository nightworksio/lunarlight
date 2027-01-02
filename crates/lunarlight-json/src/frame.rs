//! A frame read as one JSON object, refused in its reader's own words.
//!
//! What arrives over a connection a message at a time, a frame, is read as
//! one object within the reader's limits, and what is wrong with one is a
//! reason of the reader's, beside its other reasons to refuse what a peer
//! sent. So the read is written once, here, and each reader names the five
//! reasons it has for a frame that is none.

use crate::{Document, Kind, Limits, Options, Value, parse_unique};

/// The reasons a reader of frames has for a text that is no frame, each one
/// of the reader's own reasons.
///
/// A reader's reasons are one list, of which these are five: a frame too
/// large is refused beside a frame out of turn, and a caller matches them
/// all in one place. They are constants and not a conversion, so that a
/// reader says which of its reasons each is and nothing else.
pub trait Refusal: Sized {
    /// More bytes than the limits allow.
    const TOO_LARGE: Self;
    /// Arrays and objects nested deeper than the limits allow.
    const TOO_DEEP: Self;
    /// A member named twice in one object, at any depth.
    const REPEATED: Self;
    /// No JSON.
    const UNREADABLE: Self;
    /// JSON, and no object.
    const NOT_AN_OBJECT: Self;
}

/// A text that is no frame: why, as its reader names it, and the byte it is
/// wrong at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Refused<R> {
    /// Why, one of the reader's [`Refusal`]s.
    pub reason: R,
    /// The byte of the text it is wrong at: the limit for a text too large,
    /// the later of two keys for a member named twice, and the start for
    /// JSON that is no object.
    pub at: usize,
}

/// `text` read as one JSON object within `limits`, no member of which, at
/// any depth, is named twice.
///
/// A member named twice is read as the first by some readers and the last
/// by others, so a frame that has one means two things, and is refused at
/// the later of the two keys. The limits are the reader's own, whatever
/// their defaults.
///
/// # Errors
///
/// [`Refusal::TOO_LARGE`], [`Refusal::TOO_DEEP`], [`Refusal::REPEATED`] and
/// [`Refusal::UNREADABLE`] at the byte where the text is wrong, as
/// [`parse_unique`] finds it, and [`Refusal::NOT_AN_OBJECT`] at the start
/// where it is JSON and no object.
pub fn parse_frame<R: Refusal, const BYTES: usize, const DEPTH: usize>(
    text: &str,
    limits: lunarlight_lines::Limits<BYTES, DEPTH>,
) -> Result<Document<'_>, Refused<R>> {
    let options = Options::new().limits(
        Limits::default()
            .bytes(limits.most_bytes())
            .depth(limits.most_depth()),
    );
    let document = parse_unique(text, &options).map_err(|error| {
        let reason = match error.reason() {
            Kind::TooLarge { .. } => R::TOO_LARGE,
            Kind::TooDeep { .. } => R::TOO_DEEP,
            Kind::Repeated => R::REPEATED,
            _ => R::UNREADABLE,
        };
        Refused {
            reason,
            at: error.at(),
        }
    })?;
    if !matches!(document.root().value(), Value::Object(_)) {
        return Err(Refused {
            reason: R::NOT_AN_OBJECT,
            at: 0,
        });
    }
    Ok(document)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reader that names each reason by a word.
    impl Refusal for &'static str {
        const TOO_LARGE: Self = "too_large";
        const TOO_DEEP: Self = "too_deep";
        const REPEATED: Self = "repeated";
        const UNREADABLE: Self = "unreadable";
        const NOT_AN_OBJECT: Self = "not_an_object";
    }

    /// A reader's limits, with defaults no JSON reader has.
    type Small = lunarlight_lines::Limits<9, 1>;

    fn refused(text: &str, limits: Small) -> (&'static str, usize) {
        let refused = parse_frame::<&'static str, 9, 1>(text, limits)
            .err()
            .unwrap();
        (refused.reason, refused.at)
    }

    #[test]
    fn a_frame_is_one_object_with_each_member_once() {
        let wide = Small::new().bytes(64).depth(8);
        let document = parse_frame::<&'static str, 9, 1>(r#"{"op": 1}"#, wide).unwrap();
        assert_eq!(
            document.root().get("op".into()).and_then(|op| op.as_u64()),
            Some(1)
        );
        assert_eq!(refused("{", wide), ("unreadable", 1));
        assert_eq!(refused("", wide).0, "unreadable");
        assert_eq!(refused("[]", wide), ("not_an_object", 0));
        assert_eq!(refused(" 7", wide), ("not_an_object", 0));
        assert_eq!(refused(r#"{"op": 1, "op": 2}"#, wide), ("repeated", 10));
        assert_eq!(
            refused(r#"{"d": {"a": 1, "a": 2}}"#, wide),
            ("repeated", 15)
        );
    }

    #[test]
    fn a_frame_is_held_to_its_reader_s_limits_and_not_to_the_parser_s() {
        // Nine bytes, one deep: the reader's own defaults.
        assert!(parse_frame::<&'static str, 9, 1>(r#"{"op": 1}"#, Small::new()).is_ok());
        assert_eq!(refused(r#"{"op": 10}"#, Small::new()).0, "too_large");
        assert_eq!(refused(r#"{"d":{}}"#, Small::new().bytes(64)).0, "too_deep");
        // Past the parser's own megabyte and its own depth, where the
        // reader allows it.
        let long = format!(r#"{{"d": "{}"}}"#, "a".repeat(2 * 1024 * 1024));
        let large = Small::new().bytes(4 * 1024 * 1024);
        assert!(parse_frame::<&'static str, 9, 1>(&long, large).is_ok());
        let nested = format!(r#"{{"d": {}{}}}"#, "[".repeat(200), "]".repeat(200));
        let deep = Small::new().bytes(1024).depth(201);
        assert!(parse_frame::<&'static str, 9, 1>(&nested, deep).is_ok());
        assert_eq!(refused(&nested, deep.depth(200)).0, "too_deep");
    }
}
