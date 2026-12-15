//! How much of a file and of a path is read.

/// How much of a CODEOWNERS file is read, and how long a path may be.
///
/// Anyone who can push to a branch writes its CODEOWNERS file, so a reader
/// takes it as a stranger's text: each bound is checked before the work it
/// bounds is done. A file past [`Limits::bytes`] or [`Limits::lines`] is
/// refused whole rather than read in part, because a part read under "the
/// last match wins" can give a path owners the forge does not. A line past
/// a line's bounds is skipped, with its reason, as a forge skips a line it
/// cannot read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
    lines: usize,
    line_bytes: usize,
    pattern_bytes: usize,
    owners: usize,
    path_bytes: usize,
    compiled_line: usize,
    compiled: usize,
}

impl Limits {
    /// The bounds a caller gets unless it sets its own:
    ///
    /// - 3 MiB of file, GitHub's own limit, past which GitHub does not read
    ///   the file either;
    /// - 4000 lines, as each line is asked about each path;
    /// - 4096 bytes of a line, the most a glob holds;
    /// - 4096 bytes of a pattern, the most a glob holds, so that by default
    ///   a pattern is bounded by its line alone and a caller that keeps its
    ///   patterns shorter, as most files do, says so;
    /// - 100 owners on a line, each of whom a forge asks for a review;
    /// - 4096 bytes of a path, the longest Linux takes;
    /// - 256 KiB that one Forgejo line's expression compiles to: a short
    ///   expression still grows large, by a counted repetition such as
    ///   `a{1000}`;
    /// - 16 MiB that a Forgejo file's expressions compile to together, and
    ///   that the automaton matching them keeps: a file of 4000 lines needs
    ///   about this much to answer a path in about a millisecond.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: 3 * 1024 * 1024,
            lines: 4000,
            line_bytes: 4096,
            pattern_bytes: 4096,
            owners: 100,
            path_bytes: 4096,
            compiled_line: 256 * 1024,
            compiled: 16 * 1024 * 1024,
        }
    }

    /// The most bytes of a file that are read.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The most lines of a file that are read.
    #[must_use]
    pub const fn lines(mut self, lines: usize) -> Self {
        self.lines = lines;
        self
    }

    /// The most bytes of one line that are read, its line end left out.
    #[must_use]
    pub const fn line_bytes(mut self, line_bytes: usize) -> Self {
        self.line_bytes = line_bytes;
        self
    }

    /// The most bytes of one line's pattern that are read, as
    /// [`Rule::pattern`](crate::Rule::pattern) gives it: without the `!`
    /// that negates it, and on Forgejo without the `\`s its words drop.
    #[must_use]
    pub const fn pattern_bytes(mut self, pattern_bytes: usize) -> Self {
        self.pattern_bytes = pattern_bytes;
        self
    }

    /// The most owners one line, or one GitLab heading, names.
    #[must_use]
    pub const fn owners(mut self, owners: usize) -> Self {
        self.owners = owners;
        self
    }

    /// The most bytes of a path whose owners are asked for.
    #[must_use]
    pub const fn path_bytes(mut self, path_bytes: usize) -> Self {
        self.path_bytes = path_bytes;
        self
    }

    /// The most bytes one Forgejo line's expression compiles to.
    #[must_use]
    pub const fn compiled_line(mut self, compiled_line: usize) -> Self {
        self.compiled_line = compiled_line;
        self
    }

    /// The most bytes a Forgejo file's expressions compile to together.
    #[must_use]
    pub const fn compiled(mut self, compiled: usize) -> Self {
        self.compiled = compiled;
        self
    }

    /// The most bytes of a file that are read.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The most lines of a file that are read.
    #[must_use]
    pub const fn most_lines(self) -> usize {
        self.lines
    }

    /// The most bytes of one line that are read.
    #[must_use]
    pub const fn most_line_bytes(self) -> usize {
        self.line_bytes
    }

    /// The most bytes of one line's pattern that are read.
    #[must_use]
    pub const fn most_pattern_bytes(self) -> usize {
        self.pattern_bytes
    }

    /// The most owners one line names.
    #[must_use]
    pub const fn most_owners(self) -> usize {
        self.owners
    }

    /// The most bytes of a path whose owners are asked for.
    #[must_use]
    pub const fn most_path_bytes(self) -> usize {
        self.path_bytes
    }

    /// The most bytes one Forgejo line's expression compiles to.
    #[must_use]
    pub const fn most_compiled_line(self) -> usize {
        self.compiled_line
    }

    /// The most bytes a Forgejo file's expressions compile to together.
    #[must_use]
    pub const fn most_compiled(self) -> usize {
        self.compiled
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}
