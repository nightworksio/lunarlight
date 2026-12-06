//! How far a reader goes for a document, and whether it reads XML or HTML.

/// What a reader does with a document type, `<!DOCTYPE …>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Doctype {
    /// Every document type is refused. What one declares could make a small
    /// document large, or name a file or an address to fetch.
    #[default]
    Refused,
    /// One that only names its definition and declares nothing, as every
    /// property list does, is passed over before the root element. Its
    /// definition is never fetched or read. One with declarations of its own,
    /// between `[` and `]`, is refused, and so is a second one.
    Named,
}

/// The limits a reader holds a document to, and what it passes over.
///
/// Everything a reader builds is a bounded multiple of the text it is
/// given, because nothing in a document expands. The depth is the one limit
/// every caller sets: a tree is let go of one call deeper for each element
/// within another, so a document nested without end would overflow the
/// stack, and only the caller knows how much stack it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub(crate) depth: usize,
    pub(crate) text: usize,
    pub(crate) doctype: Doctype,
    pub(crate) html: bool,
}

impl Options {
    /// Elements nest at most `depth` deep, the root counting as one and an
    /// empty element as one more than its parent. 128 holds every document
    /// written by hand or by a tool, and takes little of a thread's stack.
    #[must_use]
    pub const fn new(depth: usize) -> Self {
        Self {
            depth,
            text: usize::MAX,
            doctype: Doctype::Refused,
            html: false,
        }
    }

    /// An element holds at most `most` bytes of text directly, its
    /// references read, its CDATA included and the text of the elements in
    /// it not. Unlimited unless set: a field of a known format can say how
    /// long it may be, and a document in general cannot.
    #[must_use]
    pub const fn text(self, most: usize) -> Self {
        Self { text: most, ..self }
    }

    /// What is done with a document type. [`Doctype::Refused`] unless set.
    /// HTML's document type declares nothing, so in HTML every one is read
    /// and given, whatever this says.
    #[must_use]
    pub const fn doctype(self, doctype: Doctype) -> Self {
        Self { doctype, ..self }
    }

    /// The text is read as HTML, as WHATWG's tokenizer reads it, rather
    /// than as XML. The depth and the text an element holds are limited as
    /// they are for XML. Memory is linear in the text; time is linear in the
    /// text times the depth, since a tag may look through every element
    /// open to find what it ends.
    ///
    /// The reader gives HTML's tokens with the ends HTML implies, not the
    /// tree a browser builds: see [`Reader`](crate::Reader) for what that
    /// leaves out.
    #[must_use]
    pub const fn html(self) -> Self {
        Self { html: true, ..self }
    }
}
