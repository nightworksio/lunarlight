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

#[cfg(test)]
mod tests;
