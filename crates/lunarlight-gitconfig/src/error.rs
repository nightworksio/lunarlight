//! Why a text is not a git config file.

use lunarlight_lines::{Ends, Reason, Refusal};
use lunarlight_said::Message;

use crate::messages;

/// What is wrong with a text read as a git config file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The text is longer than `most` bytes.
    TooLarge {
        /// The most bytes a file may have.
        most: usize,
    },
    /// A section's header is not written as git writes one: `[section]`,
    /// `[section "subsection"]` or `[section.subsection]`, closed on its
    /// line.
    Header,
    /// A line starts with what no name of a setting starts with, or a name
    /// is followed by something other than `=` or the line's end.
    Key,
    /// A value holds a `\` before a character git gives no meaning after
    /// one.
    Escape,
    /// A value opens a quote that its line does not close.
    Unclosed,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "too_large",
            Self::Header => "header",
            Self::Key => "key",
            Self::Escape => "escape",
            Self::Unclosed => "unclosed",
        }
    }
}

impl Kind {
    fn message(self) -> Message<'static> {
        match self {
            Self::TooLarge { most } => messages::kind_too_large(most),
            Self::Header => messages::kind_header(),
            Self::Key => messages::kind_key(),
            Self::Escape => messages::kind_escape(),
            Self::Unclosed => messages::kind_unclosed(),
        }
    }
}

lunarlight_said::says!(Kind);

/// A line ends at `\n`, and `\r\n` is one end, as git counts lines; a lone
/// `\r` is a character of its line.
impl Reason for Kind {
    const ENDS: Ends = Ends::Newline;

    fn name(self) -> &'static str {
        Self::name(self)
    }
}

/// Why a text is not a git config file, and where:
/// `line 2: a value opens a quote its line does not close`.
///
/// [`at`](Refusal::at) is the last byte read when the reader stopped, the
/// `\r` of a `\r\n`, counted in the text given, a byte order mark
/// included; a text past its bytes is refused at the first byte past them.
/// It holds nothing of the file: a config holds the URLs of remotes, a
/// credential in one of them among it, and an error is the thing most
/// often printed.
pub type Error = Refusal<Kind>;

#[cfg(test)]
mod tests {
    use lunarlight_lines::Place;
    use lunarlight_said::Says as _;

    use super::*;

    fn at(kind: Kind, offset: usize, line: usize) -> Error {
        Error::on(kind, Place::at(offset, line))
    }

    #[test]
    fn each_refusal_has_a_kind_a_place_and_a_message_without_the_text() {
        let cases = [
            (
                at(Kind::TooLarge { most: 9 }, 9, 2),
                "too_large",
                "line 2: the file is larger than 9 bytes",
            ),
            (
                at(Kind::TooLarge { most: 1 }, 1, 1),
                "too_large",
                "line 1: the file is larger than 1 byte",
            ),
            (
                at(Kind::Header, 7, 2),
                "header",
                "line 2: a section's header is not written as git writes one",
            ),
            (
                at(Kind::Key, 8, 3),
                "key",
                "line 3: a line is not a section's header, a setting or a comment",
            ),
            (
                at(Kind::Escape, 9, 4),
                "escape",
                "line 4: a value holds a backslash before a character git does not escape",
            ),
            (
                at(Kind::Unclosed, 10, 5),
                "unclosed",
                "line 5: a value opens a quote its line does not close",
            ),
        ];
        for (error, kind, message) in cases {
            assert_eq!(error.kind(), kind);
            assert_eq!(<Kind as Reason>::name(error.reason()), kind);
            assert_eq!(error.to_string(), message);
            assert_eq!(error.reason().said().id(), format!("gitconfig.kind.{kind}"));
        }
        assert_eq!(
            at(Kind::Key, 8, 3).said().json(),
            r#"{"id":"lines.on_line","arguments":{"line":3,"fault":{"id":"gitconfig.kind.key","arguments":{}}}}"#
        );
        assert_eq!(
            Kind::TooLarge { most: 9 }.said().json(),
            r#"{"id":"gitconfig.kind.too_large","arguments":{"most":9}}"#
        );
    }

    #[test]
    fn a_line_is_counted_as_git_counts_it() {
        assert_eq!(Kind::ENDS, Ends::Newline);
        assert_eq!(Error::new(Kind::Key, "a\r\r\nb", 4).line(), 2);
        assert_eq!(Error::new(Kind::Key, "a\rb", 2).line(), 1);
    }
}
