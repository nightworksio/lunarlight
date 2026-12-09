//! A small, fixed source of numbers, so that a failure is found again.

use lunarlight_testkit::Seeded;

/// Texts drawn from testkit's seeded numbers.
pub(crate) struct Random(Seeded);

impl Random {
    /// The texts of `seed`.
    pub(crate) const fn new(seed: u64) -> Self {
        Self(Seeded::new(seed))
    }

    /// A number below `bound`.
    pub(crate) fn below(&mut self, bound: usize) -> usize {
        self.0.below(bound)
    }

    /// A text of up to eight of `pieces`.
    pub(crate) fn text(&mut self, pieces: &[&str]) -> String {
        let length = self.below(9);
        (0..length)
            .map(|_| pieces[self.below(pieces.len())])
            .collect()
    }
}
