//! What an archive is read within.

/// Which names an archive may give its entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Names {
    /// UTF-8 alone. Any other refuses the archive, by
    /// [`Kind::NotText`](crate::Kind::NotText).
    #[default]
    Text,
    /// Any bytes a Unix file system takes, for an archive that gives back
    /// what was on one. Each is held to every other rule of a path, and one
    /// that is no text is told by
    /// [`Head::path_bytes`](crate::Head::path_bytes) alone.
    Bytes,
}

/// What is done with an entry that is neither a file nor a directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Others {
    /// It refuses the archive, as [`Kind::Unsupported`](crate::Kind::Unsupported),
    /// so nobody takes one for the empty file it looks like.
    #[default]
    Refused,
    /// It is told as an entry of its [`kind`](crate::EntryKind), with its
    /// path and nothing it holds. An entry whose path leaves the directory
    /// refuses the archive all the same.
    Told,
}

/// What an archive is read within: how many entries, how many bytes in one
/// and in all of them, and how long and how deep a path.
///
/// An archive says of itself how much it holds, and a hostile one says
/// little and holds much, or names a path as deep as the file system
/// allows. Each bound is refused by a kind of its own, before what breaks
/// it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    entries: usize,
    entry_bytes: u64,
    total_bytes: u64,
    path_bytes: usize,
    depth: usize,
    header_bytes: u64,
    names: Names,
    others: Others,
}

impl Limits {
    /// The most entries read where the caller names no other bound: more
    /// than a source tree or a release holds.
    pub const ENTRIES: usize = 65_536;

    /// The most bytes of one entry read where the caller names no other
    /// bound: a gibibyte.
    pub const ENTRY_BYTES: u64 = 1 << 30;

    /// The most bytes of all entries together read where the caller names
    /// no other bound: a gibibyte.
    pub const TOTAL_BYTES: u64 = 1 << 30;

    /// The most bytes of a path read where the caller names no other
    /// bound: the longest path Linux takes.
    pub const PATH_BYTES: usize = 4096;

    /// The most segments of a path read where the caller names no other
    /// bound.
    pub const DEPTH: usize = 64;

    /// The most bytes of one header's that says more of the entry after it
    /// read where the caller names no other bound: a mebibyte. They are held
    /// whole, in a stream too, and a path is the longest thing they say.
    pub const HEADER_BYTES: u64 = 1 << 20;

    /// The reader's own limits, each the constant of its name.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Self::ENTRIES,
            entry_bytes: Self::ENTRY_BYTES,
            total_bytes: Self::TOTAL_BYTES,
            path_bytes: Self::PATH_BYTES,
            depth: Self::DEPTH,
            header_bytes: Self::HEADER_BYTES,
            names: Names::Text,
            others: Others::Refused,
        }
    }

    /// The same limits, reading at most `most` entries.
    #[must_use]
    pub const fn entries(mut self, most: usize) -> Self {
        self.entries = most;
        self
    }

    /// The same limits, reading at most `most` bytes of one entry.
    #[must_use]
    pub const fn entry_bytes(mut self, most: u64) -> Self {
        self.entry_bytes = most;
        self
    }

    /// The same limits, reading at most `most` bytes of all entries
    /// together, those a header before an entry holds among them.
    #[must_use]
    pub const fn total_bytes(mut self, most: u64) -> Self {
        self.total_bytes = most;
        self
    }

    /// The same limits, reading a path of at most `most` bytes.
    #[must_use]
    pub const fn path_bytes(mut self, most: usize) -> Self {
        self.path_bytes = most;
        self
    }

    /// The same limits, reading a path of at most `most` segments.
    #[must_use]
    pub const fn depth(mut self, most: usize) -> Self {
        self.depth = most;
        self
    }

    /// The same limits, reading at most `most` bytes of one header that says
    /// more of the entry after it. One is held to the bound on an entry too.
    #[must_use]
    pub const fn header_bytes(mut self, most: u64) -> Self {
        self.header_bytes = most;
        self
    }

    /// The same limits, reading the names that `names` says.
    #[must_use]
    pub const fn names(mut self, names: Names) -> Self {
        self.names = names;
        self
    }

    /// The same limits, with `others` done with an entry that is neither a
    /// file nor a directory.
    #[must_use]
    pub const fn others(mut self, others: Others) -> Self {
        self.others = others;
        self
    }

    /// The most entries that are read.
    #[must_use]
    pub const fn most_entries(self) -> usize {
        self.entries
    }

    /// The most bytes of one entry that are read.
    #[must_use]
    pub const fn most_entry_bytes(self) -> u64 {
        self.entry_bytes
    }

    /// The most bytes of all entries together that are read.
    #[must_use]
    pub const fn most_total_bytes(self) -> u64 {
        self.total_bytes
    }

    /// The most bytes of a path that are read.
    #[must_use]
    pub const fn most_path_bytes(self) -> usize {
        self.path_bytes
    }

    /// The most segments of a path that are read.
    #[must_use]
    pub const fn most_depth(self) -> usize {
        self.depth
    }

    /// The most bytes of one header that says more of an entry that are read:
    /// the less of the bound on one and that on an entry.
    #[must_use]
    pub const fn most_header_bytes(self) -> u64 {
        match self.entry_bytes.checked_sub(self.header_bytes) {
            Some(_) => self.header_bytes,
            None => self.entry_bytes,
        }
    }

    /// Which names are read.
    #[must_use]
    pub const fn which_names(self) -> Names {
        self.names
    }

    /// What is done with an entry that is neither a file nor a directory.
    #[must_use]
    pub const fn which_others(self) -> Others {
        self.others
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

    /// Every bound of `limits`, in the order they are declared.
    fn all(limits: Limits) -> (usize, u64, u64, usize, usize) {
        (
            limits.most_entries(),
            limits.most_entry_bytes(),
            limits.most_total_bytes(),
            limits.most_path_bytes(),
            limits.most_depth(),
        )
    }

    #[test]
    fn the_reader_s_own_limits_are_the_constants() {
        assert_eq!(Limits::default(), Limits::new());
        assert_eq!(
            all(Limits::new()),
            (65_536, 1_073_741_824, 1_073_741_824, 4096, 64)
        );
    }

    #[test]
    fn each_limit_is_set_by_its_name_and_leaves_the_others() {
        let own = all(Limits::new());
        assert_eq!(
            all(Limits::new().entries(1)),
            (1, own.1, own.2, own.3, own.4)
        );
        assert_eq!(
            all(Limits::new().entry_bytes(2)),
            (own.0, 2, own.2, own.3, own.4)
        );
        assert_eq!(
            all(Limits::new().total_bytes(3)),
            (own.0, own.1, 3, own.3, own.4)
        );
        assert_eq!(
            all(Limits::new().path_bytes(4)),
            (own.0, own.1, own.2, 4, own.4)
        );
        assert_eq!(all(Limits::new().depth(5)), (own.0, own.1, own.2, own.3, 5));
    }

    #[test]
    fn a_header_holds_no_more_than_an_entry_and_a_name_is_text_unless_it_is_said() {
        let own = Limits::new();
        assert_eq!(own.most_header_bytes(), 1_048_576);
        assert_eq!(own.header_bytes(7).most_header_bytes(), 7);
        assert_eq!(own.entry_bytes(7).most_header_bytes(), 7);
        assert_eq!(all(own.header_bytes(7)), all(own));
        assert_eq!(own.which_names(), Names::Text);
        let any = own.names(Names::Bytes);
        assert_eq!(any.which_names(), Names::Bytes);
        assert_eq!(all(any), all(own));
        assert_eq!(own.which_others(), Others::Refused);
        let told = own.others(Others::Told);
        assert_eq!(told.which_others(), Others::Told);
        assert_eq!(all(told), all(own));
    }
}
