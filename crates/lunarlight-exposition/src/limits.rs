//! How much of a scrape is read.

/// How much of a text of metrics is read.
///
/// The text is written by the program that is scraped, and one label that
/// holds an address or an id makes it grow without end. Each bound is
/// checked before the memory it bounds is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
    families: usize,
    samples: usize,
    labels: usize,
    text_bytes: usize,
}

impl Limits {
    /// The reader's own limits:
    ///
    /// - 16 MiB of text, more than a cluster's own exporters write;
    /// - 20 000 families;
    /// - 200 000 samples;
    /// - 64 labels of one sample or one exemplar;
    /// - 16 KiB of one name, one value of a label or one help.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: 16 * 1024 * 1024,
            families: 20_000,
            samples: 200_000,
            labels: 64,
            text_bytes: 16 * 1024,
        }
    }

    /// The same limits, reading a text of at most `bytes` bytes.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, reading at most `families` families, those a sample
    /// makes by its name alone among them.
    #[must_use]
    pub const fn families(mut self, families: usize) -> Self {
        self.families = families;
        self
    }

    /// The same limits, reading at most `samples` samples, those of every
    /// family together.
    #[must_use]
    pub const fn samples(mut self, samples: usize) -> Self {
        self.samples = samples;
        self
    }

    /// The same limits, reading at most `labels` labels of one sample, and
    /// of one exemplar.
    #[must_use]
    pub const fn labels(mut self, labels: usize) -> Self {
        self.labels = labels;
        self
    }

    /// The same limits, reading at most `text_bytes` bytes of one name, one
    /// value of a label or one help, as it is written.
    #[must_use]
    pub const fn text_bytes(mut self, text_bytes: usize) -> Self {
        self.text_bytes = text_bytes;
        self
    }

    /// The most bytes of a text that are read.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The most families that are read.
    #[must_use]
    pub const fn most_families(self) -> usize {
        self.families
    }

    /// The most samples that are read.
    #[must_use]
    pub const fn most_samples(self) -> usize {
        self.samples
    }

    /// The most labels of one sample, and of one exemplar, that are read.
    #[must_use]
    pub const fn most_labels(self) -> usize {
        self.labels
    }

    /// The most bytes of one name, one value of a label or one help that
    /// are read.
    #[must_use]
    pub const fn most_text_bytes(self) -> usize {
        self.text_bytes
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
    fn the_readers_own_limits_are_what_the_docs_say() {
        let limits = Limits::default();
        assert_eq!(limits, Limits::new());
        assert_eq!(limits.most_bytes(), 16_777_216);
        assert_eq!(limits.most_families(), 20_000);
        assert_eq!(limits.most_samples(), 200_000);
        assert_eq!(limits.most_labels(), 64);
        assert_eq!(limits.most_text_bytes(), 16_384);
    }

    #[test]
    fn each_setter_sets_its_own_bound() {
        let limits = Limits::new()
            .bytes(1)
            .families(2)
            .samples(3)
            .labels(4)
            .text_bytes(5);
        assert_eq!(limits.most_bytes(), 1);
        assert_eq!(limits.most_families(), 2);
        assert_eq!(limits.most_samples(), 3);
        assert_eq!(limits.most_labels(), 4);
        assert_eq!(limits.most_text_bytes(), 5);
    }
}
