//! The bytes of a text read from the front, for the grammars that are
//! ASCII.

/// A place in a text's bytes.
///
/// Every grammar read with it is ASCII, so a byte of a character beyond
/// ASCII matches nothing it asks for, and a text is never cut inside a
/// character: nothing here slices it.
pub(crate) struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    /// The front of `text`.
    pub(crate) const fn new(text: &'a str) -> Self {
        Self::at(text, 0)
    }

    /// `text` from its byte `at` on.
    pub(crate) const fn at(text: &'a str, at: usize) -> Self {
        Self {
            bytes: text.as_bytes(),
            at,
        }
    }

    /// The byte that is next, where one is left.
    pub(crate) fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    /// How many bytes of the text are behind this place.
    pub(crate) const fn place(&self) -> usize {
        self.at
    }

    /// Whether nothing is left.
    pub(crate) const fn done(&self) -> bool {
        self.at >= self.bytes.len()
    }

    /// The bytes that are left.
    pub(crate) fn rest(&self) -> &'a [u8] {
        self.bytes.get(self.at..).unwrap_or_default()
    }

    /// Passes over `count` bytes. No reader loops on this step: each counts
    /// what it passes over first, so a reader ends whatever this does.
    pub(crate) const fn pass(&mut self, count: usize) {
        self.at = self.at.saturating_add(count);
    }

    /// Passes over `byte` where it is next, and says whether it was.
    pub(crate) fn eat(&mut self, byte: u8) -> bool {
        self.eat_any(&[byte])
    }

    /// Passes over the next byte where it is one of `set`, and says whether
    /// it was.
    pub(crate) fn eat_any(&mut self, set: &[u8]) -> bool {
        let found = self.peek().is_some_and(|next| set.contains(&next));
        if found {
            self.pass(1);
        }
        found
    }

    /// Passes over every byte `wanted` takes, and says how many they were.
    pub(crate) fn eat_while(&mut self, wanted: impl Fn(u8) -> bool) -> usize {
        let count = self.rest().iter().take_while(|&&byte| wanted(byte)).count();
        self.pass(count);
        count
    }
}
