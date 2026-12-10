//! How much CBOR is read.

/// How much CBOR is read: its bytes, how deep its maps and arrays nest,
/// and how many items it holds.
///
/// Each grows with the bytes in its own way: a few kilobytes of empty
/// arrays nest past any stack, and a few kilobytes of one-byte items are
/// many times that once read. So each has a bound of its own, and bytes
/// past one are refused before the rest is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
    depth: usize,
    items: usize,
}

impl Limits {
    /// The reader's own limits, which hold an authenticator's attestation
    /// with its certificates many times over:
    ///
    /// - 64 KiB of bytes;
    /// - 16 levels of maps and arrays, four times the four CTAP2 lets an
    ///   authenticator write;
    /// - 4096 items, each key and each value of a map one.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: 64 * 1024,
            depth: 16,
            items: 4096,
        }
    }

    /// The same limits, reading at most `bytes` bytes.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, reading maps and arrays at most `depth` levels
    /// deep: the outermost is the first level, and an item that is
    /// neither nests nothing.
    #[must_use]
    pub const fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    /// The same limits, reading at most `items` items, the outermost
    /// among them, and each key and each value of a map one.
    #[must_use]
    pub const fn items(mut self, items: usize) -> Self {
        self.items = items;
        self
    }

    /// The most bytes read.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The deepest maps and arrays are read.
    #[must_use]
    pub const fn most_depth(self) -> usize {
        self.depth
    }

    /// The most items read.
    #[must_use]
    pub const fn most_items(self) -> usize {
        self.items
    }
}

/// 64 KiB, 16 levels and 4096 items.
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_the_readers_own_and_each_bound_is_set_alone() {
        let limits = Limits::default();
        assert_eq!(limits, Limits::new());
        assert_eq!(
            (
                limits.most_bytes(),
                limits.most_depth(),
                limits.most_items()
            ),
            (65_536, 16, 4096)
        );
        let set = limits.bytes(1).depth(2).items(3);
        assert_eq!(
            (set.most_bytes(), set.most_depth(), set.most_items()),
            (1, 2, 3)
        );
        assert_eq!(limits.depth(4).most_bytes(), 65_536);
        assert_eq!(limits.items(5).most_depth(), 16);
        assert_eq!(limits.bytes(6).most_items(), 4096);
    }
}
