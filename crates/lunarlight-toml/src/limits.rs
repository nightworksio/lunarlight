//! How much of a file is read.

/// How much of a TOML file is read.
///
/// A file another program owns is a stranger's text, and the reader keeps
/// a record for each of its lines, so both its bytes and its lines are
/// bounded, and each bound is checked before the work it bounds is done. A
/// file past either is refused whole, and so is an edit that would make
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    bytes: usize,
    lines: usize,
}

impl Limits {
    /// The bounds a caller gets unless it sets its own: a mebibyte, and a
    /// hundred thousand lines. A file of settings kept by hand is some
    /// kilobytes, and a megabyte of nothing but line ends is a million
    /// lines, each of which the reader keeps a record of.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: 1024 * 1024,
            lines: 100_000,
        }
    }

    /// The same limits, reading at most `bytes` bytes of a file.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, reading at most `lines` lines of a file. A file
    /// that ends in a line end has as many lines as line ends; one that
    /// does not has one more.
    #[must_use]
    pub const fn lines(mut self, lines: usize) -> Self {
        self.lines = lines;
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
}

impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_a_mebibyte_and_a_hundred_thousand_lines() {
        let limits = Limits::new();
        assert_eq!(
            (limits.most_bytes(), limits.most_lines()),
            (1_048_576, 100_000)
        );
        assert_eq!(limits, Limits::default());
        let set = limits.bytes(3).lines(2);
        assert_eq!((set.most_bytes(), set.most_lines()), (3, 2));
    }
}
