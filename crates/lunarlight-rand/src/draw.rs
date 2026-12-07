//! A number of 16 bits drawn from a source.

use crate::Random;

/// Two random bytes from `random`, read as a big-endian number, or nothing
/// where the host has none to give.
///
/// It is the draw a wait is spread by: a client that retries moves each
/// wait by a share of it, so that clients that failed together do not all
/// try again at once. A draw only spreads a wait, so a caller that cannot
/// draw waits all of it rather than stopping, and the error is not kept.
pub fn draw<R: Random + ?Sized>(random: &R) -> Option<u16> {
    let mut bytes = [0; 2];
    random.fill(&mut bytes).ok()?;
    Some(u16::from_be_bytes(bytes))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::RandomError;

    /// A source that answers the bytes it holds, then none.
    struct Held(Mutex<Vec<u8>>);

    impl Random for Held {
        fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
            let mut held = self.0.lock().map_err(|_| RandomError::Unavailable {
                detail: "poisoned".to_owned(),
            })?;
            if held.len() < bytes.len() {
                return Err(RandomError::Unavailable {
                    detail: "spent".to_owned(),
                });
            }
            let rest = held.split_off(bytes.len());
            bytes.copy_from_slice(&held);
            *held = rest;
            Ok(())
        }
    }

    #[test]
    fn a_draw_is_two_bytes_big_endian_or_none_where_the_host_has_none() {
        let random = Held(Mutex::new(vec![0x12, 0x34, 0xff]));
        assert_eq!(draw(&random), Some(0x1234));
        assert_eq!(draw(&random), None);
    }
}
