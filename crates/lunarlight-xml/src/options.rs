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

/// What a reader does with a reference to an entity XML does not define,
/// such as `&nbsp;` or `&copy;`.
///
/// XML defines five entities; any other has to be declared by a document
/// type, which is never read. Strictly, such a reference is an error. A
/// document from a careless writer, an RSS feed most often, is full of
/// HTML's names, and a reader that has to take it anyway can choose what
/// they say. Nothing a document declares is read either way, so nothing
/// expands: a reference kept says what it is written in, and one of HTML's
/// names says at most two characters.
///
/// Only a reference written as one, `&` and a name and `;`, is read this
/// way. A `&` that starts no reference, and a character reference that
/// names a character XML does not allow, are refused whatever this says.
///
/// `Html` is there with the `html` feature, so a match on
/// this is never exhaustive: a crate that turns the feature on would
/// otherwise break every other crate's match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Entities {
    /// Every such reference is an error of kind
    /// [`Entity`](crate::Kind::Entity).
    #[default]
    Refused,
    /// Each one is text, saying what it is written in: `&nbsp;` says
    /// `&nbsp;`, its `&` as a character of its own.
    Kept,
    /// One of HTML's names says what it says in HTML, `&hellip;` `…` and
    /// `&nbsp;` a no-break space, and any other is kept, as with
    /// [`Kept`](Self::Kept). The names are matched with their case, as HTML
    /// matches them, and only written whole with their `;`. With the
    /// `html` feature.
    #[cfg(feature = "html")]
    Html,
}

/// The limits a reader holds a document to, and what it passes over.
///
/// Everything a reader builds is a bounded multiple of the text it is
/// given, because nothing in a document expands. That multiple is large for
/// a tree: see [`nodes`](Self::nodes). The depth is the one limit every
/// caller sets: a tree is let go of one call deeper for each element
/// within another, so a document nested without end would overflow the
/// stack, and only the caller knows how much stack it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub(crate) depth: usize,
    pub(crate) text: usize,
    pub(crate) nodes: usize,
    pub(crate) doctype: Doctype,
    pub(crate) entities: Entities,
    pub(crate) lenient: bool,
    #[cfg(feature = "html")]
    pub(crate) html: bool,
    #[cfg(feature = "html")]
    pub(crate) flat: bool,
}

impl Options {
    /// Elements nest at most `depth` deep, the root counting as one and an
    /// empty element as one more than its parent; `flat`
    /// HTML puts one that holds no element a level past it. 128 holds
    /// every document written by hand or by a tool, and takes little of a
    /// thread's stack.
    #[must_use]
    pub const fn new(depth: usize) -> Self {
        Self {
            depth,
            text: usize::MAX,
            nodes: usize::MAX,
            doctype: Doctype::Refused,
            entities: Entities::Refused,
            lenient: false,
            #[cfg(feature = "html")]
            html: false,
            #[cfg(feature = "html")]
            flat: false,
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

    /// A document holds at most `most` nodes: each element, text, CDATA
    /// section, comment, instruction and document type counts as one, those
    /// before and after the root element too, and an attribute is a part of
    /// its element's tag. A reader counts them as it gives them, so a caller
    /// that reads events and builds no tree is held to the same number.
    ///
    /// A node in a tree takes far more than the bytes it is written in: an
    /// empty element, `<a/>`, is four bytes of text and up to 128 of tree
    /// on a 64-bit target, so a tree is up to 32 times its text, and twice
    /// that while the vector it is held in grows. A caller that bounds the
    /// bytes it reads and holds the tree bounds the nodes too. Unlimited
    /// unless set, as the text an element holds is: only the caller knows
    /// how much memory it has.
    #[must_use]
    pub const fn nodes(self, most: usize) -> Self {
        Self {
            nodes: most,
            ..self
        }
    }

    /// What is done with a document type. [`Doctype::Refused`] unless set.
    /// HTML's document type declares nothing, so in HTML every one is read
    /// and given, whatever this says.
    #[must_use]
    pub const fn doctype(self, doctype: Doctype) -> Self {
        Self { doctype, ..self }
    }

    /// What a reference to an entity XML does not define says.
    /// [`Entities::Refused`] unless set. HTML reads every reference by its
    /// own rules, so in HTML this changes nothing.
    #[must_use]
    pub const fn entities(self, entities: Entities) -> Self {
        Self { entities, ..self }
    }

    /// Two things careless writers do are read, which XML allows neither of:
    /// white space before the XML declaration, and `--` within a comment,
    /// which ends at the first `-->` all the same. Each is refused unless
    /// this is set.
    ///
    /// A document a stranger publishes, a feed or a sitemap, often has one of
    /// them, and a reader that has to take it anyway reads it as every other
    /// that does: neither says anything of the document. Everything else
    /// that is not XML is refused all the same. In HTML both are read as
    /// HTML reads them, so there this changes nothing.
    #[must_use]
    pub const fn lenient(self) -> Self {
        Self {
            lenient: true,
            ..self
        }
    }

    /// The same as [`lenient`](Self::lenient).
    #[must_use]
    pub const fn dashed_comments(self) -> Self {
        self.lenient()
    }

    /// The text is read as HTML, as WHATWG's tokenizer reads it, rather
    /// than as XML. The depth and the text an element holds are limited as
    /// they are for XML. Memory and time are linear in the text: the
    /// elements open keep what a tag asks of them, which element it ends
    /// and which rules apply to it, as each opens and closes, so no tag
    /// walks back over them.
    ///
    /// The reader gives HTML's tokens with the ends HTML implies, not the
    /// tree a browser builds: see [`Reader`](crate::Reader) for what that
    /// leaves out.
    ///
    /// With the `html` feature, which is off by default: HTML's tokenizer
    /// and its named references are most of what this crate weighs, and a
    /// reader of XML alone carries neither.
    #[cfg(feature = "html")]
    #[must_use]
    pub const fn html(self) -> Self {
        Self { html: true, ..self }
    }

    /// In HTML, an element that would nest deeper than the depth is read
    /// beside the elements at the depth rather than refused, as a browser
    /// puts what it reads past its own depth beside the deepest element:
    /// its start is given with its end straight after, and what it holds
    /// follows it, in the element it is in. A `script`, a `style`, a
    /// `title` or another element whose text is raw holds that text, one
    /// token that nests nothing, before its end. An end tag ends what it
    /// would end were the elements read beside others never opened, and
    /// is stray where that is nothing.
    ///
    /// Such an element is in the deepest, one deeper than the depth, but
    /// holds no element, so nothing nests deeper, and no document is
    /// refused for its depth: a caller that wants every word of a page,
    /// however it is nested, reads it all in time linear in the text. XML is refused past the depth whatever this says, since
    /// an element read beside another would end at another element's end
    /// tag, which XML does not allow.
    #[cfg(feature = "html")]
    #[must_use]
    pub const fn flat(self) -> Self {
        Self { flat: true, ..self }
    }
}
