//! A 32-byte key of the caller's that values are sealed under, in a form
//! that says which version of itself it is.

use std::fmt;

use lunarlight_secret::Secret;

use crate::error::{CryptoError, KeyError, Reason};
use crate::port::{Sealer, Sealing};
use crate::private::SharedKey;

/// The bytes of a [`SealingKey`].
pub const SEALING_KEY_LENGTH: usize = 32;

/// The version of the form a [`SealingKey`] seals in, which is the first
/// byte of what it seals.
pub const SEALING_KEY_VERSION: u8 = 1;

/// The purpose each value's key is derived for, which names the version
/// too: a value whose first byte is changed to another version's opens as
/// neither.
pub const SEALING_KEY_PURPOSE: &str = "lunarlight/sealing-key/1";

/// A key of the caller's own, [`SEALING_KEY_LENGTH`] bytes drawn at random,
/// that seals values with associated data.
///
/// It is for a caller that holds a whole key and has one thing to seal
/// under it. A [`Sealer`] is asked directly where one secret of any length
/// seals for several purposes, or where the cipher is the caller's choice.
///
/// What is sealed is [`SEALING_KEY_VERSION`] as one byte, and then the
/// value as a [`Sealer`] seals it with AES-256-GCM for
/// [`SEALING_KEY_PURPOSE`]: a salt of 16 bytes, a nonce of 12, the
/// ciphertext, and a tag of 16. So it is 45 bytes longer than its value.
/// The salt and the nonce are drawn by the sealer for each value, and no
/// caller hands one over, as two values under one key and nonce give away
/// both and the key that authenticates them (NIST SP 800-38D, appendix A).
///
/// # How many values one key may seal
///
/// As many as there are to seal: 2^64 is within its bound. AES-GCM under
/// one key with nonces drawn at random may seal 2^32 values and no more
/// (NIST SP 800-38D, section 8.3), but each value here is sealed under a
/// key of its own, which HKDF-SHA256 derives with the value's salt. Two of
/// `n` values share a key and a nonce with a chance below `n² / 2^225`,
/// which is under 2^-97 for 2^64 of them. One value is at most the
/// 2^36 - 32 bytes AES-GCM seals under one nonce. A key is replaced because
/// it may have been seen, and not because of a count.
///
/// ```
/// use lunarlight_crypto::SealingKey;
/// use lunarlight_crypto_rustcrypto::RustCrypto;
/// use lunarlight_secret::Secret;
/// use lunarlight_testkit::FakeRandom;
///
/// # lunarlight_testkit::answered(async {
/// // The key is read from where the application keeps its secrets.
/// let key = SealingKey::new(Secret::named("INVITE_KEY", vec![7; 32]))?;
/// // An application draws from its host, as `SystemRandom` does.
/// let crypto = RustCrypto::new(FakeRandom::seeded(1));
/// let sealed = key.seal(&crypto, b"invitation 42", b"ada@example.com").await?;
/// let opened = key.open(&crypto, b"invitation 42", &sealed).await?;
/// assert_eq!(opened.expose(), b"ada@example.com");
/// assert!(key.open(&crypto, b"invitation 43", &sealed).await.is_err());
/// # Ok::<(), lunarlight_crypto::CryptoError>(())
/// # }).unwrap().unwrap();
/// ```
#[derive(Clone)]
pub struct SealingKey(SharedKey);

impl SealingKey {
    /// The key whose bytes are `secret`'s. The secret is kept as it is
    /// handed over, so no copy of the key is made.
    ///
    /// A password is no such key, however long it is: derive one from it
    /// with a password's hash first.
    ///
    /// # Errors
    ///
    /// [`Reason::Invalid`] where it is not [`SEALING_KEY_LENGTH`] bytes.
    pub fn new(secret: Secret<Vec<u8>>) -> Result<Self, KeyError> {
        if secret.expose().len() != SEALING_KEY_LENGTH {
            return Err(KeyError::new(Reason::Invalid).named(secret.name()));
        }
        SharedKey::new(secret).map(Self)
    }

    /// The name of the secret the key was read from, where it has one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.0.name()
    }

    /// The key's bytes, still a secret.
    #[must_use]
    pub const fn secret(&self) -> &Secret<Vec<u8>> {
        self.0.secret()
    }

    /// `plain` sealed by `sealer`, bound to `bound`: data that is not in
    /// what is sealed, and without which it does not open, such as the id
    /// of the record it is kept in.
    ///
    /// # Errors
    ///
    /// Those of [`Sealer::seal`]: [`CryptoError::Unsealable`] where the
    /// host has no random bytes.
    pub fn seal<'a, S: Sealer + ?Sized>(
        &'a self,
        sealer: &'a S,
        bound: &'a [u8],
        plain: &'a [u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send + 'a {
        self.sealed(sealer, bound, plain)
    }

    /// What [`SealingKey::seal`] answers, as a future of a type nobody
    /// names, which `seal` promises is `Send`.
    async fn sealed<S: Sealer + ?Sized>(
        &self,
        sealer: &S,
        bound: &[u8],
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let sealed = sealer.seal(&self.0, sealing(bound), plain).await?;
        Ok([&[SEALING_KEY_VERSION], sealed.as_slice()].concat())
    }

    /// What `sealed` holds, opened by `sealer`, which was sealed under this
    /// key and bound to `bound`.
    ///
    /// # Errors
    ///
    /// [`CryptoError::Unsealed`] where it is of another version, was sealed
    /// under another key or bound to other data, or was changed since.
    pub fn open<'a, S: Sealer + ?Sized>(
        &'a self,
        sealer: &'a S,
        bound: &'a [u8],
        sealed: &'a [u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send + 'a {
        self.opened(sealer, bound, sealed)
    }

    /// What [`SealingKey::open`] answers, as [`SealingKey::sealed`] is what
    /// `seal` does.
    async fn opened<S: Sealer + ?Sized>(
        &self,
        sealer: &S,
        bound: &[u8],
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        let Some((&SEALING_KEY_VERSION, sealed)) = sealed.split_first() else {
            let name = self.name().map(str::to_owned);
            return Err(CryptoError::Unsealed { name });
        };
        sealer.open(&self.0, sealing(bound), sealed).await
    }
}

/// What a value bound to `bound` is sealed for.
const fn sealing(bound: &[u8]) -> Sealing<'_> {
    Sealing::new(SEALING_KEY_PURPOSE, bound)
}

/// Shows the secret's name, never its bytes.
impl fmt::Debug for SealingKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SealingKey").field(self.secret()).finish()
    }
}

/// The redaction, as the secret's own `Display` writes it.
impl fmt::Display for SealingKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.secret(), f)
    }
}

#[cfg(test)]
mod tests;
