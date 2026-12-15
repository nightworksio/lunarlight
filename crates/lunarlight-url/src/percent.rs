//! The percent-encode sets of the URL Standard (section 1.3), and a
//! character written through one.
//!
//! Each set holds every byte past ASCII and every C0 control, so a
//! character outside ASCII is always written as the percent-escapes of its
//! UTF-8 bytes, and an ASCII one as itself unless its set holds it.

use std::fmt::Write as _;

/// A percent-encode set, as which ASCII bytes it holds besides the C0
/// controls and DELETE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Set {
    /// The C0 controls, and every byte past `~`.
    Control,
    /// What a fragment writes escaped: the controls, the space, `"`, `<`,
    /// `>` and `` ` ``.
    Fragment,
    /// What a query writes escaped: the controls, the space, `"`, `#`, `<`
    /// and `>`.
    Query,
    /// What a special URL's query writes escaped: a query's, and `'`.
    SpecialQuery,
    /// What a path writes escaped: a query's, and `?`, `^`, `` ` ``, `{`
    /// and `}`.
    Path,
    /// What a username or a password writes escaped: a path's, and `/`,
    /// `:`, `;`, `=`, `@`, `[` to `^` and `|`.
    Userinfo,
}

impl Set {
    /// Whether the set holds `byte`.
    pub(crate) const fn holds(self, byte: u8) -> bool {
        if byte < 0x20 || byte > 0x7e {
            return true;
        }
        match self {
            Self::Control => false,
            Self::Fragment => matches!(byte, b' ' | b'"' | b'<' | b'>' | b'`'),
            Self::Query => matches!(byte, b' ' | b'"' | b'#' | b'<' | b'>'),
            Self::SpecialQuery => Self::Query.holds(byte) || byte == b'\'',
            Self::Path => {
                Self::Query.holds(byte) || matches!(byte, b'?' | b'^' | b'`' | b'{' | b'}')
            }
            Self::Userinfo => {
                Self::Path.holds(byte)
                    || matches!(byte, b'/' | b':' | b';' | b'=' | b'@' | b'['..=b'^' | b'|')
            }
        }
    }
}

/// `character` written onto `output`: as itself where it is ASCII and the
/// set does not hold it, and otherwise as `%` and two upper-case hex digits
/// for each byte of its UTF-8.
pub(crate) fn encode(output: &mut String, character: char, set: Set) {
    if character.is_ascii() && !set.holds(u8::try_from(character).unwrap_or(0)) {
        output.push(character);
        return;
    }
    let mut bytes = [0; 4];
    for byte in character.encode_utf8(&mut bytes).bytes() {
        // Writing into a `String` cannot fail.
        let _ = write!(output, "%{byte:02X}");
    }
}

/// The bytes `text` writes, each `%` and two hex digits read as the byte
/// they name and anything else as its own bytes, as the URL Standard's
/// percent-decode reads a string (section 1.3).
pub(crate) fn decode(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(byte) = bytes.get(at) {
        let digits = bytes
            .get(at.saturating_add(1)..at.saturating_add(3))
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .filter(|pair| pair.bytes().all(|digit| digit.is_ascii_hexdigit()))
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        if let (b'%', Some(decoded)) = (*byte, digits) {
            output.push(decoded);
            at = at.saturating_add(3);
        } else {
            output.push(*byte);
            at = at.saturating_add(1);
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded(text: &str, set: Set) -> String {
        let mut output = String::new();
        for character in text.chars() {
            encode(&mut output, character, set);
        }
        output
    }

    #[test]
    fn each_set_holds_what_the_standard_lists() {
        let printable: String = (0x20..0x7f).map(char::from).collect();
        assert_eq!(encoded(&printable, Set::Control), printable,);
        assert_eq!(
            encoded(&printable, Set::Fragment),
            "%20!%22#$%&'()*+,-./0123456789:;%3C=%3E?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_%60abcdefghijklmnopqrstuvwxyz{|}~"
        );
        assert_eq!(
            encoded(&printable, Set::Query),
            "%20!%22%23$%&'()*+,-./0123456789:;%3C=%3E?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~"
        );
        assert_eq!(
            encoded(&printable, Set::SpecialQuery),
            "%20!%22%23$%&%27()*+,-./0123456789:;%3C=%3E?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~"
        );
        assert_eq!(
            encoded(&printable, Set::Path),
            "%20!%22%23$%&'()*+,-./0123456789:;%3C=%3E%3F@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]%5E_%60abcdefghijklmnopqrstuvwxyz%7B|%7D~"
        );
        assert_eq!(
            encoded(&printable, Set::Userinfo),
            "%20!%22%23$%&'()*+,-.%2F0123456789%3A%3B%3C%3D%3E%3F%40ABCDEFGHIJKLMNOPQRSTUVWXYZ%5B%5C%5D%5E_%60abcdefghijklmnopqrstuvwxyz%7B%7C%7D~"
        );
    }

    #[test]
    fn a_control_and_a_character_past_ascii_are_always_escaped() {
        assert_eq!(
            encoded("\u{0}\u{1f}\u{7f}\u{e9}\u{1f600}", Set::Control),
            "%00%1F%7F%C3%A9%F0%9F%98%80"
        );
    }

    #[test]
    fn a_percent_that_names_no_byte_is_read_as_itself() {
        assert_eq!(decode("a%41%c3%A9"), b"aA\xc3\xa9");
        assert_eq!(decode("%"), b"%");
        assert_eq!(decode("%4"), b"%4");
        assert_eq!(decode("%zz%4g"), b"%zz%4g");
        assert_eq!(decode("%\u{e9}"), "%\u{e9}".as_bytes());
        assert_eq!(decode(""), b"");
    }
}
