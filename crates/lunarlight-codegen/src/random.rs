//! A small, fixed source of numbers, so that a failure is found again.

use lunarlight_testkit::Seeded;

/// Texts drawn from testkit's seeded numbers.
pub(crate) struct Random(Seeded);

impl Random {
    /// The texts of `seed`.
    pub(crate) const fn new(seed: u64) -> Self {
        Self(Seeded::new(seed))
    }

    /// A text of up to eight of `pieces`.
    pub(crate) fn text(&mut self, pieces: &[&str]) -> String {
        self.0.text(pieces)
    }
}
