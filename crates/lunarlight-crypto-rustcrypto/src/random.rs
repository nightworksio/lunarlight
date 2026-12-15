//! The source of random bytes the libraries are handed: the port, in the
//! shape they ask for.

use lunarlight_rand::{Random, RandomError};
use rsa::rand_core::{TryCryptoRng, TryRng};

/// A [`Random`] as the generator the libraries draw from. Every draw goes to
/// the port, and a draw the host could not make is an error the library
/// stops at: nothing is ever made from bytes that were not drawn.
pub(crate) struct Drawn<'a, R>(pub(crate) &'a R);

impl<R: Random> TryRng for Drawn<'_, R> {
    type Error = RandomError;

    fn try_next_u32(&mut self) -> Result<u32, RandomError> {
        let mut bytes = [0; 4];
        self.0.fill(&mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }

    fn try_next_u64(&mut self) -> Result<u64, RandomError> {
        let mut bytes = [0; 8];
        self.0.fill(&mut bytes)?;
        Ok(u64::from_le_bytes(bytes))
    }

    fn try_fill_bytes(&mut self, bytes: &mut [u8]) -> Result<(), RandomError> {
        self.0.fill(bytes)
    }
}

/// The port answers bytes fit to make a secret from, or an error.
impl<R: Random> TryCryptoRng for Drawn<'_, R> {}

/// A [`Drawn`] that keeps the first error the port answered, for a caller
/// that says why the library made nothing: the library answers a draw it
/// could not make with an error of its own, which says nothing of the
/// host's.
pub(crate) struct Recorded<'a, R> {
    drawn: Drawn<'a, R>,
    failed: Option<RandomError>,
}

impl<'a, R: Random> Recorded<'a, R> {
    /// A generator over `random` that has failed at nothing yet.
    pub(crate) const fn new(random: &'a R) -> Self {
        Self {
            drawn: Drawn(random),
            failed: None,
        }
    }

    /// The first error the port answered, where it answered one.
    pub(crate) fn failed(self) -> Option<RandomError> {
        self.failed
    }

    /// `answer`, with its error kept where it is the first.
    fn kept<T>(&mut self, answer: Result<T, RandomError>) -> Result<T, RandomError> {
        if let Err(error) = &answer {
            self.failed.get_or_insert_with(|| error.clone());
        }
        answer
    }
}

impl<R: Random> TryRng for Recorded<'_, R> {
    type Error = RandomError;

    fn try_next_u32(&mut self) -> Result<u32, RandomError> {
        let answer = self.drawn.try_next_u32();
        self.kept(answer)
    }

    fn try_next_u64(&mut self) -> Result<u64, RandomError> {
        let answer = self.drawn.try_next_u64();
        self.kept(answer)
    }

    fn try_fill_bytes(&mut self, bytes: &mut [u8]) -> Result<(), RandomError> {
        let answer = self.drawn.try_fill_bytes(bytes);
        self.kept(answer)
    }
}

/// What it draws is the port's.
impl<R: Random> TryCryptoRng for Recorded<'_, R> {}

#[cfg(test)]
mod tests;
