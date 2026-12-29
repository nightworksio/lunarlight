//! How far a reader goes for a document, and how what is added to one is
//! laid out where the document shows no layout of its own.

use lunarlight_lines::{Ends, first_end};

use crate::{Error, Kind};

/// The most a reader takes on: how many bytes, and how deep.
///
/// Reading is linear in the text, so the size bounds the time, and it
/// bounds the memory too: the tree takes some tens of bytes for each value,
/// and the densest text, `[0,0,0,…]`, has a value in every two bytes. The
/// depth is the most arrays and objects within each other: `{}` is one
/// deep, `[{}]` two, and `1` none. Nothing here recurses, so the depth does
/// not guard the stack; it is there because the code that takes a value
/// from here may recurse over it, as most JSON libraries do.
///
/// An edit is held to them too: one that would make a text a reader with
/// these limits refuses is refused instead.
///
/// By default 1 MiB, nested 128 deep. A file of translations or settings
/// kept by hand is a few hundred kilobytes at most, and the tree of the
/// densest megabyte takes some tens of megabytes. 128 is the depth most
/// JSON libraries stop at, so whatever reads a value from here next reads
/// it too.
pub type Limits = lunarlight_lines::Limits<{ 1024 * 1024 }, 128>;

/// The most spaces an [`Indent`] is: what a level of a file kept by hand
/// is indented by is two, four or eight, and an indent read from a settings
/// file or an editor's options is refused past it rather than built, before
/// any limit of an edit is looked at.
pub const MOST_INDENT: usize = 16;

/// What an object or array added to a document is indented with, where the
/// document shows no indentation of its own: a number of spaces, at most
/// [`MOST_INDENT`], or a tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Indent(Step);

/// What one level of an [`Indent`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// This many spaces, at most [`MOST_INDENT`].
    Spaces(usize),
    /// A tab.
    Tab,
}

impl Indent {
    /// A tab for each level.
    pub const TAB: Self = Self(Step::Tab);

    /// `count` spaces for each level.
    ///
    /// ```
    /// use lunarlight_json::{Indent, Kind, LineEnd, MOST_INDENT, New};
    ///
    /// let four = Indent::spaces(4)?;
    /// assert_eq!(New::Array(vec![New::Null]).indented(four, LineEnd::Lf), "[\n    null\n]");
    /// let wide = Indent::spaces(MOST_INDENT + 1).unwrap_err();
    /// assert_eq!(wide.reason(), Kind::TooWide { limit: MOST_INDENT });
    /// # Ok::<(), lunarlight_json::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::TooWide`](crate::Kind::TooWide) where `count` is more than
    /// [`MOST_INDENT`]: a wider one is a mistake, and the widest would ask
    /// the allocator for more than any machine has.
    pub fn spaces(count: usize) -> Result<Self, Error> {
        if count > MOST_INDENT {
            return Err(Error::new(Kind::TooWide { limit: MOST_INDENT }, "", 0));
        }
        Ok(Self(Step::Spaces(count)))
    }

    /// How many spaces each level is, or None for a tab.
    #[must_use]
    pub const fn width(self) -> Option<usize> {
        match self.0 {
            Step::Spaces(count) => Some(count),
            Step::Tab => None,
        }
    }

    /// What one level is.
    pub(crate) fn text(self) -> String {
        match self.0 {
            Step::Spaces(count) => " ".repeat(count),
            Step::Tab => "\t".to_owned(),
        }
    }
}

/// Two spaces, as most tools write JSON.
impl Default for Indent {
    fn default() -> Self {
        Self(Step::Spaces(2))
    }
}

/// How a line of what is added to a document ends, where the document has
/// no line end of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineEnd {
    /// `\n`, as most tools write JSON.
    #[default]
    Lf,
    /// `\r\n`.
    CrLf,
}

impl LineEnd {
    /// The line end itself.
    pub(crate) const fn text(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
        }
    }

    /// The line end `text` is written with, which is that of its first
    /// line, as every editor of a text reads it, or `None` for a text of
    /// one line. A lone `\r` is space between values and no line end a
    /// document is written with.
    pub(crate) fn of(text: &str) -> Option<Self> {
        first_end(text, Ends::Newline).map(|end| match end {
            lunarlight_lines::LineEnd::CrLf => Self::CrLf,
            lunarlight_lines::LineEnd::Lf | lunarlight_lines::LineEnd::Cr => Self::Lf,
        })
    }
}

/// What a document is read within, the layout of what is added to one
/// that shows none, and whether a [`Session`](crate::Session) compacts what
/// it holds.
///
/// A document's own layout always wins: these are used only where it has
/// nothing to follow, such as an object added to a file that is `{}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub(crate) limits: Limits,
    pub(crate) indent: Indent,
    pub(crate) line_end: LineEnd,
    pub(crate) compacts: bool,
}

/// The default [`Limits`], two spaces, `\n`, and a session that compacts.
impl Default for Options {
    fn default() -> Self {
        Self {
            limits: Limits::default(),
            indent: Indent::default(),
            line_end: LineEnd::default(),
            compacts: true,
        }
    }
}

impl Options {
    /// The default [`Limits`], two spaces, `\n`, and a session that
    /// compacts.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// With `limits` in place of the default ones.
    #[must_use]
    pub const fn limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }

    /// With `indent` where the document shows none.
    #[must_use]
    pub const fn indent(self, indent: Indent) -> Self {
        Self { indent, ..self }
    }

    /// With `line_end` where the document has none.
    #[must_use]
    pub const fn line_end(self, line_end: LineEnd) -> Self {
        Self { line_end, ..self }
    }

    /// Whether a [`Session`](crate::Session) compacts what it holds, which
    /// it does unless told not to.
    ///
    /// A session keeps the text it was given and each text an edit wrote.
    /// One that compacts writes its text out once it holds more than
    /// [`COMPACTS_PAST`](crate::COMPACTS_PAST) times as many bytes as the
    /// text is, reads that again, and wipes the rest, so what it holds is
    /// bounded by the text and not by how many edits were made. One that
    /// does not keeps every byte any edit wrote until it is let go of, and
    /// spends no time on reading its text again.
    #[must_use]
    pub const fn compaction(self, compacts: bool) -> Self {
        Self { compacts, ..self }
    }
}

#[cfg(test)]
mod tests;
