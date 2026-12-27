//! How much of a catalog is read.

/// How much of a catalog is read, each bound held before the work it
/// bounds.
///
/// A translation is a stranger's text as often as not: a translator hands
/// it over, or a tool fetched it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
    messages: usize,
}

impl Limits {
    /// The limits a caller gets unless it sets its own, which hold the
    /// messages of any one crate:
    ///
    /// - a mebibyte of each file;
    /// - 10 000 messages of each file.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: 1024 * 1024,
            messages: 10_000,
        }
    }

    /// The same limits, reading at most `bytes` bytes of a file.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, reading at most `messages` messages of a file.
    #[must_use]
    pub const fn messages(mut self, messages: usize) -> Self {
        self.messages = messages;
        self
    }

    /// The most bytes of a file that are read.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The most messages of a file that are read.
    #[must_use]
    pub const fn most_messages(self) -> usize {
        self.messages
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
    fn each_limit_is_set_by_its_name_and_answered_by_most() {
        let limits = Limits::new().bytes(3).messages(5);
        assert_eq!((limits.most_bytes(), limits.most_messages()), (3, 5));
        let default = Limits::default();
        assert_eq!(default, Limits::new());
        assert_eq!(
            (default.most_bytes(), default.most_messages()),
            (1_048_576, 10_000)
        );
    }
}
