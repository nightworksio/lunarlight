//! How much a schema and a check may take on.

/// The most a schema and a check take on. Each bound refuses what passes
/// it, so a hostile schema or document costs what the caller allowed and
/// no more.
///
/// [`Default`] gives the bounds in the constants beside it, which are
/// enough for any schema written by hand and any document a service
/// answers with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
    depth: usize,
    documents: usize,
    schemas: usize,
    pattern: usize,
    nesting: usize,
    work: u64,
}

impl Limits {
    /// The most bytes of each document, a schema or a value checked: a
    /// mebibyte, as `json` reads.
    pub const BYTES: usize = 1024 * 1024;
    /// The most arrays and objects open at once in each document, as `json`
    /// reads.
    pub const DEPTH: usize = 128;
    /// The deepest a caller may set [`Limits::depth`] or
    /// [`Limits::nesting`] to: a schema is read and a value checked a
    /// call for each level, and this many calls fit in the smallest stack
    /// a thread is given, wasm32's among them.
    pub const MOST_DEPTH: usize = 512;
    /// The most documents one schema is read from.
    pub const DOCUMENTS: usize = 256;
    /// The most schemas, `true` and `false` among them, in all the
    /// documents together.
    pub const SCHEMAS: usize = 10_000;
    /// The most instructions one pattern compiles to. A count of
    /// repetitions writes its pattern that many times, so `a{1000}` is a
    /// thousand.
    pub const PATTERN: usize = 2_000;
    /// The most schemas applied within each other in one check: a `$ref`,
    /// an `allOf` and an item each go one deeper.
    pub const NESTING: usize = 256;
    /// The most work one check does, counted as one for each schema
    /// applied; for each pair of values compared, the characters of the
    /// shorter of two strings, the significant digits of the shorter of two
    /// numbers, and one for any other pair; for each member looked up, the
    /// characters of its key; for each keyword a number is held to, its
    /// significant digits; each of these at least one; for each pattern
    /// searched, its instructions, each class counted by its ranges, times
    /// the characters of the text and one; and, where formats are
    /// asserted, the characters of each string held to one and one.
    ///
    /// It is also the most work reading a model does, counted as one for
    /// each schema read, one and its name's and doc's characters for each
    /// field, and for each type read in place, where it is kept and each
    /// time it is written again, one for each type, field, variant and
    /// constant in it and each character of what they are called and say.
    pub const WORK: u64 = 10_000_000;

    /// The default limits.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: Self::BYTES,
            depth: Self::DEPTH,
            documents: Self::DOCUMENTS,
            schemas: Self::SCHEMAS,
            pattern: Self::PATTERN,
            nesting: Self::NESTING,
            work: Self::WORK,
        }
    }

    /// The same limits, reading at most `bytes` bytes of each document.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, reading each document at most `depth` deep, and
    /// never deeper than [`Limits::MOST_DEPTH`].
    #[must_use]
    pub const fn depth(mut self, depth: usize) -> Self {
        self.depth = Self::stacked(depth);
        self
    }

    /// The same limits, reading at most `documents` documents.
    #[must_use]
    pub const fn documents(mut self, documents: usize) -> Self {
        self.documents = documents;
        self
    }

    /// The same limits, reading at most `schemas` schemas.
    #[must_use]
    pub const fn schemas(mut self, schemas: usize) -> Self {
        self.schemas = schemas;
        self
    }

    /// The same limits, compiling each pattern to at most `pattern`
    /// instructions.
    #[must_use]
    pub const fn pattern(mut self, pattern: usize) -> Self {
        self.pattern = pattern;
        self
    }

    /// The same limits, applying at most `nesting` schemas within each
    /// other, and never more than [`Limits::MOST_DEPTH`].
    #[must_use]
    pub const fn nesting(mut self, nesting: usize) -> Self {
        self.nesting = Self::stacked(nesting);
        self
    }

    /// `levels`, or [`Limits::MOST_DEPTH`] where it is more: as deep as
    /// the stack lets a schema be read or a value be checked.
    const fn stacked(levels: usize) -> usize {
        match levels {
            ..=Self::MOST_DEPTH => levels,
            _ => Self::MOST_DEPTH,
        }
    }

    /// The same limits, doing at most `work` work in one check, and in
    /// reading one model.
    #[must_use]
    pub const fn work(mut self, work: u64) -> Self {
        self.work = work;
        self
    }

    /// The most bytes of each document.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The deepest each document is read.
    #[must_use]
    pub const fn most_depth(self) -> usize {
        self.depth
    }

    /// The most documents.
    #[must_use]
    pub const fn most_documents(self) -> usize {
        self.documents
    }

    /// The most schemas.
    #[must_use]
    pub const fn most_schemas(self) -> usize {
        self.schemas
    }

    /// The most instructions of one pattern.
    #[must_use]
    pub const fn most_pattern(self) -> usize {
        self.pattern
    }

    /// The most schemas applied within each other.
    #[must_use]
    pub const fn most_nesting(self) -> usize {
        self.nesting
    }

    /// The most work of one check, and of reading one model.
    #[must_use]
    pub const fn most_work(self) -> u64 {
        self.work
    }

    /// What a check or a model that applies more schemas within each other
    /// than [`Limits::nesting`] is refused for.
    pub(crate) const fn too_deep(self) -> crate::Kind {
        crate::Kind::TooDeep {
            what: crate::Bound::Nesting,
            limit: self.nesting,
        }
    }

    /// The limits `json` reads each document within.
    pub(crate) const fn json(self) -> lunarlight_json::Limits {
        lunarlight_json::Limits::new()
            .bytes(self.bytes)
            .depth(self.depth)
    }
}

/// [`Limits::new`].
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_bound_is_set_alone_and_read_back() {
        let limits = Limits::new()
            .bytes(1)
            .depth(2)
            .documents(3)
            .schemas(4)
            .pattern(5)
            .nesting(6)
            .work(7);
        assert_eq!(limits.most_bytes(), 1);
        assert_eq!(limits.most_depth(), 2);
        assert_eq!(limits.most_documents(), 3);
        assert_eq!(limits.most_schemas(), 4);
        assert_eq!(limits.most_pattern(), 5);
        assert_eq!(limits.most_nesting(), 6);
        assert_eq!(limits.most_work(), 7);
        assert_eq!(limits.json().most_bytes(), 1);
        assert_eq!(limits.json().most_depth(), 2);
    }

    #[test]
    fn the_defaults_are_the_constants() {
        let limits = Limits::default();
        assert_eq!(limits, Limits::new());
        assert_eq!(limits.most_bytes(), 1024 * 1024);
        assert_eq!(limits.most_depth(), 128);
        assert_eq!(limits.most_documents(), 256);
        assert_eq!(limits.most_schemas(), 10_000);
        assert_eq!(limits.most_pattern(), 2_000);
        assert_eq!(limits.most_nesting(), 256);
        assert_eq!(limits.most_work(), 10_000_000);
    }

    #[test]
    fn depth_and_nesting_are_held_below_what_a_stack_holds() {
        let limits = Limits::new().depth(100_000).nesting(100_000);
        assert_eq!(limits.most_depth(), Limits::MOST_DEPTH);
        assert_eq!(limits.most_nesting(), Limits::MOST_DEPTH);
        let at = Limits::new().depth(512).nesting(511);
        assert_eq!((at.most_depth(), at.most_nesting()), (512, 511));
    }
}
