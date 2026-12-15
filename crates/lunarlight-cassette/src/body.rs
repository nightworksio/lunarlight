//! A body, and the forms it is written in.

use std::fmt;

/// The body of a request or a response.
#[derive(Clone, PartialEq, Eq)]
pub enum Body {
    /// The bytes themselves.
    Held {
        /// Every byte, in order. Empty where there was no body.
        bytes: Vec<u8>,
        /// Whether scrubbing changed them, so that a signature or a digest
        /// over them does not hold.
        scrubbed: bool,
    },
    /// The body is not in the cassette.
    Omitted(OmittedKind),
}

/// Why a body is not in the cassette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum OmittedKind {
    /// It is longer than the client or the recorder keeps.
    TooLong,
    /// It holds, or may hold, a secret that cannot be taken out of it.
    Secret,
}

impl OmittedKind {
    /// Both reasons.
    pub const ALL: [Self; 2] = [Self::TooLong, Self::Secret];

    /// The reason as the format spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::Secret => "secret",
        }
    }
}

lunarlight_named::named!(OmittedKind);

impl Body {
    /// The body `bytes`, as they were sent.
    #[must_use]
    pub fn new(bytes: impl Into<Vec<u8>>) -> Self {
        Self::Held {
            bytes: bytes.into(),
            scrubbed: false,
        }
    }

    /// The bytes, or nothing where the body is not in the cassette.
    #[must_use]
    pub fn bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Held { bytes, .. } => Some(bytes),
            Self::Omitted(_) => None,
        }
    }
}

/// The body by its length, because what issues a credential issues it there.
impl fmt::Debug for Body {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Held { bytes, .. } if bytes.len() == 1 => f.write_str("1 byte"),
            Self::Held { bytes, .. } => write!(f, "{} bytes", bytes.len()),
            Self::Omitted(why) => f.write_str(why.name()),
        }
    }
}

/// `text` in the pieces it is written in, so that a diff shows what changed.
///
/// JSON is told by its first character and not by parsing it: the pieces mean
/// nothing to a reader, and every writer must cut in the same places.
pub(crate) fn pieces(text: &str) -> Vec<&str> {
    let json = text.starts_with(['{', '[']);
    let (mut quoted, mut escaped) = (false, false);
    let mut found = Vec::new();
    let mut from = 0;
    let mut bytes = text.bytes().enumerate().peekable();
    while let Some((at, byte)) = bytes.next() {
        let opens = json
            && !quoted
            && matches!(byte, b'{' | b'[' | b',')
            && bytes
                .peek()
                .is_some_and(|(_, next)| !matches!(next, b'\r' | b'\n' | b'}' | b']'));
        if opens || byte == b'\n' {
            found.extend(text.get(from..=at));
            from = at.saturating_add(1);
        }
        quoted ^= byte == b'"' && !escaped;
        escaped = quoted && byte == b'\\' && !escaped;
    }
    found.extend(text.get(from..).filter(|rest| !rest.is_empty()));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_cut_where_a_diff_wants_it() {
        for (text, cut) in [
            ("", &[] as &[&str]),
            ("a,b", &["a,b"]),
            ("a\n\nb", &["a\n", "\n", "b"]),
            ("a\n", &["a\n"]),
            ("{\"a\":1,\"b\":[]}", &["{", "\"a\":1,", "\"b\":[]}"]),
            ("[1, {}]\n", &["[", "1,", " {}]\n"]),
            (
                "{\n \"a\":1,\r\n \"b\":2}",
                &["{\n", " \"a\":1,\r\n", " \"b\":2}"],
            ),
            (
                "[\"a,b\",\"\\\",\\\\\",1]",
                &["[", "\"a,b\",", "\"\\\",\\\\\",", "1]"],
            ),
            ("[", &["["]),
        ] {
            assert_eq!(pieces(text), cut);
        }
    }

    #[test]
    fn a_body_is_shown_by_its_length() {
        assert_eq!(format!("{:?}", Body::new("hunter2")), "7 bytes");
        assert_eq!(format!("{:?}", Body::new("h")), "1 byte");
        assert_eq!(
            format!("{:?}", Body::Omitted(OmittedKind::TooLong)),
            "too_long"
        );
        assert_eq!(Body::new("a").bytes(), Some(&b"a"[..]));
        assert_eq!(Body::Omitted(OmittedKind::Secret).bytes(), None);
    }
}
