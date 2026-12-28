//! Why a text is not a git config file.

use lunarlight_lines::on_line;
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

/// Why a text is not a git config file, and on which line, as git counts
/// them from 1.
///
/// It holds nothing of the file: a config holds the URLs of remotes, a
/// credential in one of them among it, and an error is the thing most
/// often printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Error {
    kind: Kind,
    line: Option<usize>,
}

impl Error {
    /// A refusal of the whole text.
    pub(crate) const fn whole(kind: Kind) -> Self {
        Self { kind, line: None }
    }

    /// A refusal at `line`.
    pub(crate) const fn on(kind: Kind, line: usize) -> Self {
        Self {
            kind,
            line: Some(line),
        }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// The name of what is wrong, as [`Kind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The line it is on, counted from 1, or `None` for a refusal of the
    /// whole text.
    #[must_use]
    pub const fn line(&self) -> Option<usize> {
        self.line
    }
}

impl Error {
    /// `line 2: a value opens a quote its line does not close`.
    fn message(&self) -> Message<'_> {
        match self.line {
            Some(line) => on_line(line, &self.kind),
            None => self.kind.message(),
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    #[test]
    fn each_refusal_has_a_kind_a_line_and_a_message_without_the_text() {
        let cases = [
            (
                Error::whole(Kind::TooLarge { most: 9 }),
                "too_large",
                None,
                "the file is larger than 9 bytes",
            ),
            (
                Error::whole(Kind::TooLarge { most: 1 }),
                "too_large",
                None,
                "the file is larger than 1 byte",
            ),
            (
                Error::on(Kind::Header, 2),
                "header",
                Some(2),
                "line 2: a section's header is not written as git writes one",
            ),
            (
                Error::on(Kind::Key, 3),
                "key",
                Some(3),
                "line 3: a line is not a section's header, a setting or a comment",
            ),
            (
                Error::on(Kind::Escape, 4),
                "escape",
                Some(4),
                "line 4: a value holds a backslash before a character git does not escape",
            ),
            (
                Error::on(Kind::Unclosed, 5),
                "unclosed",
                Some(5),
                "line 5: a value opens a quote its line does not close",
            ),
        ];
        for (error, kind, line, message) in cases {
            assert_eq!(error.kind(), kind);
            assert_eq!(error.reason().name(), kind);
            assert_eq!(error.line(), line);
            assert_eq!(error.to_string(), message);
            assert_eq!(error.reason().said().id(), format!("gitconfig.kind.{kind}"));
        }
        assert_eq!(
            Error::on(Kind::Key, 3).said().json(),
            r#"{"id":"lines.on_line","arguments":{"line":3,"fault":{"id":"gitconfig.kind.key","arguments":{}}}}"#
        );
        assert_eq!(
            Error::whole(Kind::TooLarge { most: 9 }).said().json(),
            r#"{"id":"gitconfig.kind.too_large","arguments":{"most":9}}"#
        );
    }
}
