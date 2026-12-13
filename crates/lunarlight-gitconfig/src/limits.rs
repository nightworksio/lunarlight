//! What a config file is read within.

/// What a config file is read within.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
}

impl Limits {
    /// The reader's own limits: a mebibyte of file, many times the largest
    /// config git or a person writes, so that a file of something else is
    /// refused before it is read.
    #[must_use]
    pub const fn new() -> Self {
        Self { bytes: 1024 * 1024 }
    }

    /// The same limits, reading a file of at most `bytes`.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The most bytes of a file that are read.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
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
    fn the_limit_is_set_by_its_name_and_answered_by_most() {
        assert_eq!(Limits::new().bytes(3).most_bytes(), 3);
        assert_eq!(Limits::default(), Limits::new());
        assert_eq!(Limits::default().most_bytes(), 1_048_576);
    }
}
