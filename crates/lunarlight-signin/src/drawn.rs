//! Random bytes drawn for a credential a person is shown, written in hex:
//! one case and no letter that reads as a digit, so what is typed or read
//! aloud has one spelling.

use lunarlight_encoding::encode_hex;
use lunarlight_rand::Random;
use lunarlight_secret::Secret;

use crate::refused::SignInRefusal;

/// `count` bytes drawn from `random`, in lower-case hex.
///
/// # Errors
///
/// [`SignInRefusal::Unrandom`] where `random` had none to give: nothing
/// guessable is made in their place.
pub(crate) fn drawn_hex<R: Random + ?Sized>(
    random: &R,
    count: usize,
) -> Result<Secret<String>, SignInRefusal> {
    let mut bytes = vec![0; count];
    random
        .fill(&mut bytes)
        .map_err(|_| SignInRefusal::Unrandom)?;
    // Held as a secret from here, so the bytes are wiped once written.
    let bytes = Secret::<Vec<u8>>::new(bytes);
    Ok(Secret::new(encode_hex(bytes.expose())))
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::FakeRandom;

    use super::*;

    #[test]
    fn the_bytes_drawn_are_written_in_hex_and_none_are_made_up() {
        let random = FakeRandom::of(vec![0, 0xab, 0x10]);
        assert_eq!(drawn_hex(&random, 2).unwrap().expose(), "00ab");
        assert_eq!(drawn_hex(&random, 2), Err(SignInRefusal::Unrandom));
    }
}
