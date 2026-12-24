//! Where a text's lines are, one after another, without an index.

use std::fmt;
use std::iter::FusedIterator;
use std::ops::Range;

/// Which line ends a text's lines end at.
///
/// `\n` and `\r\n` end a line under both, so a text written on Windows has
/// the lines the same text has anywhere else, and `\r\n` is one line end,
/// never two. What they differ on is a lone `\r`, the line end of classic
/// Mac OS, which some tools count and others read as a character of the
/// line. A position agrees with the tool it is shown beside only when both
/// count the same ends, so the caller says which.
///
/// No other character ends a line, `U+2028`, `U+2029` and `U+0085`
/// included: the Language Server Protocol counts none of them, so an
/// editor's line numbers do not either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Ends {
    /// `\n`, `\r\n` and a lone `\r`. These are the ends the Language Server
    /// Protocol and `CommonMark` count, so a line is the one an editor shows
    /// and a Markdown parser reads.
    #[default]
    All,
    /// `\n`, and `\r\n` as one. A lone `\r` is a character of its line.
    /// These are the ends compilers, tree-sitter, `git` and `wc -l` count,
    /// so a line is the one a parser built on them reports.
    Newline,
}

impl Ends {
    /// Whether `byte` ends a line, or begins the `\r\n` that does.
    const fn at(self, byte: u8) -> bool {
        match self {
            Self::All => matches!(byte, b'\n' | b'\r'),
            Self::Newline => byte == b'\n',
        }
    }

    /// Where the content of the line `whole` ends: before the line end it
    /// ends in, if it ends in one.
    pub(crate) fn content_end(self, text: &[u8], whole: &Range<usize>) -> usize {
        let bytes = text.get(whole.clone()).unwrap_or_default();
        let content = match bytes.strip_suffix(b"\n") {
            Some(before) => before.strip_suffix(b"\r").unwrap_or(before),
            None if self == Self::All => bytes.strip_suffix(b"\r").unwrap_or(bytes),
            None => bytes,
        };
        // The content is a part of the line, which is a part of the text.
        whole.start.saturating_add(content.len())
    }
}

/// The line end a line ends in.
///
/// A file kept by hand has one, and a line added to it is written with the
/// same, so that an edit changes the lines it means to and no other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LineEnd {
    /// `\n`, the line end of a text that shows none.
    #[default]
    Lf,
    /// `\r\n`.
    CrLf,
    /// A lone `\r`, which only [`Ends::All`] reads as a line end.
    Cr,
}

impl LineEnd {
    /// The line end itself.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
            Self::Cr => "\r",
        }
    }

    /// Its name, the word a vector expects: `lf`, `crlf` or `cr`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Lf => "lf",
            Self::CrLf => "crlf",
            Self::Cr => "cr",
        }
    }
}

/// The line end the first line of `text` ends in, as `ends` ends it, or
/// `None` for a text of one line.
///
/// This is the one answer to which line end a text is written with, for
/// every editor that adds a line to one. A text whose lines end in more
/// than one way is written with its first, which a reader sees without
/// reading the rest and which stays the answer however much is added below
/// it. A text of one line shows none, and the caller says what it is given:
/// [`LineEnd`]'s default is `\n`.
///
/// Under [`Ends::Newline`] a lone `\r` is a character of its line, so the
/// answer is never [`LineEnd::Cr`], and a `\r` just before the first `\n`
/// is that line end's own.
///
/// ```
/// use lunarlight_lines::{Ends, LineEnd, first_end};
///
/// assert_eq!(first_end("a\nb\r\n", Ends::Newline), Some(LineEnd::Lf));
/// assert_eq!(first_end("a\rb\r\n", Ends::Newline), Some(LineEnd::CrLf));
/// assert_eq!(first_end("a\rb\r\n", Ends::All), Some(LineEnd::Cr));
/// assert_eq!(first_end("a", Ends::All).unwrap_or_default().text(), "\n");
/// ```
#[must_use]
pub fn first_end(text: &str, ends: Ends) -> Option<LineEnd> {
    // The first line's end is what its whole has past its content.
    let end = split(text, ends)
        .next()
        .and_then(|first| text.as_bytes().get(first.content.end..first.whole.end));
    match end {
        Some(b"\n") => Some(LineEnd::Lf),
        Some(b"\r\n") => Some(LineEnd::CrLf),
        Some(b"\r") => Some(LineEnd::Cr),
        // The last line of a text, which is its first where it has one, ends
        // in nothing.
        _ => None,
    }
}

/// One line of a text: its number, and its bytes with and without the
/// line end.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Line {
    /// Its number, from 1.
    pub number: usize,
    /// Its bytes without its line end: what an editor shows as the line.
    pub content: Range<usize>,
    /// Its bytes with its line end. The next line starts where this ends.
    /// The last line has no line end, so for it the two are the same.
    pub whole: Range<usize>,
}

/// The lines of `text`, first to last, as `ends` ends them.
///
/// A text has one line more than it has line ends: an empty text is one
/// empty line, and a text that ends in a line end has an empty last line
/// after it, where an editor puts the cursor at its end.
///
/// For a text asked about more than once, [`Lines`](crate::Lines) finds a
/// line without walking the ones before it.
///
/// ```
/// use lunarlight_lines::{Ends, split};
///
/// let lines: Vec<_> = split("a\r\nb\rc\n", Ends::All).map(|line| line.content).collect();
/// assert_eq!(lines, [0..1, 3..4, 5..6, 7..7]);
/// ```
#[must_use]
pub const fn split(text: &str, ends: Ends) -> Split<'_> {
    Split {
        text: text.as_bytes(),
        ends,
        next: Some(0),
        number: 1,
    }
}

/// The line `offset` bytes into `text` is on, counted from 1, as `ends`
/// ends them, without building an index.
///
/// A line end is on the line it ends. A byte inside a character is on the
/// character's line. An offset past the end of the text is on the last
/// line, where the text ends: an error found where a text stops short is
/// shown there.
///
/// It reads the text up to the offset, so it is for one question about a
/// text. [`Lines::line_of`](crate::Lines::line_of) answers many.
///
/// ```
/// use lunarlight_lines::{Ends, line_of};
///
/// assert_eq!(line_of("a\nb\rc", Ends::All, 4), 3);
/// assert_eq!(line_of("a\nb\rc", Ends::Newline, 4), 2);
/// assert_eq!(line_of("a\nb\rc", Ends::Newline, 99), 2);
/// ```
#[must_use]
pub fn line_of(text: &str, ends: Ends, offset: usize) -> usize {
    line_in(text.as_bytes(), ends, offset)
}

/// [`line_of`] in bytes that need not all be UTF-8.
///
/// A line end is a byte of ASCII, which UTF-8 never puts inside a
/// character, so a line ends where it does whatever the bytes around it
/// are: an editor shows a byte that is no text as a character of its own,
/// and its line ends where they are.
pub(crate) fn line_in(bytes: &[u8], ends: Ends, offset: usize) -> usize {
    let ended = |line: &Line| line.content.end < line.whole.end && line.whole.end <= offset;
    let lines = Split {
        text: bytes,
        ends,
        next: Some(0),
        number: 1,
    };
    // There are fewer lines than bytes, so one more is never past `usize`.
    lines.take_while(ended).count().saturating_add(1)
}

/// The lines of a text, from [`split`].
///
/// Each line takes at least a byte off what is left, or is the last, so
/// the lines come to an end whatever the text is.
#[derive(Clone)]
pub struct Split<'text> {
    text: &'text [u8],
    ends: Ends,
    /// Where the next line starts, or `None` once the last line is given.
    next: Option<usize>,
    number: usize,
}

impl Iterator for Split<'_> {
    type Item = Line;

    fn next(&mut self) -> Option<Line> {
        let start = self.next?;
        let rest = self.text.get(start..).unwrap_or_default();
        let ends = self.ends;
        let end = match rest.iter().position(|byte| ends.at(*byte)) {
            None => {
                self.next = None;
                self.text.len()
            }
            Some(at) => {
                // Every offset here is inside the text, or just past it,
                // and a text in memory is shorter than `usize::MAX`.
                let end = start.saturating_add(at);
                let crlf = rest.get(at..at.saturating_add(2)) == Some(b"\r\n");
                let end = end.saturating_add(if crlf { 2 } else { 1 });
                self.next = Some(end);
                end
            }
        };
        let whole = start..end;
        let line = Line {
            number: self.number,
            content: start..ends.content_end(self.text, &whole),
            whole,
        };
        self.number = self.number.saturating_add(1);
        Some(line)
    }
}

impl FusedIterator for Split<'_> {}

/// Says how far the lines have come and never what the text says: a text
/// may hold anything its author wrote, a credential included.
impl fmt::Debug for Split<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Split")
            .field("bytes", &self.text.len())
            .field("ends", &self.ends)
            .field("next", &self.next)
            .field("number", &self.number)
            .finish()
    }
}

#[cfg(test)]
mod tests;
