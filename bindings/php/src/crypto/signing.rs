//! `Lunarlight\Crypto\Signer` and `Verifier`: signatures made and checked
//! as a native process makes and checks them, with aws-lc through
//! `lunarlight-crypto-native`, under every algorithm the crate names.
//!
//! What aws-lc does not carry, ECDSA over the other curve's hash and
//! ML-DSA, is done by `lunarlight-crypto-rustcrypto`, as the native crate
//! hands it on, so every algorithm answers as it answers in every other
//! language. RSA over SHA-1 is checked, for a TPM's attestation, and never
//! made.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ClassRef, Zval};
use lunarlight_crypto::VerifyingKey;
use lunarlight_crypto_native::AwsLc;

use super::drawn::drawing;
use super::private::signing;
use super::{Algorithm, CryptoError, PublicKey, SharedKey};
use crate::failure;
use crate::thrown::made_by_factories;

/// What makes a signature. Only its static `sign()` is called.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Signer")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Signer;

#[php_impl]
impl Signer {
    /// The signature of `message` by `key` under `algorithm`: a
    /// `SharedKey`, a `PrivateKey`, or a `Secret` whose text is read as
    /// `Key::read()` reads it for the algorithm, in the one step. An ECDSA signature is `r` and `s`
    /// at the length of the curve; it and an RSA-PSS signature draw from
    /// the system's source of random bytes, so each is checked rather than
    /// compared.
    ///
    /// # Errors
    ///
    /// A `CryptoError` of `Failure::WrongKey` where the key is not of the
    /// kind the algorithm takes, of `Failure::Refused` where it is and is
    /// not taken here, such as an RSA key outside 2048 to 8192 bits, and of
    /// `Failure::Unsupported` for an algorithm that is checked and never
    /// made, of `Failure::Unread` where a secret holds no key; and a
    /// `TypeError` for a key of another type.
    #[php(sensitive(key, message))]
    pub fn sign(
        algorithm: Algorithm,
        key: &Zval,
        message: BinarySlice<u8>,
    ) -> Result<Binary<u8>, PhpException> {
        let message = <&[u8]>::from(message);
        signing(algorithm, key, |key| {
            drawing(None, |drawn| {
                AwsLc::new(drawn).signed(algorithm.read(), key, message)
            })
        })
        .map(Binary::from)
    }
}

/// What checks a signature. Only its static `verify()` is called.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Verifier")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Verifier;

#[php_impl]
impl Verifier {
    /// Whether `signature` is the signature of `message` by `key`, a
    /// `SharedKey` or a `PublicKey`, under `algorithm`. A signature that
    /// does not hold is `false`; an Ed25519 signature is checked strictly.
    ///
    /// # Errors
    ///
    /// A `CryptoError` of `Failure::WrongKey` where the key is not of the
    /// kind the algorithm takes, and of `Failure::Refused` where it is and
    /// is not taken here; and a `TypeError` for a key of another type.
    #[php(sensitive(key, message, signature))]
    pub fn verify(
        algorithm: Algorithm,
        key: &Zval,
        message: BinarySlice<u8>,
        signature: BinarySlice<u8>,
    ) -> Result<bool, PhpException> {
        let verified = |key: VerifyingKey<'_>| {
            AwsLc::verifying()
                .verified(algorithm.read(), key, message.into(), signature.into())
                .map_err(|error| CryptoError::thrown(error, None))
        };
        if let Some(shared) = key.extract::<ClassRef<SharedKey>>() {
            return verified(VerifyingKey::Shared(&shared.0));
        }
        let public = key.extract::<ClassRef<PublicKey>>().ok_or_else(|| {
            failure::type_error("a key that checks a signature is a SharedKey or a PublicKey")
        })?;
        verified(VerifyingKey::Public(public.key()?))
    }
}
