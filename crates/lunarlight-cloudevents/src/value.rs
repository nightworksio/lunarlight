//! The value of an attribute, in the types CloudEvents gives one, and the
//! rules of a name and of a text.

use std::borrow::Cow;
use std::fmt;

use jiff::Timestamp;
use lunarlight_calendar::is_date_time;
use lunarlight_encoding::{decode_base64, encode_base64};
use lunarlight_http::reference::{is_uri, is_uri_reference};

use crate::{Error, Kind};

/// The most bytes of an attribute's name. CloudEvents asks that a name is
/// not over 20 characters and does not forbid one, so a longer name is
/// read, up to a length that names nothing any more.
pub const MOST_NAME_BYTES: usize = 64;

/// The value of an extension attribute.
///
/// CloudEvents has seven types of an attribute, and writes four of them, a
/// text, bytes, a URI and a moment, as a text. Which of the four a text is,
/// only the extension's definition says, so a value is read as one of the
/// three a document tells apart, and is asked for the rest by the reader
/// that knows the definition: [`integer`](Self::integer),
/// [`boolean`](Self::boolean), [`bytes`](Self::bytes) and
/// [`moment`](Self::moment). Each reads the value's own type and the text
/// that writes it, because an event sent in HTTP's binary mode has a text
/// for every value.
#[derive(Clone, PartialEq, Eq)]
pub enum Value {
    /// `true` or `false`.
    Boolean(bool),
    /// A whole number of 32 bits, the most CloudEvents gives one.
    Integer(i32),
    /// A text, or bytes, a URI or a moment written as one.
    Text(String),
}

impl Value {
    /// `bytes`, as CloudEvents writes a binary value: base64, in its
    /// standard alphabet and with its padding.
    #[must_use]
    pub fn of_bytes(bytes: &[u8]) -> Self {
        Self::Text(encode_base64(bytes))
    }

    /// The moment `at`, as RFC 3339 writes it in UTC.
    #[must_use]
    pub fn of_moment(at: Timestamp) -> Self {
        Self::Text(at.to_string())
    }

    /// The value as CloudEvents writes it as a text, whichever type it is
    /// of: what a header holds, before it is escaped.
    #[must_use]
    pub fn text(&self) -> Cow<'_, str> {
        match self {
            Self::Boolean(true) => Cow::Borrowed("true"),
            Self::Boolean(false) => Cow::Borrowed("false"),
            Self::Integer(number) => Cow::Owned(number.to_string()),
            Self::Text(text) => Cow::Borrowed(text),
        }
    }

    /// The boolean it is, or writes: `true` or `false`, in lower case.
    #[must_use]
    pub fn boolean(&self) -> Option<bool> {
        match self {
            Self::Boolean(boolean) => Some(*boolean),
            Self::Integer(_) => None,
            Self::Text(text) => match text.as_str() {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            },
        }
    }

    /// The whole number it is, or writes as JSON writes one, within 32
    /// bits.
    #[must_use]
    pub fn integer(&self) -> Option<i32> {
        match self {
            Self::Boolean(_) => None,
            Self::Integer(number) => Some(*number),
            Self::Text(text) => integer(text),
        }
    }

    /// The bytes it writes in base64.
    #[must_use]
    pub fn bytes(&self) -> Option<Vec<u8>> {
        match self {
            Self::Boolean(_) | Self::Integer(_) => None,
            Self::Text(text) => decode_base64(text),
        }
    }

    /// The moment it writes as RFC 3339 does, with any offset. A leap
    /// second is read as the second before it, since the moment counts
    /// none.
    #[must_use]
    pub fn moment(&self) -> Option<Timestamp> {
        match self {
            Self::Boolean(_) | Self::Integer(_) => None,
            Self::Text(text) => moment(text),
        }
    }
}

/// Its type and the length of a text: an extension is another system's, and
/// nobody here knows whether it carries a credential.
impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Boolean(_) => f.write_str("Boolean"),
            Self::Integer(_) => f.write_str("Integer"),
            Self::Text(text) => write!(f, "Text({} bytes)", text.len()),
        }
    }
}

impl From<bool> for Value {
    fn from(boolean: bool) -> Self {
        Self::Boolean(boolean)
    }
}

impl From<i32> for Value {
    fn from(number: i32) -> Self {
        Self::Integer(number)
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

/// The whole number `text` writes, as the integer of a number of JSON: a
/// minus sign where it is negative, no plus sign and no zero before another
/// digit, within 32 bits.
pub(crate) fn integer(text: &str) -> Option<i32> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let plain = digits == "0" || !digits.starts_with(['0', '+']);
    plain.then(|| text.parse().ok()).flatten()
}

/// The moment `text` writes as RFC 3339 does.
pub(crate) fn moment(text: &str) -> Option<Timestamp> {
    is_date_time(text).then(|| text.parse().ok()).flatten()
}

/// `name`, held to the rule of an attribute's name: lower-case letters and
/// digits of ASCII, at least one and at most [`MOST_NAME_BYTES`]. The error
/// names nothing, as a name that is none is the producer's text.
pub(crate) fn named(name: &str) -> Result<(), Error> {
    let characters = name
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
    if characters && !name.is_empty() && name.len() <= MOST_NAME_BYTES {
        Ok(())
    } else {
        Err(Error::new(Kind::Name))
    }
}

/// `text`, the value of the attribute `name`, held to what a text of
/// CloudEvents holds: no control character, and no code point Unicode holds
/// to be none.
pub(crate) fn spelled(name: &str, text: &str) -> Result<(), Error> {
    if text.chars().all(allowed) {
        Ok(())
    } else {
        Err(Error::about(Kind::Characters, name))
    }
}

/// Whether a text of CloudEvents holds `character`: any but a control
/// character, `U+0000` to `U+001F` and `U+007F` to `U+009F`, and a
/// noncharacter, `U+FDD0` to `U+FDEF` and the last two of each plane.
fn allowed(character: char) -> bool {
    let point = u32::from(character);
    !character.is_control() && !(0xFDD0..=0xFDEF).contains(&point) && point & 0xFFFE != 0xFFFE
}

/// `text`, the value of the attribute `name`, held to be a reference to a
/// URI.
pub(crate) fn referenced(name: &str, text: &str) -> Result<(), Error> {
    if is_uri_reference(text) {
        Ok(())
    } else {
        Err(Error::about(Kind::Uri, name))
    }
}

/// `text`, the value of the attribute `name`, held to be an absolute URI:
/// one with a scheme and no fragment (RFC 3986, section 4.3).
pub(crate) fn absolute(name: &str, text: &str) -> Result<(), Error> {
    if is_uri(text) && !text.contains('#') {
        Ok(())
    } else {
        Err(Error::about(Kind::Uri, name))
    }
}

/// `text`, the value of the attribute `name`, held to be a moment of RFC
/// 3339.
pub(crate) fn timed(name: &str, text: &str) -> Result<(), Error> {
    if is_date_time(text) {
        Ok(())
    } else {
        Err(Error::about(Kind::Time, name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_number_is_written_as_json_writes_one_within_32_bits() {
        for (text, number) in [
            ("0", Some(0)),
            ("-0", Some(0)),
            ("5", Some(5)),
            ("-12", Some(-12)),
            ("2147483647", Some(i32::MAX)),
            ("-2147483648", Some(i32::MIN)),
            ("2147483648", None),
            ("-2147483649", None),
            ("+5", None),
            ("-+5", None),
            ("05", None),
            ("-05", None),
            ("5.0", None),
            ("5e0", None),
            ("-", None),
            ("", None),
        ] {
            assert_eq!(integer(text), number, "{text}");
        }
    }

    #[test]
    fn a_value_is_read_as_its_own_type_and_as_the_text_that_writes_it() {
        let text = |text: &str| Value::from(text);
        assert_eq!(Value::from(true).boolean(), Some(true));
        assert_eq!(text("true").boolean(), Some(true));
        assert_eq!(text("false").boolean(), Some(false));
        assert_eq!(text("True").boolean(), None);
        assert_eq!(Value::from(1).boolean(), None);

        assert_eq!(Value::from(7).integer(), Some(7));
        assert_eq!(text("7").integer(), Some(7));
        assert_eq!(Value::from(true).integer(), None);

        let bytes = Value::of_bytes(&[0, 255, 1]);
        assert_eq!(bytes, text("AP8B"));
        assert_eq!(bytes.bytes(), Some(vec![0, 255, 1]));
        assert_eq!(Value::from(7).bytes(), None);

        let at: Timestamp = "2018-04-05T17:31:00Z".parse().unwrap();
        assert_eq!(Value::of_moment(at), text("2018-04-05T17:31:00Z"));
        assert_eq!(text("2018-04-05T19:31:00+02:00").moment(), Some(at));
        // jiff reads a day and a time with a space between them, and RFC
        // 3339's grammar, as CloudEvents takes it, does not.
        assert_eq!(text("2018-04-05 17:31:00Z").moment(), None);
        assert_eq!(Value::from(true).moment(), None);
    }

    #[test]
    fn a_value_is_written_as_its_text() {
        assert_eq!(Value::from(true).text(), "true");
        assert_eq!(Value::from(false).text(), "false");
        assert_eq!(Value::from(-3).text(), "-3");
        assert_eq!(Value::from("a b".to_owned()).text(), "a b");
    }

    #[test]
    fn a_name_is_lower_case_letters_and_digits() {
        for name in ["a", "a1", "1a", "comexampleextension1", &"a".repeat(64)] {
            assert_eq!(named(name), Ok(()), "{name}");
        }
        for name in ["", "A", "a-b", "a_b", "é", "a ", &"a".repeat(65)] {
            let error = named(name).unwrap_err();
            assert_eq!((error.reason(), error.attribute()), (Kind::Name, None));
        }
    }

    #[test]
    fn a_text_holds_no_control_character_and_no_noncharacter() {
        for taken in [
            "", " ", "~", "\u{a0}", "€ 😀", "\u{fdcf}", "\u{fdf0}", "\u{fffd}",
        ] {
            assert_eq!(spelled("x", taken), Ok(()), "{taken:?}");
        }
        for refused in [
            "\0",
            "a\nb",
            "\u{1f}",
            "\u{7f}",
            "\u{9f}",
            "\u{fdd0}",
            "\u{fdef}",
            "\u{fffe}",
            "\u{ffff}",
            "\u{1fffe}",
            "\u{10ffff}",
        ] {
            assert_eq!(
                spelled("x", refused),
                Err(Error::about(Kind::Characters, "x")),
                "{refused:?}"
            );
        }
    }

    #[test]
    fn a_uri_has_a_scheme_and_no_fragment_and_a_reference_may_have_neither() {
        assert_eq!(absolute("x", "https://example.com/s?a"), Ok(()));
        for refused in ["/s", "https://example.com/s#a", "a b"] {
            assert_eq!(absolute("x", refused), Err(Error::about(Kind::Uri, "x")));
        }
        assert_eq!(referenced("x", "/s#a"), Ok(()));
        assert_eq!(referenced("x", "a b"), Err(Error::about(Kind::Uri, "x")));
        assert_eq!(timed("x", "2018-04-05T17:31:00z"), Ok(()));
        assert_eq!(timed("x", "2018-04-05"), Err(Error::about(Kind::Time, "x")));
    }

    #[test]
    fn a_debug_says_the_type_and_never_the_value() {
        assert_eq!(format!("{:?}", Value::from("hunter2")), "Text(7 bytes)");
        assert_eq!(format!("{:?}", Value::from(77)), "Integer");
        assert_eq!(format!("{:?}", Value::from(true)), "Boolean");
    }
}
