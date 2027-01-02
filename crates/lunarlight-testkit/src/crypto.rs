//! Signing, verifying and sealing with no cryptography in them.

use lunarlight_crypto::{
    Algorithm, BOX_KEY_LENGTH, BOX_SEAL_BYTES, BoxPrivateKey, BoxPublicKey, BoxSealer, CryptoError,
    KeyKind, NONCE_LENGTH, PrivateKey, PublicKey, SEALED_SALT_LENGTH, Sealer, Sealing, SharedKey,
    Signer, SigningKey, TAG_LENGTH, Verifier, VerifyingKey,
};
use lunarlight_secret::Secret;

use crate::awaited::awaited;
use crate::held::Held;
use crate::mix::next;

/// The bytes of the modulus of the public key that stands in for an RSA
/// key's, and so of a signature made with one: those of a 2048-bit key.
const RSA_BYTES: usize = 256;

/// The public exponent of that key: 65 537, as nearly every RSA key has.
const RSA_EXPONENT: [u8; 3] = [1, 0, 1];

/// The first byte of an elliptic curve point written with both coordinates.
const UNCOMPRESSED: u8 = 0x04;

/// The bytes a sealed value starts with: a salt and a nonce.
const DRAWN: usize = SEALED_SALT_LENGTH.saturating_add(NONCE_LENGTH);

/// A [`Signer`], a [`Verifier`], a [`Sealer`], a [`BoxSealer`], a
/// [`KeyAgreement`](lunarlight_crypto::KeyAgreement) and a
/// [`PushSealer`](lunarlight_crypto::PushSealer) that do no cryptography.
///
/// It is for the test of what stands around a signature or a sealed value:
/// that the right key, algorithm, message, purpose and bound data reach the
/// port, and that what it answers is carried on. It protects nothing. A
/// signature is a mixing of the algorithm, the key and the message that
/// anyone who can read this file can make, and a sealed value is its plain
/// bytes under a mask made the same way. No test of this fake says anything
/// about an adapter that signs or seals for real.
///
/// What it keeps of the ports' contract:
///
/// - A signature is as long as the algorithm's is, the same for the same
///   key, algorithm and message, and holds for nothing else.
/// - A key that is not of the kind the algorithm takes is
///   [`CryptoError::WrongKey`], and an algorithm that is checked and never
///   made ([`Algorithm::signs`]) is [`CryptoError::Unsupported`] to sign
///   with, as with a real implementation; such a signature is still
///   checked, so a test makes the one it checks with
///   [`FakeCrypto::signature_of`].
/// - A sealed value is a salt of [`SEALED_SALT_LENGTH`] bytes, a nonce of
///   [`NONCE_LENGTH`] bytes, as many bytes as the plain value has, and a tag
///   of [`TAG_LENGTH`] bytes, and it opens only under the same key, for the
///   same purpose, bound to the same data, with the same cipher and
///   unchanged. The salt and the nonce each end in a number that counts up
///   from one, the same in both, so two values sealed by one fake differ in
///   either, and a test knows each.
/// - A value in the earlier form is the same without the salt. The fake
///   opens one where [`Sealer::open_earlier`] is asked and not otherwise,
///   and seals none: a test makes what it finds in a store with
///   [`FakeCrypto::sealed_earlier`].
/// - A sealed box is [`BOX_SEAL_BYTES`] longer than its value, and opens
///   only under the private key whose public half it was sealed for, and
///   unchanged. Its first 32 bytes count up from one as the nonce does.
///   The public half of a box's private key is a stand-in made from its
///   bytes, which [`BoxSealer::box_public`] answers.
/// - Two agreement keys agree the same secret whichever side asks, where
///   each is handed the stand-in public half of the other, which
///   [`KeyAgreement::agreement_public`](lunarlight_crypto::KeyAgreement::agreement_public)
///   answers. A private key whose scalar is zero or not below the curve's
///   order is [`CryptoError::Refused`], as the port has it; a point is
///   taken as it is, since nothing here knows the curve.
/// - A push message and a coded body start with a header as the content
///   coding writes one: a salt that counts up from one, the record size and
///   the key id, which for a push message is a stand-in public half made
///   for it. Each opens only under its keys, unchanged, and without its
///   padding; a push message and its padding past
///   [`MOST_PUSH_BYTES`](lunarlight_crypto::MOST_PUSH_BYTES) are
///   [`CryptoError::TooLong`], and a record size or a key id the coding
///   cannot write is [`CryptoError::Uncodable`], before the salt is
///   counted.
///
/// Every suite of the crypto ports in [`conformance`](crate::conformance)
/// holds of it, as each holds of an implementation that does the
/// cryptography, so what the prose above says is also run.
///
/// The public half it answers for a private key is a stand-in made from the
/// key's bytes, not the half the key has outside a test: only this fake pairs
/// the two, so a signature it makes is checked against the key its
/// [`Signer::public`] answers.
///
/// It holds no key. Its `Debug` shows nothing of what it was handed.
#[derive(Debug, Default)]
pub struct FakeCrypto(Held<State>);

#[derive(Default)]
struct State {
    fails: Option<CryptoError>,
    sealed: u64,
    /// Whether it refuses every call.
    refuses: bool,
    /// The signature it makes of every message, where a test said.
    signs: Option<Vec<u8>>,
}

/// Bytes mixed into one number, and the bytes that number gives.
///
/// This is `SplitMix64` fed a word at a time. It spreads its input well
/// enough that two inputs a test tells apart give different bytes, and it
/// is no hash that resists anyone.
struct Mixed(u64);

impl Mixed {
    /// A mixing for one use, so that a signature is never a tag or a mask.
    fn of(usage: &str) -> Self {
        Self(0).part(usage.as_bytes())
    }

    fn word(mut self, word: u64) -> Self {
        let mut state = self.0 ^ word;
        self.0 = next(&mut state);
        self
    }

    /// Mixes in `bytes`, their length first: two parts that run together to
    /// the same bytes are then mixed apart.
    fn part(self, bytes: &[u8]) -> Self {
        let length = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        bytes.chunks(8).fold(self.word(length), |mixed, chunk| {
            let mut word = [0; 8];
            for (byte, given) in word.iter_mut().zip(chunk) {
                *byte = *given;
            }
            mixed.word(u64::from_le_bytes(word))
        })
    }

    /// `length` bytes of what was mixed, eight to a step.
    fn bytes(mut self, length: usize) -> Vec<u8> {
        std::iter::repeat_with(|| next(&mut self.0).to_le_bytes())
            .flatten()
            .take(length)
            .collect()
    }
}

/// The name of the secret a key was read from, as an error carries it.
fn named(name: Option<&str>) -> Option<String> {
    name.map(str::to_owned)
}

/// The public key that stands in for the public half of `key`.
fn stand_in(key: &PrivateKey) -> Result<PublicKey, CryptoError> {
    let mixed = Mixed::of("public").part(key.pkcs8_der().expose());
    let made = match key.kind() {
        KeyKind::Ed25519 => PublicKey::ed25519(&mixed.bytes(lunarlight_crypto::ED25519_LENGTH)),
        KeyKind::Ec(curve) => {
            let mut point = vec![UNCOMPRESSED];
            point.extend(mixed.bytes(curve.length().saturating_mul(2)));
            PublicKey::ec(curve, &point)
        }
        // An RSA key, the one kind of private key that is left.
        _ => {
            let mut modulus = mixed.bytes(RSA_BYTES);
            // The first bit is set, as a modulus of this length has it.
            if let Some(first) = modulus.first_mut() {
                *first |= 0x80;
            }
            PublicKey::rsa(&modulus, &RSA_EXPONENT)
        }
    };
    let name = named(key.name());
    made.map_err(|_| CryptoError::Refused { name })
}

/// The bytes of a signature under `algorithm`, as the real one has them.
const fn signature_length(algorithm: Algorithm) -> usize {
    match algorithm {
        Algorithm::HmacSha384 => 48,
        Algorithm::HmacSha512
        | Algorithm::Ed25519
        | Algorithm::EcdsaP256Sha256
        | Algorithm::EcdsaP256Sha384 => 64,
        Algorithm::EcdsaP384Sha384 | Algorithm::EcdsaP384Sha256 => 96,
        Algorithm::HmacSha256 => 32,
        Algorithm::MlDsa44 => 2420,
        Algorithm::MlDsa65 => 3309,
        Algorithm::MlDsa87 => 4627,
        // RSA, whose signature is as long as the key's modulus.
        _ => RSA_BYTES,
    }
}

/// The signature under `algorithm` of `message` by the key that is known by
/// `identity`: a shared key's bytes, or a public key as it is published.
fn signature(algorithm: Algorithm, identity: &[u8], message: &[u8]) -> Vec<u8> {
    Mixed::of("signature")
        .part(algorithm.to_string().as_bytes())
        .part(identity)
        .part(message)
        .bytes(signature_length(algorithm))
}

/// The mask over a value of `length` bytes sealed with `nonce`, its salt
/// and its nonce, or its nonce alone in the earlier form.
fn mask(key: &SharedKey, sealing: Sealing<'_>, nonce: &[u8], length: usize) -> Vec<u8> {
    Mixed::of("mask")
        .part(key.secret().expose())
        .part(sealing.cipher.name().as_bytes())
        .part(sealing.purpose.as_bytes())
        .part(nonce)
        .bytes(length)
}

/// The tag of the `masked` bytes sealed with `nonce`, their salt and their
/// nonce, or their nonce alone in the earlier form.
fn tag(key: &SharedKey, sealing: Sealing<'_>, nonce: &[u8], masked: &[u8]) -> Vec<u8> {
    Mixed::of("tag")
        .part(key.secret().expose())
        .part(sealing.cipher.name().as_bytes())
        .part(sealing.purpose.as_bytes())
        .part(sealing.bound)
        .part(nonce)
        .part(masked)
        .bytes(TAG_LENGTH)
}

/// The stand-in for the public half of the box key `key`.
fn box_stand_in(key: &BoxPrivateKey) -> BoxPublicKey {
    let mut half = [0; BOX_KEY_LENGTH];
    half.copy_from_slice(
        &Mixed::of("box public")
            .part(key.secret().expose())
            .bytes(BOX_KEY_LENGTH),
    );
    BoxPublicKey::from(half)
}

/// The mask over a value of `length` bytes sealed in a box for `to`, whose
/// own key is `ephemeral`.
fn box_mask(to: &BoxPublicKey, ephemeral: &[u8], length: usize) -> Vec<u8> {
    Mixed::of("box mask")
        .part(to.as_bytes())
        .part(ephemeral)
        .bytes(length)
}

/// The tag of the `masked` bytes of a box for `to`, whose own key is
/// `ephemeral`.
fn box_tag(to: &BoxPublicKey, ephemeral: &[u8], masked: &[u8]) -> Vec<u8> {
    Mixed::of("box tag")
        .part(to.as_bytes())
        .part(ephemeral)
        .part(masked)
        .bytes(BOX_SEAL_BYTES.saturating_sub(BOX_KEY_LENGTH))
}

/// `bytes` with `mask` laid over them, which taken twice gives them back.
fn masked(bytes: &[u8], mask: &[u8]) -> Vec<u8> {
    bytes
        .iter()
        .zip(mask)
        .map(|(byte, mask)| byte ^ mask)
        .collect()
}

/// `plain` sealed with `drawn`, which it starts with: `drawn`, the value
/// under its mask, and its tag.
fn closed(key: &SharedKey, sealing: Sealing<'_>, drawn: Vec<u8>, plain: &[u8]) -> Vec<u8> {
    let mut sealed = drawn;
    let hidden = masked(plain, &mask(key, sealing, &sealed, plain.len()));
    let tag = tag(key, sealing, &sealed, &hidden);
    sealed.extend(hidden);
    sealed.extend(tag);
    sealed
}

impl FakeCrypto {
    /// A fake that has sealed nothing.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A fake that refuses every call, as an implementation does that carries
    /// out none of it: a signature is [`CryptoError::Unsupported`] to make and
    /// to check, whatever the key, and every other call is
    /// [`CryptoError::Refused`], naming no key.
    #[must_use]
    pub fn refusing() -> Self {
        Self(Held::from(State {
            refuses: true,
            ..State::default()
        }))
    }

    /// A fake whose signature of every message is `signature`, whatever the
    /// key and the algorithm, and the one that holds: for the test of what
    /// carries a signature, which knows it then, or is handed one of another
    /// length than its algorithm writes. A key of the wrong kind, and an
    /// algorithm that is checked and never made, are refused all the same.
    #[must_use]
    pub fn answering(signature: impl Into<Vec<u8>>) -> Self {
        Self(Held::from(State {
            signs: Some(signature.into()),
            ..State::default()
        }))
    }

    /// The signature it checks under `algorithm` of `message` by `key`,
    /// which it makes for every algorithm, those it does not sign with
    /// too: what a test of a check of RSA over SHA-1 or of ML-DSA hands in.
    #[must_use]
    pub fn signature_of(algorithm: Algorithm, key: &PublicKey, message: &[u8]) -> Vec<u8> {
        signature(algorithm, &key.to_spki(), message)
    }

    /// `plain` sealed under `key` as `sealing` says in the earlier form,
    /// which [`Sealer::seal`] does not write: what a test puts in a store
    /// for [`Sealer::open_earlier`] to open. Its nonce is zeros.
    #[must_use]
    pub fn sealed_earlier(key: &SharedKey, sealing: Sealing<'_>, plain: &[u8]) -> Vec<u8> {
        closed(key, sealing, vec![0; NONCE_LENGTH], plain)
    }

    /// Fails the next call of any of its ports with `error`, with
    /// nothing signed, checked, sealed or opened.
    pub fn fail_next(&self, error: CryptoError) {
        self.0.lock().fails = Some(error);
    }

    /// The failure the test asked for, once.
    fn asked(&self) -> Result<(), CryptoError> {
        let mut state = self.0.lock();
        if state.refuses {
            return Err(CryptoError::Refused { name: None });
        }
        state.fails.take().map_or(Ok(()), Err)
    }

    /// The signature of every message that a test said, where it did, or the
    /// failure it asked for; [`CryptoError::Unsupported`] where it refuses
    /// every call.
    fn asked_of(&self, algorithm: Algorithm) -> Result<Option<Vec<u8>>, CryptoError> {
        if self.0.lock().refuses {
            return Err(CryptoError::Unsupported { algorithm });
        }
        self.asked()?;
        Ok(self.0.lock().signs.clone())
    }

    fn signed(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let said = self.asked_of(algorithm)?;
        let key = key.fitting(algorithm)?;
        if !algorithm.signs() {
            return Err(CryptoError::Unsupported { algorithm });
        }
        if let Some(signature) = said {
            return Ok(signature);
        }
        Ok(match key {
            SigningKey::Shared(key) => signature(algorithm, key.secret().expose(), message),
            SigningKey::Private(key) => signature(algorithm, &stand_in(key)?.to_spki(), message),
        })
    }

    fn verified(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        given: &[u8],
    ) -> Result<bool, CryptoError> {
        let said = self.asked_of(algorithm)?;
        let key = key.fitting(algorithm)?;
        let expected = said.unwrap_or_else(|| match key {
            VerifyingKey::Shared(key) => signature(algorithm, key.secret().expose(), message),
            VerifyingKey::Public(key) => signature(algorithm, &key.to_spki(), message),
        });
        Ok(expected == given)
    }

    fn sealed(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.asked()?;
        let count = {
            let mut state = self.0.lock();
            state.sealed = state.sealed.wrapping_add(1);
            state.sealed
        };
        let mut sealed = vec![0; SEALED_SALT_LENGTH.saturating_sub(size_of::<u64>())];
        sealed.extend(count.to_be_bytes());
        sealed.resize(DRAWN.saturating_sub(size_of::<u64>()), 0);
        sealed.extend(count.to_be_bytes());
        Ok(closed(key, sealing, sealed, plain))
    }

    /// What `sealed` holds, whose first `drawn` bytes are what was drawn for
    /// it.
    fn opened(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        drawn: usize,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        self.asked()?;
        let unsealed = || CryptoError::Unsealed {
            name: named(key.name()),
        };
        let (nonce, rest) = sealed.split_at_checked(drawn).ok_or_else(unsealed)?;
        let body = rest.len().checked_sub(TAG_LENGTH).ok_or_else(unsealed)?;
        let (hidden, closing) = rest.split_at_checked(body).ok_or_else(unsealed)?;
        if tag(key, sealing, nonce, hidden) != closing {
            return Err(unsealed());
        }
        Ok(Secret::new(masked(
            hidden,
            &mask(key, sealing, nonce, hidden.len()),
        )))
    }
}

impl FakeCrypto {
    fn sealed_box(&self, to: &BoxPublicKey, plain: &[u8]) -> Result<Vec<u8>, CryptoError> {
        self.asked()?;
        let count = {
            let mut state = self.0.lock();
            state.sealed = state.sealed.wrapping_add(1);
            state.sealed
        };
        let mut sealed = vec![0; BOX_KEY_LENGTH.saturating_sub(size_of::<u64>())];
        sealed.extend(count.to_be_bytes());
        let hidden = masked(plain, &box_mask(to, &sealed, plain.len()));
        let tag = box_tag(to, &sealed, &hidden);
        sealed.extend(tag);
        sealed.extend(hidden);
        Ok(sealed)
    }

    fn opened_box(
        &self,
        key: &BoxPrivateKey,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        self.asked()?;
        let unsealed = || CryptoError::Unsealed {
            name: named(key.name()),
        };
        let to = box_stand_in(key);
        let (ephemeral, rest) = sealed
            .split_at_checked(BOX_KEY_LENGTH)
            .ok_or_else(unsealed)?;
        let (closing, hidden) = rest
            .split_at_checked(BOX_SEAL_BYTES.saturating_sub(BOX_KEY_LENGTH))
            .ok_or_else(unsealed)?;
        if box_tag(&to, ephemeral, hidden) != closing {
            return Err(unsealed());
        }
        Ok(Secret::new(masked(
            hidden,
            &box_mask(&to, ephemeral, hidden.len()),
        )))
    }
}

impl Signer for FakeCrypto {
    async fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        awaited(|| self.signed(algorithm, key, message)).await
    }

    async fn public(&self, key: &PrivateKey) -> Result<PublicKey, CryptoError> {
        awaited(|| self.asked().and_then(|()| stand_in(key))).await
    }
}

impl Verifier for FakeCrypto {
    async fn verify(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> Result<bool, CryptoError> {
        awaited(|| self.verified(algorithm, key, message, signature)).await
    }
}

impl Sealer for FakeCrypto {
    async fn seal(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        awaited(|| self.sealed(key, sealing, plain)).await
    }

    async fn open(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        awaited(|| self.opened(key, sealing, DRAWN, sealed)).await
    }

    async fn open_earlier(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        awaited(|| self.opened(key, sealing, NONCE_LENGTH, sealed)).await
    }
}

impl BoxSealer for FakeCrypto {
    async fn seal_box(&self, to: &BoxPublicKey, plain: &[u8]) -> Result<Vec<u8>, CryptoError> {
        awaited(|| self.sealed_box(to, plain)).await
    }

    async fn open_box(
        &self,
        key: &BoxPrivateKey,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        awaited(|| self.opened_box(key, sealed)).await
    }

    async fn box_public(&self, key: &BoxPrivateKey) -> Result<BoxPublicKey, CryptoError> {
        awaited(|| self.asked().map(|()| box_stand_in(key))).await
    }
}

mod push;
#[cfg(test)]
mod tests;
