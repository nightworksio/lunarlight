//! The random bytes a host hands beside a request, which an engine draws a
//! challenge, a nonce, an id or a code from: a host that cannot be called
//! back hands them before it calls in, as it tells the time.

use std::sync::{Mutex, PoisonError};

use lunarlight_rand::{Random, RandomError};

/// The bytes the host handed, each drawn once, in order.
///
/// They are read where the host keeps them and copied nowhere but into
/// what draws them, so no copy is left here to wipe: the host's own is the
/// host's, which wipes it once the call is answered.
pub(crate) struct Handed<'h> {
    handed: &'h [u8],
    /// How many of them were drawn.
    drawn: Mutex<usize>,
}

impl<'h> Handed<'h> {
    /// The bytes `random` holds, to be drawn in order.
    pub(crate) const fn new(random: &'h [u8]) -> Self {
        Self {
            handed: random,
            drawn: Mutex::new(0),
        }
    }
}

impl Random for Handed<'_> {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        let mut drawn = self.drawn.lock().unwrap_or_else(PoisonError::into_inner);
        let left = self.handed.get(*drawn..).unwrap_or_default();
        let Some((part, _)) = left.split_at_checked(bytes.len()) else {
            return Err(RandomError::TooFew);
        };
        bytes.copy_from_slice(part);
        *drawn = drawn.saturating_add(part.len());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bytes_handed_are_drawn_in_order_and_once() {
        let handed = Handed::new(&[1, 2, 3, 4, 5]);
        let mut two = [0; 2];
        handed.fill(&mut two).unwrap();
        assert_eq!(two, [1, 2]);
        handed.fill(&mut two).unwrap();
        assert_eq!(two, [3, 4]);
        // A refusal that quotes nobody, so a module that draws from a host
        // alone carries no rules of withholding.
        assert_eq!(handed.fill(&mut two), Err(RandomError::TooFew));
        let mut one = [0; 1];
        handed.fill(&mut one).unwrap();
        assert_eq!(one, [5]);
        assert!(handed.fill(&mut one).is_err());
        handed.fill(&mut []).unwrap();
    }
}
