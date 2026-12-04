//! What the tests of more than one module share.

use lunarlight_secret::Secret;

/// `text` without its seams.
///
/// A test needs text with the shape of a credential, and a scanner that never
/// runs the test reads one as real. So it is written with a `<>` in it, as in
/// the vectors, and put together here.
pub(crate) fn joined(text: &str) -> String {
    text.replace("<>", "")
}

/// Known values without names.
pub(crate) fn known(values: &[&str]) -> Vec<Secret<String>> {
    values.iter().copied().map(Secret::new).collect()
}

/// Numbers that look random and are the same on every run, so a text that
/// fails a test fails it again.
pub(crate) struct Numbers(pub(crate) u64);

impl Numbers {
    /// The next number below `most`.
    pub(crate) fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % most as u64).unwrap()
    }
}
