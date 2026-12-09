//! A small, fixed source of numbers, so that a failure is found again.

/// An xorshift generator.
pub(crate) struct Random(pub(crate) u64);

impl Random {
    /// A number below `bound`.
    pub(crate) fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0.checked_rem(u64::try_from(bound).unwrap()).unwrap()).unwrap()
    }

    /// A text of up to eight of `pieces`.
    pub(crate) fn text(&mut self, pieces: &[&str]) -> String {
        let length = self.below(9);
        (0..length)
            .map(|_| pieces[self.below(pieces.len())])
            .collect()
    }
}
