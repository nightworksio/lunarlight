//! Values sealed in a sealed box and opened again in pure Rust, byte for
//! byte as libsodium's `crypto_box_seal` and `crypto_box_seal_open` write
//! and read them.
//!
//! A sealed box is libsodium's `crypto_box_easy` under a key pair made for
//! the one value, with that pair's public half before it. Each step is
//! written out here from its primitive, so that nothing between them is a
//! second copy of a library already in the build:
//!
//! 1. X25519 of the sender's private half and the recipient's public half
//!    (`crypto_scalarmult`), refused where it is all zeros: that is the
//!    secret any key shares with a point of small order, and libsodium
//!    refuses it too.
//! 2. `HSalsa20` of that secret and sixteen zero bytes, the key of the box
//!    (`crypto_box_beforenm`).
//! 3. The nonce: `BLAKE2b`, 24 bytes long, of the ephemeral public half and
//!    the recipient's (`crypto_box_seal_nonce`).
//! 4. `XSalsa20` under that key and nonce. Its first 32 bytes of keystream
//!    are the Poly1305 key; the rest encrypts the value, and Poly1305 of
//!    the ciphertext is the tag, written before it (`crypto_secretbox`).

use std::future::{Future, ready};

use blake2::Blake2b;
use blake2::digest::consts::U24;
use blake2::digest::{Digest as _, FixedOutput as _};
use curve25519_dalek::montgomery::MontgomeryPoint;
use lunarlight_bytes::Reader;
use lunarlight_crypto::{
    BOX_KEY_LENGTH, BOX_SEAL_BYTES, BoxPrivateKey, BoxPublicKey, BoxSealer, CryptoError,
};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use poly1305::Poly1305;
use poly1305::universal_hash::KeyInit as _;
use salsa20::XSalsa20;
use salsa20::cipher::consts::U10;
use salsa20::cipher::{KeyIvInit as _, StreamCipher as _};
use subtle::ConstantTimeEq as _;
use zeroize::Zeroizing;

use crate::RustCrypto;

/// The bytes of a Poly1305 tag.
const TAG_LENGTH: usize = 16;

/// The bytes of the nonce of a box.
const NONCE_LENGTH: usize = 24;

/// The secret `private` shares with `public`, or `None` where it is all
/// zeros, which it is with a point of small order whatever the private key.
/// The check runs in the same time whatever the secret holds.
fn shared(
    private: &[u8; BOX_KEY_LENGTH],
    public: &[u8; BOX_KEY_LENGTH],
) -> Option<Zeroizing<[u8; BOX_KEY_LENGTH]>> {
    let secret = Zeroizing::new(MontgomeryPoint(*public).mul_clamped(*private).to_bytes());
    let zero: bool = secret.ct_eq(&[0; BOX_KEY_LENGTH]).into();
    (!zero).then_some(secret)
}

/// The public half of `private`.
fn public_of(private: &[u8; BOX_KEY_LENGTH]) -> [u8; BOX_KEY_LENGTH] {
    MontgomeryPoint::mul_base_clamped(*private).to_bytes()
}

/// The nonce of a box sealed with the ephemeral public half `ephemeral` for
/// the recipient `to`.
fn nonce(ephemeral: &[u8; BOX_KEY_LENGTH], to: &[u8; BOX_KEY_LENGTH]) -> [u8; NONCE_LENGTH] {
    let mut hash = Blake2b::<U24>::new();
    hash.update(ephemeral);
    hash.update(to);
    hash.finalize_fixed().into()
}

/// `XSalsa20` under the key `HSalsa20` makes of `secret`, with `nonce`, and
/// the Poly1305 key its first 32 bytes of keystream are.
fn cipher(
    secret: &[u8; BOX_KEY_LENGTH],
    nonce: &[u8; NONCE_LENGTH],
) -> (XSalsa20, Zeroizing<[u8; BOX_KEY_LENGTH]>) {
    let key = Zeroizing::new(salsa20::hsalsa::<U10>(secret.into(), &[0; 16].into()));
    let mut stream = XSalsa20::new(&key, nonce.into());
    let mut mac = Zeroizing::new([0; BOX_KEY_LENGTH]);
    stream.apply_keystream(mac.as_mut_slice());
    (stream, mac)
}

/// The Poly1305 tag of `text` under `key`.
fn tag(key: &[u8; BOX_KEY_LENGTH], text: &[u8]) -> [u8; TAG_LENGTH] {
    Poly1305::new(key.into()).compute_unpadded(text).into()
}

/// What `sealed` holds, opened under `key`, in a buffer moved into the
/// secret it is answered as.
fn opened(key: &BoxPrivateKey, sealed: &[u8]) -> Option<Secret<Vec<u8>>> {
    let mut reader = Reader::new(sealed);
    let ephemeral: [u8; BOX_KEY_LENGTH] = reader.array().ok()?;
    let given: [u8; TAG_LENGTH] = reader.array().ok()?;
    let text = reader.left();
    let private = key.secret().expose();
    let secret = shared(private, &ephemeral)?;
    let (mut stream, mac) = cipher(&secret, &nonce(&ephemeral, &public_of(private)));
    let holds: bool = tag(&mac, text).ct_eq(&given).into();
    if !holds {
        return None;
    }
    let mut plain = Zeroizing::new(text.to_vec());
    stream.apply_keystream(plain.as_mut_slice());
    Some(Secret::new(std::mem::take(&mut *plain)))
}

/// `plain` sealed for `to` with the ephemeral `private` half and the
/// `secret` it shares with `to`: the ephemeral public half, the tag and the
/// ciphertext, in one buffer of their size, which holds the plain text only
/// until it is encrypted in place.
fn boxed(
    private: &[u8; BOX_KEY_LENGTH],
    secret: &[u8; BOX_KEY_LENGTH],
    to: &BoxPublicKey,
    plain: &[u8],
) -> Option<Vec<u8>> {
    let ephemeral = public_of(private);
    let (mut stream, mac) = cipher(secret, &nonce(&ephemeral, to.as_bytes()));
    let mut sealed = Zeroizing::new(Vec::with_capacity(plain.len().checked_add(BOX_SEAL_BYTES)?));
    sealed.extend_from_slice(&ephemeral);
    sealed.extend_from_slice(&[0; TAG_LENGTH]);
    sealed.extend_from_slice(plain);
    let (head, text) = sealed.split_at_mut_checked(BOX_SEAL_BYTES)?;
    stream.apply_keystream(text);
    head.last_chunk_mut::<TAG_LENGTH>()?
        .copy_from_slice(&tag(&mac, text));
    Some(std::mem::take(&mut *sealed))
}

impl<R: Random> RustCrypto<R> {
    /// `plain` sealed in a box for `to`, as [`BoxSealer::seal_box`] answers
    /// it, at once.
    ///
    /// The 32 bytes of the ephemeral private half are drawn from the source
    /// of random bytes, as libsodium's `crypto_box_keypair` draws them, and
    /// zeroed once the box is made.
    ///
    /// # Errors
    ///
    /// As [`BoxSealer::seal_box`]: [`CryptoError::Unsealable`] where the
    /// source has no bytes, and [`CryptoError::Refused`] where `to` is a
    /// point of small order.
    pub fn sealed_box(&self, to: &BoxPublicKey, plain: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let mut private = Zeroizing::new([0; BOX_KEY_LENGTH]);
        self.random
            .fill(private.as_mut_slice())
            .map_err(|_| CryptoError::Unsealable { name: None })?;
        let secret = shared(&private, to.as_bytes()).ok_or(CryptoError::Refused { name: None })?;
        boxed(&private, &secret, to, plain).ok_or(CryptoError::Unsealable { name: None })
    }
}

/// Opening a box and the public half of a key draw nothing, so an
/// implementation made with no source of random bytes does both.
impl<R> RustCrypto<R> {
    /// What `sealed` holds, as [`BoxSealer::open_box`] answers it, at once.
    ///
    /// # Errors
    ///
    /// As [`BoxSealer::open_box`].
    pub fn opened_box(
        &self,
        key: &BoxPrivateKey,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        opened(key, sealed).ok_or_else(|| CryptoError::Unsealed {
            name: key.name().map(str::to_owned),
        })
    }

    /// The public half of `key`, as [`BoxSealer::box_public`] answers it,
    /// at once. Any 32 bytes are a private key, so it has one whatever they
    /// are.
    #[must_use]
    pub fn box_public_half(&self, key: &BoxPrivateKey) -> BoxPublicKey {
        BoxPublicKey::from(public_of(key.secret().expose()))
    }
}

impl<R: Random> BoxSealer for RustCrypto<R> {
    fn seal_box(
        &self,
        to: &BoxPublicKey,
        plain: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(self.sealed_box(to, plain))
    }

    fn open_box(
        &self,
        key: &BoxPrivateKey,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        ready(self.opened_box(key, sealed))
    }

    fn box_public(
        &self,
        key: &BoxPrivateKey,
    ) -> impl Future<Output = Result<BoxPublicKey, CryptoError>> + Send {
        ready(Ok(self.box_public_half(key)))
    }
}

#[cfg(test)]
mod tests;
