//! A line that is not read, and why.

use std::fmt;

/// A line of the file that gives no owner, and why.
///
/// A skipped line matches no path, so on GitHub and GitLab the matching
/// line before it decides instead, which is what the forge does with a
/// line it skips.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Skipped {
    line: usize,
    reason: Reason,
}

impl Skipped {
    pub(crate) const fn new(line: usize, reason: Reason) -> Self {
        Self { line, reason }
    }

    /// The line's number, from 1.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// Why it is skipped.
    #[must_use]
    pub const fn reason(&self) -> &Reason {
        &self.reason
    }
}

impl fmt::Display for Skipped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {} is skipped: {}", self.line, self.reason)
    }
}

/// Why a line is skipped.
///
/// A reason quotes at most an owner the line writes or a regular
/// expression's complaint, never the pattern, so a line's reason can be
/// shown beside its number.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// The line is longer than [`Limits::line_bytes`](crate::Limits::line_bytes).
    TooLong {
        /// How long it is, in bytes.
        bytes: usize,
    },
    /// The line names more owners than [`Limits::owners`](crate::Limits::owners).
    TooManyOwners {
        /// How many it names.
        owners: usize,
    },
    /// GitHub: the pattern starts with `!`, which GitHub does not read.
    Negated,
    /// GitHub: the pattern starts with `\#`, which GitHub does not read as
    /// an escaped `#`.
    EscapedComment,
    /// GitHub: the pattern holds `[`, and GitHub reads no class.
    Class,
    /// GitHub: the pattern holds `\`, and GitHub reads no escape.
    Escape,
    /// GitHub: the pattern names no path, as `/` alone does, or holds an
    /// empty segment, `//`.
    NoPath,
    /// GitHub: a word after the pattern is no `@login`, `@org/team` or
    /// email address, and GitHub skips the whole line.
    NotAnOwner {
        /// The word, as the line writes it.
        word: String,
    },
    /// Forgejo: the line names no owner Forgejo reads, and Forgejo skips a
    /// rule with none.
    NoOwner,
    /// GitLab: the line opens a section heading with `[` or `^[` and never
    /// closes it, so GitLab reads it as nothing, and the entries after it
    /// belong to the section before it.
    UnclosedHeading,
    /// GitLab: a later entry of the same section writes the same pattern,
    /// and GitLab keeps only the last.
    Replaced {
        /// The number of the line that replaces it.
        by: usize,
    },
    /// Forgejo: the pattern is no regular expression this reader compiles,
    /// as Go reads one.
    Regex {
        /// What is wrong with it.
        why: String,
    },
    /// Forgejo: the expression compiles to more than
    /// [`Limits::compiled_line`](crate::Limits::compiled_line).
    Compiled {
        /// The most bytes it may compile to.
        most: usize,
    },
    /// The pattern is longer than
    /// [`Limits::pattern_bytes`](crate::Limits::pattern_bytes), or, read
    /// as a glob, longer than a glob holds.
    PatternTooLong,
    /// Forgejo: the line is 64 KiB or longer, at which Forgejo stops
    /// reading the file: this line and every line after it are not read.
    EndsReading,
}

impl Reason {
    /// The reason's kind, in `snake_case`: what a caller matches on and
    /// what a vector expects.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::TooLong { .. } => "too_long",
            Self::TooManyOwners { .. } => "too_many_owners",
            Self::Negated => "negated",
            Self::EscapedComment => "escaped_comment",
            Self::Class => "class",
            Self::Escape => "escape",
            Self::NoPath => "no_path",
            Self::NotAnOwner { .. } => "not_an_owner",
            Self::NoOwner => "no_owner",
            Self::UnclosedHeading => "unclosed_heading",
            Self::Replaced { .. } => "replaced",
            Self::Regex { .. } => "regex",
            Self::Compiled { .. } => "compiled",
            Self::PatternTooLong => "pattern_too_long",
            Self::EndsReading => "ends_reading",
        }
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong { bytes: 1 } => f.write_str("it is 1 byte long, more than is read"),
            Self::TooLong { bytes } => write!(f, "it is {bytes} bytes long, more than is read"),
            Self::TooManyOwners { owners: 1 } => {
                f.write_str("it names 1 owner, more than are read")
            }
            Self::TooManyOwners { owners } => {
                write!(f, "it names {owners} owners, more than are read")
            }
            Self::Negated => f.write_str("GitHub does not read a pattern starting with `!`"),
            Self::EscapedComment => {
                f.write_str("GitHub does not read a pattern starting with `\\#`")
            }
            Self::Class => f.write_str("GitHub does not read `[ ]` in a pattern"),
            Self::Escape => f.write_str("GitHub does not read `\\` in a pattern"),
            Self::NoPath => f.write_str("the pattern names no path, or holds `//`"),
            Self::NotAnOwner { word } => write!(
                f,
                "`{}` is no owner GitHub reads: write @login, @org/team or an email address",
                word.escape_debug()
            ),
            Self::NoOwner => f.write_str("it names no owner Forgejo reads"),
            Self::UnclosedHeading => f.write_str("its section heading never closes with `]`"),
            Self::Replaced { by } => write!(
                f,
                "line {by} writes the same pattern in the same section, and GitLab keeps only the last"
            ),
            Self::Regex { why } => write!(
                f,
                "its pattern is no regular expression that is read: {}",
                why.escape_debug()
            ),
            Self::Compiled { most: 1 } => f.write_str("its pattern compiles to more than 1 byte"),
            Self::Compiled { most } => {
                write!(f, "its pattern compiles to more than {most} bytes")
            }
            Self::PatternTooLong => f.write_str("its pattern is longer than is read"),
            Self::EndsReading => f.write_str(
                "it is 64 KiB or longer, and Forgejo reads neither it nor any line after it",
            ),
        }
    }
}

#[cfg(test)]
mod tests;
