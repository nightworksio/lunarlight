//! How much of a robots.txt and of a sitemap is read, and how much work a
//! question of a robots.txt may cost.

/// The bytes of a sitemap that are read unless a caller says otherwise: the
/// 50 MiB, uncompressed, the sitemap protocol allows a file.
pub const SITEMAP_BYTES: usize = 52_428_800;

/// The entries of a sitemap that are read unless a caller says otherwise, the
/// most the sitemap protocol allows one.
pub const ENTRIES: usize = 50_000;

/// How much of a robots.txt and of a sitemap is read, and how much work
/// one question of a robots.txt may cost.
///
/// Both files are written by the site a crawler visits, which may be the
/// site that least wants it to come, so each is read as a stranger's text.
/// A robots.txt is read within its bytes, and every rule in it is held to
/// a length and a number of wildcards as it is read; a question is held to
/// a length of path and a number of steps. A rule past its bounds is not
/// read, and [`Robots::skipped`](crate::Robots::skipped) counts it. A path
/// past its bound, or a question that spends its steps, is answered as
/// disallowed: a file that cannot be read to the end of a question is a
/// file that has not said yes. A sitemap past its bytes or its entries is
/// refused whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
    rules: usize,
    rule_bytes: usize,
    wildcards: usize,
    path_bytes: usize,
    steps: usize,
    sitemap_bytes: usize,
    entries: usize,
}

impl Limits {
    /// The bounds a caller gets unless it sets its own:
    ///
    /// - 512 000 bytes of a robots.txt, the 500 KiB below which RFC 9309
    ///   lets no crawler stop reading;
    /// - 10 000 rules of it, more than any site writes by hand;
    /// - 2048 bytes of a rule, once it is percent-encoded, as long as an
    ///   address a browser takes;
    /// - 16 wildcards in a rule, where a real rule has one or two;
    /// - 4096 bytes of a path asked about, percent-encoded;
    /// - 1 000 000 steps of one question, which a file of thousands of
    ///   rules never comes near and which a hostile file spends in a few
    ///   milliseconds;
    /// - 52 428 800 bytes of a sitemap, the 50 MiB the sitemap protocol
    ///   allows a file;
    /// - 50 000 entries of a sitemap, the most the protocol allows one.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: 512_000,
            rules: 10_000,
            rule_bytes: 2048,
            wildcards: 16,
            path_bytes: 4096,
            steps: 1_000_000,
            sitemap_bytes: SITEMAP_BYTES,
            entries: ENTRIES,
        }
    }

    /// The most bytes of a robots.txt that are read, its byte order mark
    /// left out. The lines past it are not read, nor the line it cuts.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The most rules of a robots.txt that are read, those of every group
    /// together.
    #[must_use]
    pub const fn rules(mut self, rules: usize) -> Self {
        self.rules = rules;
        self
    }

    /// The most bytes of a rule's pattern that is read, once it is
    /// percent-encoded as it is matched.
    #[must_use]
    pub const fn rule_bytes(mut self, rule_bytes: usize) -> Self {
        self.rule_bytes = rule_bytes;
        self
    }

    /// The most wildcards, `*`, in a rule that is read.
    #[must_use]
    pub const fn wildcards(mut self, wildcards: usize) -> Self {
        self.wildcards = wildcards;
        self
    }

    /// The most bytes of a path that is asked about, once it is
    /// percent-encoded as it is matched.
    #[must_use]
    pub const fn path_bytes(mut self, path_bytes: usize) -> Self {
        self.path_bytes = path_bytes;
        self
    }

    /// The most steps one question of a robots.txt may take: each is one
    /// byte of a rule set against one byte of the path.
    #[must_use]
    pub const fn steps(mut self, steps: usize) -> Self {
        self.steps = steps;
        self
    }

    /// The most bytes of a sitemap that are read.
    #[must_use]
    pub const fn sitemap_bytes(mut self, sitemap_bytes: usize) -> Self {
        self.sitemap_bytes = sitemap_bytes;
        self
    }

    /// The most entries of a sitemap that are read: its `url`s, or the
    /// `sitemap`s of an index.
    #[must_use]
    pub const fn entries(mut self, entries: usize) -> Self {
        self.entries = entries;
        self
    }

    /// The most bytes of a robots.txt that are read.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The most rules of a robots.txt that are read.
    #[must_use]
    pub const fn most_rules(self) -> usize {
        self.rules
    }

    /// The most bytes of a rule's pattern that is read.
    #[must_use]
    pub const fn most_rule_bytes(self) -> usize {
        self.rule_bytes
    }

    /// The most wildcards in a rule that is read.
    #[must_use]
    pub const fn most_wildcards(self) -> usize {
        self.wildcards
    }

    /// The most bytes of a path that is asked about.
    #[must_use]
    pub const fn most_path_bytes(self) -> usize {
        self.path_bytes
    }

    /// The most steps one question may take.
    #[must_use]
    pub const fn most_steps(self) -> usize {
        self.steps
    }

    /// The most bytes of a sitemap that are read.
    #[must_use]
    pub const fn most_sitemap_bytes(self) -> usize {
        self.sitemap_bytes
    }

    /// The most entries of a sitemap that are read.
    #[must_use]
    pub const fn most_entries(self) -> usize {
        self.entries
    }
}

/// The limits of [`Limits::new`].
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_the_rfc_s_and_the_protocol_s() {
        let limits = Limits::new();
        assert_eq!(limits, Limits::default());
        assert_eq!(limits.most_bytes(), 512_000);
        assert_eq!(limits.most_rules(), 10_000);
        assert_eq!(limits.most_rule_bytes(), 2048);
        assert_eq!(limits.most_wildcards(), 16);
        assert_eq!(limits.most_path_bytes(), 4096);
        assert_eq!(limits.most_steps(), 1_000_000);
        assert_eq!(limits.most_sitemap_bytes(), 52_428_800);
        assert_eq!(limits.most_sitemap_bytes(), SITEMAP_BYTES);
        assert_eq!(limits.most_entries(), 50_000);
        assert_eq!(limits.most_entries(), ENTRIES);
    }

    #[test]
    fn each_setter_changes_its_own_bound_alone() {
        let limits = Limits::new()
            .bytes(1)
            .rules(2)
            .rule_bytes(3)
            .wildcards(4)
            .path_bytes(5)
            .steps(6)
            .sitemap_bytes(7)
            .entries(8);
        assert_eq!(
            [
                limits.most_bytes(),
                limits.most_rules(),
                limits.most_rule_bytes(),
                limits.most_wildcards(),
                limits.most_path_bytes(),
                limits.most_steps(),
                limits.most_sitemap_bytes(),
                limits.most_entries(),
            ],
            [1, 2, 3, 4, 5, 6, 7, 8]
        );
    }
}
