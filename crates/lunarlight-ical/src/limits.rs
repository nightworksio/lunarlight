//! How much of a calendar file is read.

/// How much of a calendar file is read: its bytes, one line once its folds
/// are joined, its components, its properties, its parameter values, and how
/// deep components nest.
///
/// A cap on a file is a cap on the file, not on what it is read into: a
/// property is a few bytes written and a few dozen held, so a file of
/// nothing but short properties, or of one property with thousands of
/// empty parameter values, is many times larger read than written. So each
/// thing that grows with the file has a limit of its own, and a file past
/// one is refused with the limit named, before the rest is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
    line_bytes: usize,
    components: usize,
    properties: usize,
    params: usize,
    depth: usize,
}

impl Limits {
    /// The limits a caller gets unless it sets its own, which hold a feed
    /// of several years of a busy calendar:
    ///
    /// - 16 MiB of file;
    /// - 256 KiB of one line once its folds are joined, which holds a
    ///   small attachment written into the file;
    /// - 50 000 components, events and their alarms and zones together;
    /// - 200 000 properties;
    /// - 1 000 000 parameter values, all the properties' together: an
    ///   attendee has a dozen at most, and an empty value is one byte
    ///   written and a string held;
    /// - 8 levels of components, where RFC 5545 has three: a calendar, an
    ///   event, and its alarm.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: 16 * 1024 * 1024,
            line_bytes: 256 * 1024,
            components: 50_000,
            properties: 200_000,
            params: 1_000_000,
            depth: 8,
        }
    }

    /// The same limits, reading at most `bytes` of a file, its byte order
    /// mark and its line ends counted.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, reading at most `bytes` of one line once its folds
    /// are joined, its line end and the space or tab that starts each fold
    /// not counted.
    #[must_use]
    pub const fn line_bytes(mut self, bytes: usize) -> Self {
        self.line_bytes = bytes;
        self
    }

    /// The same limits, reading at most `components` components, each
    /// calendar among them.
    #[must_use]
    pub const fn components(mut self, components: usize) -> Self {
        self.components = components;
        self
    }

    /// The same limits, reading at most `properties` properties, `BEGIN`
    /// and `END` not counted.
    #[must_use]
    pub const fn properties(mut self, properties: usize) -> Self {
        self.properties = properties;
        self
    }

    /// The same limits, reading at most `params` parameter values, all the
    /// file's properties together.
    #[must_use]
    pub const fn params(mut self, params: usize) -> Self {
        self.params = params;
        self
    }

    /// The same limits, reading components at most `depth` deep, a
    /// calendar being one.
    #[must_use]
    pub const fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    /// The most bytes of a file that are read.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The most bytes of one line that are read.
    #[must_use]
    pub const fn most_line_bytes(self) -> usize {
        self.line_bytes
    }

    /// The most components that are read.
    #[must_use]
    pub const fn most_components(self) -> usize {
        self.components
    }

    /// The most properties that are read.
    #[must_use]
    pub const fn most_properties(self) -> usize {
        self.properties
    }

    /// The most parameter values that are read.
    #[must_use]
    pub const fn most_params(self) -> usize {
        self.params
    }

    /// The deepest components that are read.
    #[must_use]
    pub const fn most_depth(self) -> usize {
        self.depth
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
        let limits = Limits::new()
            .bytes(1)
            .line_bytes(2)
            .components(3)
            .properties(4)
            .params(5)
            .depth(6);
        assert_eq!(
            (
                limits.most_bytes(),
                limits.most_line_bytes(),
                limits.most_components(),
                limits.most_properties(),
                limits.most_params(),
                limits.most_depth()
            ),
            (1, 2, 3, 4, 5, 6)
        );
        let default = Limits::default();
        assert_eq!(default, Limits::new());
        assert_eq!(
            (
                default.most_bytes(),
                default.most_line_bytes(),
                default.most_components(),
                default.most_properties(),
                default.most_params(),
                default.most_depth()
            ),
            (16 * 1024 * 1024, 256 * 1024, 50_000, 200_000, 1_000_000, 8)
        );
    }
}
