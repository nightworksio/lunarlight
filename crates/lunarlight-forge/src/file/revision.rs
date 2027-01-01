//! What a write names to replace or remove a file.

/// What a write names to replace or remove a file, as its forge compares
/// it: the file's blob sha on GitHub and Forgejo; on GitLab the last
/// commit that changed it, which GitLab's writes compare in place of a
/// blob sha.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Revision(String);

impl Revision {
    /// The revision `text`, as a [`File`](super::File) read gave it or a caller kept it.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
