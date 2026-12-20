//! The random bytes a host hands beside a request, which an engine draws a
//! challenge, a nonce, an id or a code from: a host that cannot be called
//! back hands them before it calls in, as it tells the time.

use std::sync::{Mutex, PoisonError};

use lunarlight_rand::{Random, RandomError};

/// The bytes the host handed, each drawn once, in order.
pub(crate) struct Handed(Mutex<Vec<u8>>);

impl Handed {
    /// The bytes `random` holds, to be drawn in order.
    pub(crate) fn new(random: &[u8]) -> Self {
        Self(Mutex::new(random.to_vec()))
    }
}

impl Random for Handed {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        let mut handed = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if handed.len() < bytes.len() {
            return Err(RandomError::Unavailable {
                detail: "the host handed too few random bytes".to_owned(),
            });
        }
        let drawn: Vec<u8> = handed.drain(..bytes.len()).collect();
        bytes.copy_from_slice(&drawn);
        Ok(())
    }
}

impl Drop for Handed {
    /// The bytes no engine drew are wiped: what was left of a nonce's or a
    /// code's may be the next one's.
    fn drop(&mut self) {
        let handed = self.0.get_mut().unwrap_or_else(PoisonError::into_inner);
        handed.fill(0);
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
        assert!(handed.fill(&mut two).is_err());
    }
}
