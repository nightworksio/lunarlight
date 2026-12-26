//! How much of an event is read.

/// How much of a document or a message is read: its bytes, its depth, the
/// extension attributes of one event and the events of one batch.
///
/// CloudEvents asks a consumer to take an event of 64 KiB (the size limits of
/// the specification), and the default takes sixteen times that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
    depth: usize,
    extensions: usize,
    events: usize,
}

impl Limits {
    /// The limits a caller gets unless it sets its own:
    ///
    /// - 1 MiB of a document, or of a message's body and the headers of its
    ///   attributes together;
    /// - 128 arrays and objects open at once, those of the event and its
    ///   batch among them;
    /// - 64 extension attributes of one event;
    /// - 1 000 events of one batch.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: 1024 * 1024,
            depth: 128,
            extensions: 64,
            events: 1_000,
        }
    }

    /// The same limits, reading at most `bytes` bytes.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, reading at most `depth` arrays and objects open at
    /// once.
    #[must_use]
    pub const fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    /// The same limits, reading at most `extensions` extension attributes
    /// of one event.
    #[must_use]
    pub const fn extensions(mut self, extensions: usize) -> Self {
        self.extensions = extensions;
        self
    }

    /// The same limits, reading at most `events` events of one batch.
    #[must_use]
    pub const fn events(mut self, events: usize) -> Self {
        self.events = events;
        self
    }

    /// The most bytes read.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The most arrays and objects open at once.
    #[must_use]
    pub const fn most_depth(self) -> usize {
        self.depth
    }

    /// The most extension attributes of one event.
    #[must_use]
    pub const fn most_extensions(self) -> usize {
        self.extensions
    }

    /// The most events of one batch.
    #[must_use]
    pub const fn most_events(self) -> usize {
        self.events
    }

    /// These limits as the reader of JSON takes them.
    pub(crate) fn json(self) -> lunarlight_json::Options {
        lunarlight_json::Options::new().limits(
            lunarlight_json::Limits::default()
                .bytes(self.bytes)
                .depth(self.depth),
        )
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

    fn of(limits: Limits) -> [usize; 4] {
        [
            limits.most_bytes(),
            limits.most_depth(),
            limits.most_extensions(),
            limits.most_events(),
        ]
    }

    #[test]
    fn each_limit_is_set_by_its_name_and_answered_by_most() {
        let limits = Limits::new().bytes(1).depth(2).extensions(3).events(4);
        assert_eq!(of(limits), [1, 2, 3, 4]);
        assert_eq!(of(Limits::default()), [1_048_576, 128, 64, 1_000]);
    }
}
