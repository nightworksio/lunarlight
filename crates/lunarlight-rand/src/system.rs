//! The host's randomness.
//!
//! This is the one file of the crate that reaches outside the process. It is
//! compiled wherever the host has a source to draw from: every target but
//! `wasm32-unknown-unknown`, and that one too when the `js` feature says a
//! JavaScript host is beside it.

use crate::{Random, RandomError};

/// The host's own generator, the only source trusted to back a secret.
///
/// Natively this is the operating system's, on `wasm32-wasip2` it is
/// `wasi:random`, and on `wasm32-unknown-unknown`, where this type exists
/// only with the `js` feature, it is `crypto.getRandomValues`. Which system
/// call that is on each platform is `getrandom`'s to know.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemRandom;

impl Random for SystemRandom {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        getrandom::fill(bytes).map_err(unavailable)
    }
}

/// `getrandom`'s refusal as this crate's error, so that `getrandom`'s type
/// is no part of what a caller compiles against. Its message names an
/// operating system's error code or the missing backend, never a byte.
fn unavailable(refused: getrandom::Error) -> RandomError {
    RandomError::Unavailable {
        detail: refused.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_returns_the_requested_number_of_bytes() {
        let bytes = SystemRandom.bytes(24);
        assert_eq!(bytes.map(|bytes| bytes.len()), Ok(24));
    }

    #[test]
    fn two_draws_do_not_come_out_the_same() {
        // Not a statistical test, just that the source is not a fixed
        // constant. Two 24-byte draws colliding is far past astronomically
        // unlikely.
        assert_ne!(SystemRandom.bytes(24), SystemRandom.bytes(24));
    }

    #[test]
    fn a_buffer_is_filled_and_not_left_as_it_was() {
        // 64 bytes all coming out zero is as unlikely as the collision
        // above, so a buffer still zero was never written.
        let mut bytes = [0_u8; 64];
        assert_eq!(SystemRandom.fill(&mut bytes), Ok(()));
        assert_ne!(bytes, [0_u8; 64]);
    }

    #[test]
    fn an_empty_buffer_asks_nothing_of_the_host() {
        assert_eq!(SystemRandom.fill(&mut []), Ok(()));
        assert_eq!(SystemRandom.bytes(0), Ok(Vec::new()));
    }

    #[test]
    fn a_refusal_of_the_host_is_an_error_that_says_so() {
        let refused = unavailable(getrandom::Error::UNSUPPORTED);
        assert_eq!(
            refused,
            RandomError::Unavailable {
                detail: "getrandom: this target is not supported".to_owned(),
            }
        );
        assert_eq!(
            refused.to_string(),
            "the host gave no random bytes: getrandom: this target is not supported"
        );
    }
}
