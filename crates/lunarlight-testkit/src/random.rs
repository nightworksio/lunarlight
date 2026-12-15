//! Random bytes that are the same in every run.

use std::collections::VecDeque;

use lunarlight_rand::{Random, RandomError};

use crate::held::Held;
use crate::mix::next;

/// A [`Random`] whose bytes a test knows, or at least finds the same in every
/// run. They are no secret, so it is for tests and nothing else.
#[derive(Debug)]
pub struct FakeRandom(Held<Source>);

enum Source {
    Chosen(VecDeque<u8>),
    Seeded(u64),
}

impl FakeRandom {
    /// A source of `bytes`, in their order, and of nothing after them: it then
    /// fails, as a host does that has no randomness to give.
    #[must_use]
    pub fn of(bytes: impl Into<Vec<u8>>) -> Self {
        Self(Held::from(Source::Chosen(VecDeque::from(bytes.into()))))
    }

    /// A source without end, for the test that does not care which bytes it gets
    /// and does that no two draws are the same. One `seed` is one sequence.
    #[must_use]
    pub fn seeded(seed: u64) -> Self {
        Self(Held::from(Source::Seeded(seed)))
    }
}

impl Random for FakeRandom {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        match &mut *self.0.lock() {
            Source::Chosen(left) if left.len() < bytes.len() => Err(RandomError::Unavailable {
                detail: format!(
                    "the test has {} {} left, and {} {} asked for",
                    left.len(),
                    if left.len() == 1 { "byte" } else { "bytes" },
                    bytes.len(),
                    if bytes.len() == 1 { "was" } else { "were" }
                ),
            }),
            Source::Chosen(left) => {
                let chosen = left.drain(..bytes.len());
                for (byte, chosen) in bytes.iter_mut().zip(chosen) {
                    *byte = chosen;
                }
                Ok(())
            }
            Source::Seeded(state) => {
                for chunk in bytes.chunks_mut(8) {
                    for (byte, drawn) in chunk.iter_mut().zip(next(state).to_le_bytes()) {
                        *byte = drawn;
                    }
                }
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chosen_bytes_are_drawn_in_order_and_then_there_are_none() {
        let random = FakeRandom::of([1, 2, 3]);
        assert_eq!(random.bytes(2), Ok(vec![1, 2]));
        assert_eq!(
            random.bytes(2).unwrap_err().to_string(),
            "the host gave no random bytes: the test has 1 byte left, and 2 were asked for"
        );
        assert_eq!(random.bytes(1), Ok(vec![3]), "nothing was lost on the way");
        assert_eq!(random.bytes(0), Ok(vec![]));
        assert_eq!(
            random.bytes(1).unwrap_err().to_string(),
            "the host gave no random bytes: the test has 0 bytes left, and 1 was asked for"
        );
    }

    /// The first numbers of the generator as its author published them.
    #[test]
    fn a_seed_is_one_sequence_without_end() {
        let random = FakeRandom::seeded(1_234_567);
        for expected in [
            6_457_827_717_110_365_317_u64,
            3_203_168_211_198_807_973,
            9_817_491_932_198_370_423,
        ] {
            assert_eq!(random.bytes(8), Ok(expected.to_le_bytes().to_vec()));
        }
        let (one, again) = (FakeRandom::seeded(1), FakeRandom::seeded(1));
        assert_eq!(one.bytes(20), again.bytes(20));
        assert_ne!(one.bytes(20), one.bytes(20));
    }

    #[test]
    fn its_bytes_are_not_shown() {
        assert_eq!(format!("{:?}", FakeRandom::of([7])), "FakeRandom(..)");
    }
}
