// What ring and aws-lc-rs carry out alike, written once and compiled for
// each.
//
// aws-lc-rs is written to ring's interface, so the two name everything
// here the same: `lib` is the library of the module that brings this file
// in, `Native` its implementation, and `ecdsa_pair` the one call the two
// write differently. A rule kept here is kept by both, so neither drifts
// from the other.
//
// ring's module reads this file by its path, so it is a module of the
// crate's tree that rustfmt and the compiler read as any other; aws-lc-rs's
// module takes in its text, since one file read as the module of two would
// be read as one module declared twice. So it holds no inner attribute,
// which the text taken in may not.

use std::fmt;
use std::future::{Future, ready};

use lunarlight_crypto::{
    Algorithm, Cipher, CryptoError, Curve, Ed25519Pkcs8, KeyKind, Material, NONCE_LENGTH,
    PrivateKey, PublicKey, SEALED_SALT_LENGTH, Sealer, Sealing, SharedKey, Signer, SigningKey,
    TAG_LENGTH, Verifier, VerifyingKey, ed25519_weak,
};
use lunarlight_crypto_rustcrypto::{DrawError, RustCrypto};
use lunarlight_rand::{Random, RandomError};
use lunarlight_secret::Secret;
use zeroize::Zeroizing;

use super::lib::rand::SystemRandom;
use super::lib::signature::{self, KeyPair as _};
use super::lib::{aead, hkdf, hmac};
use super::{Native, SHOWN, ecdsa_pair};

/// The bytes drawn for a sealed value: its salt, then its nonce.
const DRAWN: usize = SEALED_SALT_LENGTH + NONCE_LENGTH;

/// The bytes of an Ed25519 signature: a point and a scalar.
const ED25519_SIGNATURE: usize = 64;

/// The bytes of a point, the first half of an Ed25519 signature.
const ED25519_POINT: usize = 32;

/// Each HMAC, by the algorithm that names it.
static HMACS: [(Algorithm, &hmac::Algorithm); 3] = [
    (Algorithm::HmacSha256, &hmac::HMAC_SHA256),
    (Algorithm::HmacSha384, &hmac::HMAC_SHA384),
    (Algorithm::HmacSha512, &hmac::HMAC_SHA512),
];

/// The HMAC `algorithm` is, where it is one.
fn hmac_of(algorithm: Algorithm) -> Option<hmac::Algorithm> {
    named(&HMACS, &algorithm).copied()
}

/// What `table` holds for `name`, where it holds it. The library's choices
/// are tables rather than matches: the crate's algorithms and curves are
/// open to more, and a match would need an arm for one no table names,
/// which nothing reaches.
fn named<N: PartialEq, T: ?Sized>(table: &[(N, &'static T)], name: &N) -> Option<&'static T> {
    table
        .iter()
        .find(|(held, _)| held == name)
        .map(|(_, value)| *value)
}

/// How `algorithm` pads an RSA signature it makes, where it is RSA's.
fn rsa_padding(algorithm: Algorithm) -> Option<&'static dyn signature::RsaEncoding> {
    match algorithm {
        Algorithm::RsaPkcs1Sha256 => Some(&signature::RSA_PKCS1_SHA256),
        Algorithm::RsaPkcs1Sha384 => Some(&signature::RSA_PKCS1_SHA384),
        Algorithm::RsaPkcs1Sha512 => Some(&signature::RSA_PKCS1_SHA512),
        Algorithm::RsaPssSha256 => Some(&signature::RSA_PSS_SHA256),
        Algorithm::RsaPssSha384 => Some(&signature::RSA_PSS_SHA384),
        Algorithm::RsaPssSha512 => Some(&signature::RSA_PSS_SHA512),
        _ => None,
    }
}

/// How an RSA signature of `algorithm` is checked, where it is RSA's: of
/// a key of 2048 to 8192 bits, as [`PublicKey::takes`] has it.
fn rsa_check(algorithm: Algorithm) -> Option<&'static signature::RsaParameters> {
    named(&RSA_CHECKS, &algorithm).or_else(|| named(&LEGACY_RSA_CHECKS, &algorithm))
}

/// How each RSA signature over SHA-2 is checked.
static RSA_CHECKS: [(Algorithm, &signature::RsaParameters); 6] = [
    (
        Algorithm::RsaPkcs1Sha256,
        &signature::RSA_PKCS1_2048_8192_SHA256,
    ),
    (
        Algorithm::RsaPkcs1Sha384,
        &signature::RSA_PKCS1_2048_8192_SHA384,
    ),
    (
        Algorithm::RsaPkcs1Sha512,
        &signature::RSA_PKCS1_2048_8192_SHA512,
    ),
    (
        Algorithm::RsaPssSha256,
        &signature::RSA_PSS_2048_8192_SHA256,
    ),
    (
        Algorithm::RsaPssSha384,
        &signature::RSA_PSS_2048_8192_SHA384,
    ),
    (
        Algorithm::RsaPssSha512,
        &signature::RSA_PSS_2048_8192_SHA512,
    ),
];

/// How an RSA signature over SHA-1 is checked, in a build that turns on
/// `sha1`.
#[cfg(feature = "sha1")]
static LEGACY_RSA_CHECKS: [(Algorithm, &signature::RsaParameters); 1] = [(
    Algorithm::RsaPkcs1Sha1,
    &signature::RSA_PKCS1_2048_8192_SHA1_FOR_LEGACY_USE_ONLY,
)];

/// None, in a build that leaves `sha1` off.
#[cfg(not(feature = "sha1"))]
static LEGACY_RSA_CHECKS: [(Algorithm, &signature::RsaParameters); 0] = [];

/// The ECDSA that signs on `curve` over its own hash.
fn ecdsa_on(curve: Curve) -> Option<&'static signature::EcdsaSigningAlgorithm> {
    named(&ECDSA_SIGNING, &curve)
}

/// The ECDSA that signs on each curve over its own hash.
static ECDSA_SIGNING: [(Curve, &signature::EcdsaSigningAlgorithm); 2] = [
    (Curve::P256, &signature::ECDSA_P256_SHA256_FIXED_SIGNING),
    (Curve::P384, &signature::ECDSA_P384_SHA384_FIXED_SIGNING),
];

/// The ECDSA `algorithm` makes signatures with, where the library makes
/// them: on each curve over its own hash.
fn ecdsa_signing(algorithm: Algorithm) -> Option<&'static signature::EcdsaSigningAlgorithm> {
    match algorithm {
        Algorithm::EcdsaP256Sha256 => ecdsa_on(Curve::P256),
        Algorithm::EcdsaP384Sha384 => ecdsa_on(Curve::P384),
        _ => None,
    }
}

/// How an ECDSA signature of `algorithm` at the fixed length is checked,
/// where the library checks it so: on each curve over its own hash.
fn ecdsa_fixed(algorithm: Algorithm) -> Option<&'static dyn signature::VerificationAlgorithm> {
    match algorithm {
        Algorithm::EcdsaP256Sha256 => Some(&signature::ECDSA_P256_SHA256_FIXED),
        Algorithm::EcdsaP384Sha384 => Some(&signature::ECDSA_P384_SHA384_FIXED),
        _ => None,
    }
}

/// How an ECDSA signature of `algorithm` written as DER is checked, where
/// the library checks only that form: over the other curve's hash, which a
/// signature at the fixed length is turned into DER for.
fn ecdsa_der(algorithm: Algorithm) -> Option<&'static dyn signature::VerificationAlgorithm> {
    named(&ECDSA_DER, &algorithm).map(|check| check as &dyn signature::VerificationAlgorithm)
}

/// How each ECDSA signature over the other curve's hash is checked.
static ECDSA_DER: [(Algorithm, &signature::EcdsaVerificationAlgorithm); 2] = [
    (
        Algorithm::EcdsaP256Sha384,
        &signature::ECDSA_P256_SHA384_ASN1,
    ),
    (
        Algorithm::EcdsaP384Sha256,
        &signature::ECDSA_P384_SHA256_ASN1,
    ),
];

/// Whether `signature` is `key`'s signature of `message` under `algorithm`.
fn holds(
    algorithm: &'static dyn signature::VerificationAlgorithm,
    key: &[u8],
    message: &[u8],
    signature: &[u8],
) -> bool {
    signature::UnparsedPublicKey::new(algorithm, key)
        .verify(message, signature)
        .is_ok()
}

/// The Ed25519 key pair the PKCS#8 `der` holds, made from its seed as the
/// crypto crate reads it, so that every way a key is written reads here
/// as it does in every implementation. A key that carries a public key
/// that is not the one its seed makes is refused: it would sign what
/// nobody checks.
fn ed25519_pair(der: &[u8]) -> Option<signature::Ed25519KeyPair> {
    let key = Ed25519Pkcs8::read(der).ok()?;
    match key.public() {
        Some(public) => signature::Ed25519KeyPair::from_seed_and_public_key(key.seed(), public),
        None => signature::Ed25519KeyPair::from_seed_unchecked(key.seed()),
    }
    .ok()
}

/// Whether `signature` is the Ed25519 signature of `message` by `key`,
/// checked strictly. The library checks the scalar and compares the
/// point's bytes, so a point that is not written canonically does not
/// hold; a key or a point of small order, and a key that is not written
/// canonically, it would take, so those are refused first.
fn ed25519_holds(key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    signature.len() == ED25519_SIGNATURE
        && !ed25519_weak(key)
        && signature
            .get(..ED25519_POINT)
            .is_some_and(|point| !ed25519_weak(point))
        && holds(&signature::ED25519, key, message, signature)
}

/// The RSA signature of `message` by the PKCS#8 `der`, padded by `padding`,
/// where the library reads the key and its public half is one a
/// [`PublicKey`] takes.
fn rsa_signed(
    der: &[u8],
    padding: &'static dyn signature::RsaEncoding,
    message: &[u8],
) -> Option<Vec<u8>> {
    let pair = signature::RsaKeyPair::from_pkcs8(der).ok()?;
    let half = PublicKey::from_pkcs1(pair.public_key().as_ref())
        .ok()
        .filter(PublicKey::takes)?;
    // A signature is as long as the modulus, in whole bytes, which the
    // public half says the same whichever library signs.
    let mut signed = vec![0; half.bits().div_ceil(8)];
    pair.sign(padding, &SystemRandom::new(), message, &mut signed)
        .ok()?;
    Some(signed)
}

/// The cipher `sealing` names, under the key HKDF-SHA256 derives from `key`
/// with the value's `salt` and the sealing's info, which names the cipher
/// where it is not AES-256-GCM. An empty salt is the salt of zeros RFC 5869
/// takes where none is given. The library zeroes the derived key when it is
/// dropped.
fn cipher(key: &SharedKey, sealing: Sealing<'_>, salt: &[u8]) -> Option<aead::LessSafeKey> {
    let algorithm = match sealing.cipher {
        Cipher::Aes256Gcm => &aead::AES_256_GCM,
        Cipher::ChaCha20Poly1305 => &aead::CHACHA20_POLY1305,
    };
    let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(key.secret().expose());
    let info = sealing.info();
    let okm = prk.expand(&info, algorithm).ok()?;
    Some(aead::LessSafeKey::new(aead::UnboundKey::from(okm)))
}

/// The refusal of a value that does not open under `key`, whichever part of
/// it did not hold and in whichever form it was read.
fn unsealed(key: &SharedKey) -> CryptoError {
    CryptoError::Unsealed {
        name: key.name().map(str::to_owned),
    }
}

/// What `sealed`, a nonce, a ciphertext and a tag, holds, sealed under the
/// key `key` derives with `salt` as `sealing` says, opened in a buffer that
/// is moved into the secret it is answered as.
fn opened(
    key: &SharedKey,
    sealing: Sealing<'_>,
    salt: &[u8],
    sealed: &[u8],
) -> Option<Secret<Vec<u8>>> {
    let (nonce, body) = sealed.split_at_checked(NONCE_LENGTH)?;
    if body.len() < TAG_LENGTH {
        return None;
    }
    let nonce = aead::Nonce::try_assume_unique_for_key(nonce).ok()?;
    let mut held = Zeroizing::new(body.to_vec());
    let length = cipher(key, sealing, salt)?
        .open_in_place(nonce, aead::Aad::from(sealing.bound), held.as_mut_slice())
        .ok()?
        .len();
    held.truncate(length);
    Some(Secret::new(std::mem::take(&mut *held)))
}

impl Native<()> {
    /// An implementation that checks signatures and does nothing else,
    /// which is all that needs no random bytes.
    #[must_use]
    pub fn verifying() -> Self {
        Self::new(())
    }
}

impl<R> Native<R> {
    /// An implementation whose sealed values draw their salts and nonces
    /// from `random`.
    #[must_use]
    pub fn new(random: R) -> Self {
        Self {
            rest: RustCrypto::new(random),
        }
    }

    /// The source its random bytes are drawn from.
    #[must_use]
    pub const fn random(&self) -> &R {
        self.rest.random()
    }

    /// Whether `signature` is `key`'s signature of `message` under
    /// `algorithm`, as [`Verifier::verify`] answers it, at once.
    ///
    /// # Errors
    ///
    /// As [`Verifier::verify`]: an RSA key a [`PublicKey`] does not take is
    /// refused.
    pub fn verified(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> Result<bool, CryptoError> {
        let unsupported = CryptoError::Unsupported { algorithm };
        match key.fitting(algorithm)? {
            VerifyingKey::Shared(shared) => {
                let hash = hmac_of(algorithm).ok_or(unsupported)?;
                let key = hmac::Key::new(hash, shared.secret().expose());
                Ok(hmac::verify(&key, message, signature).is_ok())
            }
            VerifyingKey::Public(public) => match public.material() {
                Material::Rsa { modulus, exponent } => {
                    let check = rsa_check(algorithm).ok_or(unsupported)?;
                    if !public.takes() {
                        return Err(CryptoError::Refused { name: None });
                    }
                    let components = signature::RsaPublicKeyComponents {
                        n: modulus,
                        e: exponent,
                    };
                    Ok(components.verify(check, message, signature).is_ok())
                }
                Material::Ec { curve, point } => {
                    if let Some(check) = ecdsa_fixed(algorithm) {
                        return Ok(holds(check, point, message, signature));
                    }
                    let check = ecdsa_der(algorithm).ok_or(unsupported)?;
                    Ok(curve
                        .signature_to_der(signature)
                        .is_some_and(|written| holds(check, point, message, &written)))
                }
                Material::Ed25519(point) => Ok(ed25519_holds(point, message, signature)),
                // ML-DSA, which neither library carries, and which is all
                // that is handed on: a key of another kind is not checked
                // there.
                _ => self
                    .rest
                    .verified_unmade(algorithm, public, message, signature),
            },
        }
    }

    /// What `sealed` holds, sealed under `key` as `sealing` says, as
    /// [`Sealer::open`] answers it, at once.
    ///
    /// # Errors
    ///
    /// As [`Sealer::open`].
    pub fn opened(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        sealed
            .split_at_checked(SEALED_SALT_LENGTH)
            .and_then(|(salt, rest)| opened(key, sealing, salt, rest))
            .ok_or_else(|| unsealed(key))
    }

    /// What `sealed` holds, sealed under `key` as `sealing` says in the
    /// earlier form, which has no salt, as [`Sealer::open_earlier`] answers
    /// it, at once. [`opened`](Self::opened) asks for none.
    ///
    /// # Errors
    ///
    /// As [`Sealer::open_earlier`].
    pub fn opened_earlier(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        opened(key, sealing, &[], sealed).ok_or_else(|| unsealed(key))
    }
}

/// It is a source of random bytes too, the one it is made with, so a
/// caller that signs with it and draws beside it, a token's identifier or a
/// key's, holds one value rather than the implementation and its source
/// apart. Each draw is the inner source's, so a test that hands it a chosen
/// source reads back the bytes it chose.
impl<R: Random> Random for Native<R> {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        self.random().fill(bytes)
    }
}

impl<R: Random> Native<R> {
    /// The signature of `message` by `key` under `algorithm`, as
    /// [`Signer::sign`] answers it, at once.
    ///
    /// # Errors
    ///
    /// As [`Signer::sign`]: a key the library does not read, or an RSA key
    /// a [`PublicKey`] does not take, is refused.
    pub fn signed(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let unsupported = CryptoError::Unsupported { algorithm };
        let made = match key.fitting(algorithm)? {
            SigningKey::Shared(shared) => {
                let hash = hmac_of(algorithm).ok_or(unsupported)?;
                let key = hmac::Key::new(hash, shared.secret().expose());
                Some(hmac::sign(&key, message).as_ref().to_vec())
            }
            SigningKey::Private(private) => {
                let der = private.pkcs8_der().expose();
                if let Some(padding) = rsa_padding(algorithm) {
                    rsa_signed(der, padding, message)
                } else if let Some(ecdsa) = ecdsa_signing(algorithm) {
                    ecdsa_pair(ecdsa, der)
                        .and_then(|pair| pair.sign(&SystemRandom::new(), message).ok())
                        .map(|made| made.as_ref().to_vec())
                } else if algorithm == Algorithm::Ed25519 {
                    ed25519_pair(der).map(|pair| pair.sign(message).as_ref().to_vec())
                } else {
                    // ECDSA over the other curve's hash, which neither
                    // library makes, and what is checked and never made,
                    // which is refused there as here.
                    return self.rest.signed(algorithm, key, message);
                }
            }
        };
        made.ok_or_else(|| CryptoError::Refused {
            name: key.name().map(str::to_owned),
        })
    }

    /// The public half of `key`, as [`Signer::public`] answers it, at once.
    ///
    /// # Errors
    ///
    /// As [`Signer::public`]: a key the library does not read is refused.
    pub fn public_half(&self, key: &PrivateKey) -> Result<PublicKey, CryptoError> {
        let der = key.pkcs8_der().expose();
        let half = match key.kind() {
            KeyKind::Rsa => signature::RsaKeyPair::from_pkcs8(der)
                .ok()
                .and_then(|pair| PublicKey::from_pkcs1(pair.public_key().as_ref()).ok()),
            KeyKind::Ec(curve) => ecdsa_on(curve)
                .and_then(|ecdsa| ecdsa_pair(ecdsa, der))
                .and_then(|pair| PublicKey::ec(curve, pair.public_key().as_ref()).ok()),
            // Ed25519, the one kind left that a private key is: the crate
            // reads no other, and the library reads no other as Ed25519.
            _ => ed25519_pair(der)
                .and_then(|pair| PublicKey::ed25519(pair.public_key().as_ref()).ok()),
        };
        half.ok_or_else(|| CryptoError::Refused {
            name: key.name().map(str::to_owned),
        })
    }

    /// A private key of `kind` drawn from the source, on a curve or of
    /// Ed25519, as `lunarlight-crypto-rustcrypto` draws one: the key is the
    /// bytes drawn, byte for byte the same in every implementation, so it
    /// is drawn there. An RSA key is drawn by its size, where the library
    /// draws one.
    ///
    /// # Errors
    ///
    /// As `RustCrypto::drawn`: [`DrawError::Unsupported`] for a key of
    /// another kind, [`DrawError::Random`] where the source gives no
    /// bytes, and [`DrawError::OutOfRange`] where no draw is a scalar of
    /// the curve.
    pub fn drawn(&self, kind: KeyKind) -> Result<PrivateKey, DrawError> {
        self.rest.drawn(kind)
    }

    /// `plain` sealed under `key` as `sealing` says, as [`Sealer::seal`]
    /// answers it, at once: a salt and a nonce drawn for it, the ciphertext
    /// and the tag, in one buffer of their size, which holds the plain text
    /// only until it is encrypted in place.
    ///
    /// # Errors
    ///
    /// As [`Sealer::seal`]: where the source of random bytes has none for
    /// the salt and the nonce.
    pub fn sealed(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let unsealable = || CryptoError::Unsealable {
            name: key.name().map(str::to_owned),
        };
        let mut drawn = [0; DRAWN];
        self.random().fill(&mut drawn).map_err(|_| unsealable())?;
        let (salt, nonce) = drawn.split_at(SEALED_SALT_LENGTH);
        let nonce = aead::Nonce::try_assume_unique_for_key(nonce)
            .ok()
            .ok_or_else(unsealable)?;
        let cipher = cipher(key, sealing, salt).ok_or_else(unsealable)?;
        let mut out = Zeroizing::new(Vec::with_capacity(
            DRAWN.saturating_add(plain.len()).saturating_add(TAG_LENGTH),
        ));
        out.extend_from_slice(&drawn);
        out.extend_from_slice(plain);
        let body = out.get_mut(DRAWN..).ok_or_else(unsealable)?;
        let tag = cipher
            .seal_in_place_separate_tag(nonce, aead::Aad::from(sealing.bound), body)
            .map_err(|_| unsealable())?;
        out.extend_from_slice(tag.as_ref());
        Ok(std::mem::take(&mut *out))
    }
}

/// Shows which library it is, and nothing of the source of random bytes.
impl<R> fmt::Debug for Native<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct(SHOWN).finish_non_exhaustive()
    }
}

impl<R: Random> Signer for Native<R> {
    fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(self.signed(algorithm, key, message))
    }

    fn public(
        &self,
        key: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        ready(self.public_half(key))
    }
}

impl<R: Sync> Verifier for Native<R> {
    fn verify(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        ready(self.verified(algorithm, key, message, signature))
    }
}

impl<R: Random> Sealer for Native<R> {
    fn seal(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(self.sealed(key, sealing, plain))
    }

    fn open(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        ready(self.opened(key, sealing, sealed))
    }

    fn open_earlier(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        ready(self.opened_earlier(key, sealing, sealed))
    }
}
