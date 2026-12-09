//! How much of a cassette is read.

/// How much of a cassette is read.
///
/// A cassette is a file a test reads on every run, which someone else may
/// have written, and it is read whole into memory before a byte of it is
/// replayed. So its length is bounded, and checked before it is decoded. A
/// file past the bound is refused whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    bytes: usize,
}

impl Limits {
    /// The bound a caller gets unless it sets its own: 16 MiB. A recording
    /// of a test's exchanges is some kilobytes, and one of large bodies a
    /// few megabytes; a file past this was most likely recorded by mistake.
    /// What a [`Recorder`](crate::Recorder) hands over is read back within
    /// it, so every recording reads within the default.
    #[must_use]
    pub const fn new() -> Self {
        Self { bytes: 16 << 20 }
    }

    /// The same limits, reading at most `bytes` bytes of a file.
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

impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_sixteen_mebibytes_and_a_caller_sets_its_own() {
        assert_eq!(Limits::new().most_bytes(), 16_777_216);
        assert_eq!(Limits::new(), Limits::default());
        assert_eq!(Limits::new().bytes(3).most_bytes(), 3);
    }
}
