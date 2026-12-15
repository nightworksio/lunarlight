//! A hash made and a password checked, with the functions each form names.

use argon2::{Algorithm, Argon2, Params, Version};
use blowfish::Blowfish;
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use sha2::Sha512;
use zeroize::Zeroizing;

use super::{
    ARGON2_HASH_BYTES, BCRYPT_HASH_BYTES, FEWEST_SALT_BYTES, Hashing, MOST_BCRYPT_BYTES,
    MOST_SALT_BYTES, Making, PasswordError, PasswordHash, QT_HASH_BYTES, SALT_LENGTH,
};

/// The text bcrypt encrypts 64 times under the key it has set up,
/// `OrpheanBeholderScryDoubt`, as six big-endian words.
const ORPHEAN: [u32; 6] = [
    0x4f72_7068,
    0x6561_6e42,
    0x6568_6f6c,
    0x6465_7253,
    0x6372_7944,
    0x6f75_6274,
];

impl PasswordHash {
    /// `password` hashed as `making` says, salted with
    /// [`SALT_LENGTH`] bytes drawn from `random`: a [`Hashing`], held to
    /// the floor of cost, or one made with [`Hashing::below_floor`].
    ///
    /// # Errors
    ///
    /// [`PasswordError::Unsalted`] where `random` has no bytes for the salt,
    /// and otherwise as [`PasswordHash::salted`].
    pub fn make(
        making: impl Into<Making>,
        password: &Secret<String>,
        random: &impl Random,
    ) -> Result<Self, PasswordError> {
        let mut salt = [0; SALT_LENGTH];
        random
            .fill(&mut salt)
            .map_err(|_| PasswordError::Unsalted)?;
        Self::salted(making, password, &salt)
    }

    /// `password` hashed as `making` says with the `salt` given: the same
    /// hash every time, for a caller that keeps its own source of salt, and
    /// for a test.
    ///
    /// # Errors
    ///
    /// For bcrypt, [`PasswordError::TooLong`] where the password is longer
    /// than the 72 bytes it reads, and [`PasswordError::NulByte`] where it
    /// holds a NUL. [`PasswordError::Invalid`] where no hash is made with
    /// the parameters, or with a salt of this length: bcrypt takes 16 bytes,
    /// and the others 8 to 64. [`PasswordError::BelowFloor`] where the hash
    /// would cost less than the floor and `making` holds it there. They are
    /// asked in that order.
    pub fn salted(
        making: impl Into<Making>,
        password: &Secret<String>,
        salt: &[u8],
    ) -> Result<Self, PasswordError> {
        let making = making.into();
        let hashing = making.hashing();
        let password = password.expose().as_bytes();
        let (salt_fits, length) = match hashing {
            Hashing::Argon2id { .. } => (salt_between(salt), ARGON2_HASH_BYTES),
            Hashing::Bcrypt { .. } => {
                if password.len() > MOST_BCRYPT_BYTES {
                    return Err(PasswordError::TooLong);
                }
                if password.contains(&0) {
                    return Err(PasswordError::NulByte);
                }
                (salt.len() == SALT_LENGTH, BCRYPT_HASH_BYTES)
            }
            Hashing::QtPbkdf2Sha512 { .. } => (salt_between(salt), QT_HASH_BYTES),
        };
        if !hashing.valid() || !salt_fits {
            return Err(PasswordError::Invalid);
        }
        if making.floored() && !hashing.meets_floor() {
            return Err(PasswordError::BelowFloor);
        }
        let hash = derived(hashing, password, salt, length).ok_or(PasswordError::Invalid)?;
        Ok(Self {
            hashing,
            letter: 'b',
            salt: salt.to_vec(),
            hash,
        })
    }

    /// Whether `password` is the one this was made of, its hash compared
    /// in time that says nothing of where it differs.
    ///
    /// A bcrypt hash is checked on the first 72 bytes of the password, as
    /// every implementation checks it, and a password holding a NUL does
    /// not check against one, since bcrypt would have stopped reading it
    /// there.
    #[must_use]
    pub fn verifies(&self, password: &Secret<String>) -> bool {
        let password = password.expose().as_bytes();
        if matches!(self.hashing, Hashing::Bcrypt { .. }) && password.contains(&0) {
            return false;
        }
        let length = self.hash.expose().len();
        derived(self.hashing, password, &self.salt, length).is_some_and(|hash| hash == self.hash)
    }
}

/// Whether an Argon2id or a Qt hash is made with `salt`.
const fn salt_between(salt: &[u8]) -> bool {
    salt.len() >= FEWEST_SALT_BYTES && salt.len() <= MOST_SALT_BYTES
}

/// The `length` bytes `hashing` derives from `password` and `salt`, held as
/// a secret, or none where its function refuses them.
fn derived(
    hashing: Hashing,
    password: &[u8],
    salt: &[u8],
    length: usize,
) -> Option<Secret<Vec<u8>>> {
    let mut hash = Zeroizing::new(vec![0; length]);
    match hashing {
        Hashing::Argon2id {
            memory,
            passes,
            lanes,
        } => {
            let parameters = Params::new(memory, passes, lanes, Some(length)).ok()?;
            Argon2::new(Algorithm::Argon2id, Version::V0x13, parameters)
                .hash_password_into(password, salt, &mut hash)
                .ok()?;
        }
        Hashing::Bcrypt { cost } => {
            let salt = <&[u8; SALT_LENGTH]>::try_from(salt).ok()?;
            let encrypted = bcrypt(cost, salt, password)?;
            hash.copy_from_slice(encrypted.get(..length)?);
        }
        Hashing::QtPbkdf2Sha512 { iterations } => {
            pbkdf2::pbkdf2_hmac::<Sha512>(password, salt, iterations, &mut hash);
        }
    }
    Some(Secret::new(std::mem::take(&mut *hash)))
}

/// The 24 bytes bcrypt encrypts at `cost` under `salt` and the key
/// `password` is: its first 72 bytes and the NUL that ends it, where there
/// is room for one. The key is set up with the salt, then again with the
/// key and the salt in turn 2^cost times, and `OrpheanBeholderScryDoubt`
/// encrypted 64 times under it. None where the cost is past 31, which the
/// caller has refused before.
fn bcrypt(cost: u32, salt: &[u8; SALT_LENGTH], password: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    let rounds = 1_u64.checked_shl(cost).filter(|_| cost <= 31)?;
    let mut key = Zeroizing::new(Vec::with_capacity(MOST_BCRYPT_BYTES));
    key.extend(password.iter().take(MOST_BCRYPT_BYTES));
    if key.len() < MOST_BCRYPT_BYTES {
        key.push(0);
    }
    let mut state = Blowfish::bc_init_state();
    state.salted_expand_key(salt, &key);
    for _ in 0..rounds {
        state.bc_expand_key(&key);
        state.bc_expand_key(salt);
    }
    // The words are the hash before it is written out, so they are wiped as
    // the key and the state are.
    let mut text = Zeroizing::new(ORPHEAN);
    for [left, right] in text.as_chunks_mut::<2>().0 {
        for _ in 0..64 {
            [*left, *right] = state.bc_encrypt([*left, *right]);
        }
    }
    Some(Zeroizing::new(
        text.iter().flat_map(|word| word.to_be_bytes()).collect(),
    ))
}
