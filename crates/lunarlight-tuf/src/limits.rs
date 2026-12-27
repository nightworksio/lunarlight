//! How much of a repository is read.

/// The most bytes of a root read, where the caller sets no other: a root
/// signed by a score of ML-DSA keys fits.
pub const MOST_ROOT: usize = 512 << 10;

/// The most bytes of a timestamp read, where the caller sets no other. It
/// says one thing, and is mostly its signatures.
pub const MOST_TIMESTAMP: usize = 64 << 10;

/// The most bytes of a snapshot read, where the caller sets no other.
pub const MOST_SNAPSHOT: usize = 2 << 20;

/// The most bytes of a targets file read, where the caller sets no other.
pub const MOST_TARGETS: usize = 4 << 20;

/// The most bytes of a target read, where the caller sets no other.
pub const MOST_TARGET: usize = 32 << 20;

/// The most roots followed in one renewal, where the caller sets no other:
/// a repository that signs one every month is caught up with after twenty
/// years.
pub const MOST_ROOTS: usize = 256;

/// The most roles asked about one target beside the first, where the
/// caller sets no other.
pub const MOST_ROLES: usize = 32;

/// The most bytes of a target kept in the store, where the caller sets no
/// other. Most key-value stores hold a value this long; Sigstore's trusted
/// root is some seven thousand bytes.
pub const MOST_KEPT: usize = 256 << 10;

/// How much of a repository is read.
///
/// Every bound is a number: one can be raised, and never removed, so
/// nothing is read without an end. A file that is listed with its length is
/// read no further than that either.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    root: usize,
    timestamp: usize,
    snapshot: usize,
    targets: usize,
    target: usize,
    roots: usize,
    roles: usize,
    kept: usize,
}

/// [`Limits::new`].
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

impl Limits {
    /// The reader's own limits: [`MOST_ROOT`], [`MOST_TIMESTAMP`],
    /// [`MOST_SNAPSHOT`], [`MOST_TARGETS`], [`MOST_TARGET`],
    /// [`MOST_ROOTS`], [`MOST_ROLES`] and [`MOST_KEPT`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            root: MOST_ROOT,
            timestamp: MOST_TIMESTAMP,
            snapshot: MOST_SNAPSHOT,
            targets: MOST_TARGETS,
            target: MOST_TARGET,
            roots: MOST_ROOTS,
            roles: MOST_ROLES,
            kept: MOST_KEPT,
        }
    }

    /// The same limits, reading at most `bytes` of a root.
    #[must_use]
    pub const fn root(mut self, bytes: usize) -> Self {
        self.root = bytes;
        self
    }

    /// The same limits, reading at most `bytes` of a timestamp.
    #[must_use]
    pub const fn timestamp(mut self, bytes: usize) -> Self {
        self.timestamp = bytes;
        self
    }

    /// The same limits, reading at most `bytes` of a snapshot.
    #[must_use]
    pub const fn snapshot(mut self, bytes: usize) -> Self {
        self.snapshot = bytes;
        self
    }

    /// The same limits, reading at most `bytes` of a targets file, the
    /// first and a delegated one alike.
    #[must_use]
    pub const fn targets(mut self, bytes: usize) -> Self {
        self.targets = bytes;
        self
    }

    /// The same limits, reading at most `bytes` of a target.
    #[must_use]
    pub const fn target(mut self, bytes: usize) -> Self {
        self.target = bytes;
        self
    }

    /// The same limits, following at most `roots` roots in one renewal.
    #[must_use]
    pub const fn roots(mut self, roots: usize) -> Self {
        self.roots = roots;
        self
    }

    /// The same limits, asking at most `roles` roles about one target,
    /// beside the first.
    #[must_use]
    pub const fn roles(mut self, roles: usize) -> Self {
        self.roles = roles;
        self
    }

    /// The same limits, keeping a target of at most `bytes` in the store:
    /// with 0, none that has a byte.
    #[must_use]
    pub const fn kept(mut self, bytes: usize) -> Self {
        self.kept = bytes;
        self
    }

    /// The most bytes of a root that are read.
    #[must_use]
    pub const fn most_root(self) -> usize {
        self.root
    }

    /// The most bytes of a timestamp that are read.
    #[must_use]
    pub const fn most_timestamp(self) -> usize {
        self.timestamp
    }

    /// The most bytes of a snapshot that are read.
    #[must_use]
    pub const fn most_snapshot(self) -> usize {
        self.snapshot
    }

    /// The most bytes of a targets file that are read.
    #[must_use]
    pub const fn most_targets(self) -> usize {
        self.targets
    }

    /// The most bytes of a target that are read.
    #[must_use]
    pub const fn most_target(self) -> usize {
        self.target
    }

    /// The most roots followed in one renewal.
    #[must_use]
    pub const fn most_roots(self) -> usize {
        self.roots
    }

    /// The most roles asked about one target, beside the first.
    #[must_use]
    pub const fn most_roles(self) -> usize {
        self.roles
    }

    /// The most bytes of a target that is kept in the store.
    #[must_use]
    pub const fn most_kept(self) -> usize {
        self.kept
    }
}
