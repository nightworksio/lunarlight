//! Recovery codes: what a person keeps on paper for the day their app is
//! gone, each used once.

use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use lunarlight_token::Hash;

use crate::drawn::drawn_hex;
use crate::refused::SignInRefusal;

/// How many recovery codes an account is given at a time.
pub const RECOVERY_CODES: usize = 10;

/// The random bytes of a recovery code: 112 bits, the fewest at which NIST
/// SP 800-63B (section 3.1.2.2) takes a plain hash of a kept code for
/// enough. A shorter one would be guessed back from a copy of the store,
/// and would need a password's slow hash for each code of each try.
pub const RECOVERY_BYTES: usize = 14;

/// The hex digits between two hyphens of a code as it is shown.
const GROUP: usize = 4;

/// An account's recovery codes, as it is shown them once. Its `Debug` shows
/// none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryCodes(Vec<Secret<String>>);

impl RecoveryCodes {
    /// The codes, each 28 hex digits in groups of four with a `-` between
    /// them. A person types one in either case, with the hyphens, with
    /// spaces or with neither.
    #[must_use]
    pub fn codes(&self) -> &[Secret<String>] {
        &self.0
    }
}

/// The recovery codes an account has left, each as the SHA-256 of its
/// digits.
#[derive(Clone)]
pub(super) struct Recovery(Vec<Hash>);

impl Recovery {
    /// [`RECOVERY_CODES`] codes drawn from `random`, and what is kept of
    /// them.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Unrandom`] where nothing could be drawn.
    pub(super) fn drawn<R: Random + ?Sized>(
        random: &R,
    ) -> Result<(RecoveryCodes, Self), SignInRefusal> {
        let mut shown = Vec::new();
        let mut kept = Vec::new();
        for _ in 0..RECOVERY_CODES {
            let digits = drawn_hex(random, RECOVERY_BYTES)?;
            kept.push(Hash::of(digits.expose()));
            shown.push(grouped(digits.expose()));
        }
        Ok((RecoveryCodes(shown), Self(kept)))
    }

    /// How many are left.
    pub(super) const fn left(&self) -> usize {
        self.0.len()
    }

    /// Whether `typed` is one of them, which is then gone.
    ///
    /// It is compared with each in constant time, whether an earlier one
    /// was the same or not.
    pub(super) fn spend(&mut self, typed: &Secret<String>) -> bool {
        let digits: Secret<String> = Secret::new(
            typed
                .expose()
                .chars()
                .filter(|character| !matches!(character, '-' | ' '))
                .map(|digit| digit.to_ascii_lowercase())
                .collect::<String>(),
        );
        let presented = Hash::of(digits.expose());
        let before = self.left();
        self.0.retain(|kept| *kept != presented);
        self.left() < before
    }

    /// The codes `written` keeps, where it keeps nothing else.
    pub(super) fn read(written: &str) -> Option<Self> {
        written
            .split_ascii_whitespace()
            .map(|hash| Hash::read(hash).ok())
            .collect::<Option<Vec<Hash>>>()
            .map(Self)
    }

    /// Them, as the store keeps them: their hashes, a space between two.
    pub(super) fn written(&self) -> String {
        let hashes: Vec<String> = self.0.iter().map(ToString::to_string).collect();
        hashes.join(" ")
    }
}

/// `digits` as a person is shown them.
fn grouped(digits: &str) -> Secret<String> {
    let mut shown = String::new();
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && place.is_multiple_of(GROUP) {
            shown.push('-');
        }
        shown.push(digit);
    }
    Secret::new(shown)
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::FakeRandom;

    use super::*;

    fn typed(text: &str) -> Secret<String> {
        Secret::new(text.to_owned())
    }

    #[test]
    fn a_code_is_shown_in_groups_and_kept_as_the_hash_of_its_digits() {
        let bytes: Vec<u8> = (0..140).collect();
        let (shown, kept) = Recovery::drawn(&FakeRandom::of(bytes)).unwrap();
        assert_eq!(shown.codes().len(), RECOVERY_CODES);
        assert_eq!(kept.left(), RECOVERY_CODES);
        let first = shown.codes()[0].expose();
        assert_eq!(first, "0001-0203-0405-0607-0809-0a0b-0c0d");
        let digits = Hash::of("000102030405060708090a0b0c0d");
        assert!(kept.written().starts_with(&format!("{digits} sha256:")));
        assert!(!format!("{shown:?}").contains("0001"));
    }

    #[test]
    fn a_code_is_spent_once_however_it_is_typed() {
        let (shown, mut kept) = Recovery::drawn(&FakeRandom::seeded(3)).unwrap();
        let code = |place: usize| shown.codes()[place].expose().clone();
        assert!(!kept.spend(&typed("")));
        assert!(!kept.spend(&typed(&code(0)[1..])));
        assert_eq!(kept.left(), 10);
        assert!(kept.spend(&typed(&code(0))));
        assert_eq!(kept.left(), 9);
        assert!(!kept.spend(&typed(&code(0))));
        assert!(kept.spend(&typed(&code(9).replace('-', "").to_uppercase())));
        assert!(kept.spend(&typed(&code(4).replace('-', " "))));
        assert_eq!(kept.left(), 7);
    }

    #[test]
    fn what_is_kept_reads_back_and_nothing_else_does() {
        let (_, kept) = Recovery::drawn(&FakeRandom::seeded(3)).unwrap();
        let written = kept.written();
        assert_eq!(Recovery::read(&written).unwrap().written(), written);
        assert_eq!(Recovery::read("").unwrap().left(), 0);
        assert!(Recovery::read(&format!("{written} sha256:no")).is_none());
    }

    #[test]
    fn no_codes_are_given_where_not_all_could_be_drawn() {
        let short = FakeRandom::of(vec![7; 139]);
        assert_eq!(Recovery::drawn(&short).err(), Some(SignInRefusal::Unrandom));
    }
}
