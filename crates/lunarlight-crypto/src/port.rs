//! The ports a signature is made and checked through, and a value sealed
//! and opened, and each of them as a trait object.
//!
//! Each is a plain trait whose methods return `impl Future + Send`, with no
//! `async-trait` and no runtime named (ADR-0002). Signing is a port because
//! the library that signs is the host's to choose: one that builds natively,
//! one that builds for a component, or the host's own Web Crypto. Most
//! answer at once; a host whose library answers with a promise waits on it.

use lunarlight_secret::Secret;

use crate::agreement::{AGREED_LENGTH, AgreementPrivateKey, AgreementPublicKey};
use crate::algorithm::Algorithm;
use crate::error::CryptoError;
use crate::private::{PrivateKey, SharedKey, SigningKey, VerifyingKey};
use crate::public::PublicKey;
use crate::push::{AuthSecret, Coding, Subscription};
use crate::sealed_box::{BoxPrivateKey, BoxPublicKey};

/// The bytes of the salt a sealed value's own key is derived with, which
/// the value starts with.
pub const SEALED_SALT_LENGTH: usize = 16;

/// The bytes of the nonce a sealed value opens with, after its salt.
pub const NONCE_LENGTH: usize = 12;

/// The bytes of the tag a sealed value closes with.
pub const TAG_LENGTH: usize = 16;

lunarlight_port::port! {
    /// Makes signatures, with a key it is handed.
    ///
    /// A reference to a signer, a `Box` of one and an `Arc` of one are each a
    /// signer.
    pub trait Signer: Sync {
        /// The signature of `message` by `key` under `algorithm`.
        ///
        /// An ECDSA signature is `r` and `s` at the full length of the curve,
        /// as [`Algorithm`] says.
        ///
        /// # Errors
        ///
        /// [`CryptoError::WrongKey`] where the key is not of the kind the
        /// algorithm takes, [`CryptoError::Refused`] where the implementation
        /// refuses the key, and [`CryptoError::Unsupported`] where it does not
        /// sign under the algorithm.
        fn sign(&self, algorithm: Algorithm, key: SigningKey<'_>, message: &[u8]) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send => sign_boxed;

        /// The public half of `key`: what is published so that others can check
        /// what it signs.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Refused`] where the implementation refuses the key,
        /// and [`CryptoError::UnsupportedKey`] where it carries nothing for a
        /// key of its kind, which another implementation, or another build of
        /// it, gives the public half of.
        fn public(&self, key: &PrivateKey) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send => public_boxed;
    }

    /// [`Signer`] as a trait object: every `Signer` is one.
    ///
    /// `Signer` returns futures of types each implementation names, so it
    /// cannot be a `dyn Signer`. This is the same port with the futures boxed,
    /// for the caller that chooses an implementation at run time; code generic
    /// over `Signer` never boxes. A `dyn DynSigner` is a [`Signer`] again.
    pub trait DynSigner;
}

lunarlight_port::port! {
    /// Checks signatures, against a key it is handed.
    ///
    /// A reference to a verifier, a `Box` of one and an `Arc` of one are each
    /// a verifier.
    pub trait Verifier: Sync {
        /// Whether `signature` is `key`'s signature of `message` under
        /// `algorithm`.
        ///
        /// A signature that does not hold is `Ok(false)`, and so is one that
        /// cannot be read as a signature at all: to the sender, both are the
        /// same refusal.
        ///
        /// # Errors
        ///
        /// [`CryptoError::WrongKey`] where the key is not of the kind the
        /// algorithm takes, [`CryptoError::Refused`] where the implementation
        /// refuses the key, such as an RSA modulus it holds too short, and
        /// [`CryptoError::Unsupported`] where it does not check the algorithm.
        fn verify(&self, algorithm: Algorithm, key: VerifyingKey<'_>, message: &[u8], signature: &[u8]) -> impl Future<Output = Result<bool, CryptoError>> + Send => verify_boxed;
    }

    /// [`Verifier`] as a trait object: every `Verifier` is one, and a
    /// `dyn DynVerifier` is a [`Verifier`] again.
    pub trait DynVerifier;
}

/// The cipher a value is sealed with: an AEAD of a 32-byte key, a 12-byte
/// nonce and a 16-byte tag, so a value sealed with either is laid out the
/// same.
///
/// AES-256-GCM is the default, and the one a host with AES in its
/// instructions seals fastest with. ChaCha20-Poly1305 (RFC 8439) is for a
/// host without them, a small board or an old phone, where AES in software
/// is slow and, done in tables, leaks its key through the cache's timing,
/// and `ChaCha20` is neither. Every implementation of [`Sealer`] carries both.
/// A value is opened with the cipher it was sealed with, which the caller
/// keeps beside it or decides once for all its values: a value sealed with
/// one does not open with the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Cipher {
    /// AES-256-GCM (NIST SP 800-38D).
    #[default]
    Aes256Gcm,
    /// ChaCha20-Poly1305, as RFC 8439 writes it: a nonce of 12 bytes.
    ChaCha20Poly1305,
}

impl Cipher {
    /// Every cipher, the default first.
    pub const ALL: [Self; 2] = [Self::Aes256Gcm, Self::ChaCha20Poly1305];

    /// Its name, as its standard writes it: `AES-256-GCM` or
    /// `ChaCha20-Poly1305`, the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Aes256Gcm => "AES-256-GCM",
            Self::ChaCha20Poly1305 => "ChaCha20-Poly1305",
        }
    }
}

// A cipher is found again by the name `name` writes, in that case alone.
lunarlight_named::named!(Cipher);

/// What a value is sealed for: the purpose the key it is sealed under is
/// derived for, the data it is bound to, both of which must be the same
/// again for it to open, and the cipher it is sealed with.
///
/// A value sealed for one purpose cannot be opened as another's, so one
/// secret can seal values for several without one passing for another.
/// Bound data travels beside the sealed value, and is not in it: the id of
/// the record a token was sealed into, so that a sealed token copied into
/// another record does not open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sealing<'a> {
    /// The purpose the key is derived for.
    pub purpose: &'a str,
    /// The data the value is bound to.
    pub bound: &'a [u8],
    /// The cipher it is sealed with.
    pub cipher: Cipher,
}

impl<'a> Sealing<'a> {
    /// A value sealed for `purpose`, bound to `bound`, with AES-256-GCM.
    #[must_use]
    pub const fn new(purpose: &'a str, bound: &'a [u8]) -> Self {
        Self {
            purpose,
            bound,
            cipher: Cipher::Aes256Gcm,
        }
    }

    /// The same sealing, with `cipher`.
    #[must_use]
    pub const fn with_cipher(mut self, cipher: Cipher) -> Self {
        self.cipher = cipher;
        self
    }

    /// The info HKDF-SHA256 derives each value's key with, in parts read
    /// one after the other: the purpose, and for ChaCha20-Poly1305 a zero
    /// byte and the cipher's name. One shared key and purpose so never key
    /// two algorithms, as one key is held to one algorithm (NIST SP 800-57,
    /// section 5.2). AES-256-GCM's info is the purpose alone, its other
    /// parts empty, and the zero byte keeps a purpose that ends in the
    /// cipher's name from running into it.
    #[must_use]
    pub const fn info(&self) -> [&'a [u8]; 3] {
        match self.cipher {
            Cipher::Aes256Gcm => [self.purpose.as_bytes(), b"", b""],
            Cipher::ChaCha20Poly1305 => [self.purpose.as_bytes(), b"\0", b"ChaCha20-Poly1305"],
        }
    }
}

lunarlight_port::port! {
    /// Seals values under a shared key, and opens them again.
    ///
    /// Every implementation writes the same bytes, so a value one seals another
    /// opens: the [`Cipher`] the sealing names, AES-256-GCM or
    /// ChaCha20-Poly1305, under the 32 bytes HKDF-SHA256 (RFC 5869) derives
    /// from the key's bytes with a salt drawn at random for the value and
    /// [`Sealing::info`] as its info, with the bound data as the associated
    /// data. The sealed value is the [`SEALED_SALT_LENGTH`] bytes of that
    /// salt, the [`NONCE_LENGTH`] bytes of a nonce drawn at random for it
    /// too, the ciphertext, and the [`TAG_LENGTH`] bytes of the tag, which
    /// is how a value kept on disk carries what it opens with. The salt and
    /// the nonce are drawn in one, the salt first. Each cipher has a key of
    /// its own, as the info names ChaCha20-Poly1305, so one key never seals
    /// under two algorithms, and a value opens with the one it was sealed
    /// with alone.
    ///
    /// So each value is sealed under a key of its own, and NIST SP 800-38D's
    /// bound on how many values one key seals with random nonces, 2^32, is
    /// never neared, however many a shared key seals: two of `n` values
    /// share a derived key with a chance below `n² / 2^129`, and a key and a
    /// nonce below `n² / 2^225`, under 2^-97 for 2^64 values. What a shared
    /// key is rotated for is its exposure, and not a count.
    ///
    /// Every implementation carries both ciphers, so a caller has nothing to
    /// ask before it seals: an implementation over a host's library hands
    /// the one the host lacks to one that carries it, as the WebCrypto one
    /// hands ChaCha20-Poly1305, which WebCrypto does not have, to the
    /// `RustCrypto` it holds. What is left to refuse is the host's, and is
    /// answered when it seals.
    ///
    /// A reference to a sealer, a `Box` of one and an `Arc` of one are each a
    /// sealer.
    pub trait Sealer: Sync {
        /// `plain` sealed under `key` as `sealing` says.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Unsealable`] where nothing can be sealed here: the
        /// host has no random bytes for the salt and the nonce, or an
        /// implementation over the host's own library finds none, or one
        /// that refuses the key it derives. It is never the cipher, which every
        /// implementation carries.
        fn seal(&self, key: &SharedKey, sealing: Sealing<'_>, plain: &[u8]) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send => seal_boxed;

        /// What `sealed` holds, sealed under `key` as `sealing` says. It is
        /// answered as a secret, because what is sealed is most often a
        /// credential.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Unsealed`] where it was sealed under another key, for
        /// another purpose, bound to other data, with another cipher, or
        /// changed since, and where an implementation over the host's own
        /// library finds none to open it with.
        fn open(&self, key: &SharedKey, sealing: Sealing<'_>, sealed: &[u8]) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send => open_boxed;

        /// What `sealed` holds, sealed under `key` as `sealing` says in the
        /// earlier form, which is only read: [`seal`](Self::seal) writes
        /// none, and [`open`](Self::open) is not asked for one.
        ///
        /// The earlier form has no salt. It is the nonce, the ciphertext and
        /// the tag, under the 32 bytes HKDF-SHA256 derives with no salt and
        /// the same [`Sealing::info`], and bound to the same data.
        ///
        /// It is for an application whose store holds values in that form.
        /// It asks for it by name once [`open`](Self::open) refused a value,
        /// and seals what it held with [`seal`](Self::seal) when next it
        /// writes it, until none is left. A build that reads the earlier
        /// form alone opens nothing [`seal`](Self::seal) wrote, so going
        /// back to one costs what was written since.
        ///
        /// Whoever makes a value that opens here holds the key, and could
        /// seal one that [`open`](Self::open) takes: its tag holds only
        /// under the key derived from the same shared key for the same
        /// purpose and cipher, over the same bound data. So taking this
        /// form lets nobody in who was kept out, and one value is as little
        /// another record's or another purpose's as in the other form. What
        /// it lacks is a key for each value: all those of one purpose are
        /// under one, which NIST SP 800-38D holds to 2^32 random nonces, as
        /// a nonce drawn twice lets whoever sees both forge in this form.
        /// That is why it is asked for, and let go of.
        ///
        /// A value of this form behind [`SEALED_SALT_LENGTH`] zero bytes is
        /// one [`open`](Self::open) takes, as HMAC fills a short key with
        /// zeros, so a salt of zeros derives what none does. It was sealed
        /// under the same key for the same purpose and data all the same.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Unsealed`], as [`open`](Self::open) answers it and
        /// for the same reasons, which it does not tell apart; and for a
        /// value [`seal`](Self::seal) wrote.
        fn open_earlier(&self, key: &SharedKey, sealing: Sealing<'_>, sealed: &[u8]) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send => open_earlier_boxed;
    }

    /// [`Sealer`] as a trait object: every `Sealer` is one, and a
    /// `dyn DynSealer` is a [`Sealer`] again.
    pub trait DynSealer;
}

lunarlight_port::port! {
    /// Seals values in a sealed box, as libsodium's `crypto_box_seal`
    /// defines it, and opens them again.
    ///
    /// A sealed box is for a recipient alone, from a sender who keeps nothing
    /// that opens it: each value is sealed under a key pair made for it
    /// alone, whose private half is forgotten at once. The box is that pair's
    /// public half, then libsodium's `crypto_box_easy` of the value, which is
    /// a tag and the ciphertext. The nonce is the 24 bytes of BLAKE2b of the
    /// two public halves, the box's first; the key is HSalsa20 of the X25519
    /// secret they share; the cipher is XSalsa20 and the tag Poly1305, so a
    /// box is [`BOX_SEAL_BYTES`](crate::BOX_SEAL_BYTES) longer than its
    /// value. Every implementation writes those bytes, so libsodium opens
    /// what any of them seals, and each opens what libsodium seals.
    ///
    /// Unlike [`Sealer`], a box is bound to no purpose and no other data,
    /// and proves nothing of who sealed it.
    ///
    /// A reference to one, a `Box` of one and an `Arc` of one are each one.
    pub trait BoxSealer: Sync {
        /// `plain` sealed in a box only `to`'s private half opens.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Unsealable`] where nothing can be sealed here: the
        /// host has no random bytes for the key pair. [`CryptoError::Refused`]
        /// where `to` is a point of small order, whose secret with any key is
        /// known to all, which libsodium refuses too.
        fn seal_box(&self, to: &BoxPublicKey, plain: &[u8]) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send => seal_box_boxed;

        /// What `sealed` holds, sealed under `key`'s public half. It is
        /// answered as a secret, because what is sealed is most often a
        /// credential.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Unsealed`] where it was sealed under another key,
        /// is shorter than a box, or was changed since.
        fn open_box(&self, key: &BoxPrivateKey, sealed: &[u8]) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send => open_box_boxed;

        /// The public half of `key`: what is published so that others can
        /// seal values for it.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Refused`] where the implementation refuses the key.
        fn box_public(&self, key: &BoxPrivateKey) -> impl Future<Output = Result<BoxPublicKey, CryptoError>> + Send => box_public_boxed;
    }

    /// [`BoxSealer`] as a trait object: every `BoxSealer` is one, and a
    /// `dyn DynBoxSealer` is a [`BoxSealer`] again.
    pub trait DynBoxSealer;
}

lunarlight_port::port! {
    /// Agrees a secret between two key pairs on P-256, by elliptic curve
    /// Diffie-Hellman (SEC 1, section 3.3.1).
    ///
    /// The secret is the `x` coordinate of the point one side's private
    /// scalar makes of the other's public point, which is the same point
    /// either way round. It is answered as it is, [`AGREED_LENGTH`] bytes:
    /// what a protocol derives a key from it with is the protocol's.
    ///
    /// A public point is checked before it is used, as RFC 8291 asks: one
    /// that is not on the curve can give away the private scalar it is
    /// multiplied by.
    ///
    /// A reference to one, a `Box` of one and an `Arc` of one are each one.
    pub trait KeyAgreement: Sync {
        /// The secret `key` agrees with `with`.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Refused`] where `with` is not a point on the curve,
        /// or `key` is zero or not below the curve's order.
        fn agree(&self, key: &AgreementPrivateKey, with: &AgreementPublicKey) -> impl Future<Output = Result<Secret<[u8; AGREED_LENGTH]>, CryptoError>> + Send => agree_boxed;

        /// The public half of `key`: what is handed out so that others can
        /// agree a secret with it.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Refused`] where `key` is zero or not below the
        /// curve's order.
        fn agreement_public(&self, key: &AgreementPrivateKey) -> impl Future<Output = Result<AgreementPublicKey, CryptoError>> + Send => agreement_public_boxed;
    }

    /// [`KeyAgreement`] as a trait object: every `KeyAgreement` is one, and
    /// a `dyn DynKeyAgreement` is a [`KeyAgreement`] again.
    pub trait DynKeyAgreement;
}

lunarlight_port::port! {
    /// Seals bodies in the `aes128gcm` content coding of RFC 8188, and push
    /// messages in it as RFC 8291 has them, and opens both again.
    ///
    /// A coded body is a header, then records. The header is the
    /// [`SALT_LENGTH`](crate::SALT_LENGTH) bytes of a salt drawn for the
    /// body, the record size as four bytes big-endian, the length of the
    /// key id as one byte, and the key id. Each record is AES-128-GCM of a
    /// part of the body followed by a delimiter, `0x01` in every record but
    /// the last and `0x02` in the last, with no associated data: its key is
    /// the 16 bytes HKDF-SHA256 (RFC 5869) derives from the keying material
    /// under the salt with the info `Content-Encoding: aes128gcm` and a
    /// zero byte, and its nonce the 12 bytes derived with
    /// `Content-Encoding: nonce` and a zero byte, the record's number from
    /// zero XORed into its last bytes. A record is the record size long, the
    /// last as long as it needs; a body is split into as few records as
    /// hold it, each full but the last, and is padded only where it says.
    ///
    /// A push message is one record. Its keying material is the 32 bytes
    /// HKDF-SHA256 derives from the secret a key pair made for the message
    /// agrees with the browser's key, under the browser's `auth` secret,
    /// with the info `WebPush: info`, a zero byte, the browser's public key
    /// and the message key's public key; its key id is that public key, and
    /// its record size [`PUSH_RECORD_SIZE`](crate::PUSH_RECORD_SIZE).
    ///
    /// Opening checks every record's tag and delimiter: a body cut short
    /// after a record, a record that is all zeros, a delimiter in the wrong
    /// place and records in another order are all a body that does not
    /// open.
    ///
    /// A reference to one, a `Box` of one and an `Arc` of one are each one.
    pub trait PushSealer: Sync {
        /// `plain` sealed as a push message for `to`, followed by `padding`
        /// zero bytes, so that its length says less of what it holds.
        ///
        /// # Errors
        ///
        /// [`CryptoError::TooLong`] where `plain` and `padding` are more
        /// than [`MOST_PUSH_BYTES`](crate::MOST_PUSH_BYTES) together,
        /// [`CryptoError::Refused`] where the browser's key is not a point on
        /// the curve, and [`CryptoError::Unsealable`] where the host has no
        /// random bytes for the message's key pair and salt.
        fn seal_push(&self, to: &Subscription, plain: &[u8], padding: usize) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send => seal_push_boxed;

        /// What the push message `sealed` holds, for the browser whose
        /// private key is `key` and whose `auth` secret is `auth`. It is
        /// answered as a secret, because a message may carry one.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Unsealed`] where it was sealed for another browser
        /// or changed since, or is not a coded body, and
        /// [`CryptoError::Refused`] where `key` is not a private key on the
        /// curve.
        fn open_push(&self, key: &AgreementPrivateKey, auth: &AuthSecret, sealed: &[u8]) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send => open_push_boxed;

        /// `plain` coded under the keying material `key` as `coding` says,
        /// with a salt drawn for it.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Uncodable`] where the record size is below
        /// [`FEWEST_RECORD_BYTES`](crate::FEWEST_RECORD_BYTES) or the key id
        /// is longer than 255 bytes, which is asked before anything is
        /// drawn, and [`CryptoError::Unsealable`] where the host has no
        /// random bytes for the salt.
        fn seal_coded(&self, key: &SharedKey, coding: Coding<'_>, plain: &[u8]) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send => seal_coded_boxed;

        /// What the coded body `sealed` holds under the keying material
        /// `key`. It is answered as a secret.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Unsealed`] where it was coded under other keying
        /// material, changed since, cut short, or is not a coded body.
        fn open_coded(&self, key: &SharedKey, sealed: &[u8]) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send => open_coded_boxed;
    }

    /// [`PushSealer`] as a trait object: every `PushSealer` is one, and a
    /// `dyn DynPushSealer` is a [`PushSealer`] again.
    pub trait DynPushSealer;
}

#[cfg(test)]
mod tests;
