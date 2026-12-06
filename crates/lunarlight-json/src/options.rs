//! How far a reader goes for a document, and how what is added to one is
//! laid out where the document shows no layout of its own.

/// The most a reader takes on: how many bytes, and how deep.
///
/// Reading is linear in the text, so the size bounds the time, and it
/// bounds the memory too: the tree takes some tens of bytes for each value,
/// and the densest text, `[0,0,0,…]`, has a value in every two bytes. The
/// depth is the most arrays and objects within each other. Nothing here
/// recurses, so the depth does not guard the stack; it is there because
/// the code that takes a value from here may recurse over it, as most JSON
/// libraries do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub(crate) bytes: usize,
    pub(crate) depth: usize,
}

impl Limits {
    /// At most `bytes` bytes, with arrays and objects at most `depth` within
    /// each other: `{}` is one deep, `[{}]` two, and `1` none.
    ///
    /// An edit is held to them too: one that would make a text a reader with
    /// these limits refuses is refused instead.
    #[must_use]
    pub const fn new(bytes: usize, depth: usize) -> Self {
        Self { bytes, depth }
    }
}

/// 1 MiB, nested 128 deep.
///
/// A file of translations or settings kept by hand is a few hundred
/// kilobytes at most, and the tree of the densest megabyte takes some tens
/// of megabytes. 128 is the depth most JSON libraries stop at, so whatever
/// reads a value from here next reads it too.
impl Default for Limits {
    fn default() -> Self {
        Self::new(1024 * 1024, 128)
    }
}

/// What an object or array added to a document is indented with, where the
/// document shows no indentation of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Indent {
    /// This many spaces for each level.
    Spaces(usize),
    /// A tab for each level.
    Tab,
}

impl Indent {
    /// What one level is.
    pub(crate) fn text(self) -> String {
        match self {
            Self::Spaces(count) => " ".repeat(count),
            Self::Tab => "\t".to_owned(),
        }
    }
}

/// Two spaces, as most tools write JSON.
impl Default for Indent {
    fn default() -> Self {
        Self::Spaces(2)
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
}

/// What a document is read within, and the layout of what is added to one
/// that shows none.
///
/// A document's own layout always wins: these are used only where it has
/// nothing to follow, such as an object added to a file that is `{}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    pub(crate) limits: Limits,
    pub(crate) indent: Indent,
    pub(crate) line_end: LineEnd,
}

impl Options {
    /// The default [`Limits`], two spaces and `\n`.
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
}

#[cfg(test)]
mod tests;
