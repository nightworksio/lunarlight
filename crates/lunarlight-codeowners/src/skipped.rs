//! A line that is not read, and why.

use lunarlight_said::Message;

use crate::messages;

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

impl Skipped {
    /// `line 4 is skipped: its pattern is longer than is read`.
    fn message(&self) -> Message<'_> {
        messages::skipped(self.line, &self.reason)
    }
}

lunarlight_said::says!(Skipped);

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
    /// GitHub: the pattern holds a `[` with no `\` before it, and GitHub
    /// reads no class.
    Class,
    /// GitHub: the pattern holds a `\` before something GitHub does not read
    /// one before.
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

impl Reason {
    /// Why, with what a stranger wrote escaped, so that nothing in it hides.
    fn message(&self) -> Message<'static> {
        match self {
            Self::TooLong { bytes } => messages::reason_too_long(*bytes),
            Self::TooManyOwners { owners } => messages::reason_too_many_owners(*owners),
            Self::Negated => messages::reason_negated(),
            Self::EscapedComment => messages::reason_escaped_comment(),
            Self::Class => messages::reason_class(),
            Self::Escape => messages::reason_escape(),
            Self::NoPath => messages::reason_no_path(),
            Self::NotAnOwner { word } => {
                messages::reason_not_an_owner(&word.escape_debug().to_string()).into_owned()
            }
            Self::NoOwner => messages::reason_no_owner(),
            Self::UnclosedHeading => messages::reason_unclosed_heading(),
            Self::Replaced { by } => messages::reason_replaced(*by),
            Self::Regex { why } => {
                messages::reason_regex(&why.escape_debug().to_string()).into_owned()
            }
            Self::Compiled { most } => messages::reason_compiled(*most),
            Self::PatternTooLong => messages::reason_pattern_too_long(),
            Self::EndsReading => messages::reason_ends_reading(),
        }
    }
}

lunarlight_said::says!(Reason);

#[cfg(test)]
mod tests;
