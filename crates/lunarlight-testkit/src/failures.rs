//! What a check over files found wrong, for the test that runs it.

use std::fmt;

/// Why the files did not hold, as sentences, each failure on a line of its
/// own.
#[derive(Clone, PartialEq, Eq)]
pub struct Failures {
    kind: &'static str,
    said: String,
}

impl Failures {
    /// What `said` says failed, of the kind `kind`.
    pub(crate) const fn new(kind: &'static str, said: String) -> Self {
        Self { kind, said }
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. Each check has one of
    /// its own.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind
    }
}

impl fmt::Display for Failures {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.said)
    }
}

/// The sentences, so that a test that unwraps a failure shows them as they read.
impl fmt::Debug for Failures {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
