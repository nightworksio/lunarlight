//! `Lunarlight\Crypto\PrivateKey`, a key that signs, and `Key`, which reads
//! the key a secret holds for an algorithm.
//!
//! A private key is held as the crate holds it, as PKCS#8 in a secret no
//! printer of PHP reaches: a dump shows its kind, its name and its
//! redaction, it has no string, it cannot be serialised, and its bytes
//! leave only through a method whose name starts with `expose`. A key is
//! drawn as a native process draws it, through `lunarlight-crypto-native`
//! with aws-lc.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ClassRef, ZendHashTable, Zval};
use lunarlight_crypto::ED25519_SEED_LENGTH;
use lunarlight_crypto_native::AwsLc;

use super::drawn::{drawing, drawing_or};
use super::key::text;
use super::{Algorithm, CryptoError, Curve, DrawError, KeyError, KeyKind, PublicKey, SharedKey};
use crate::failure;
use crate::secret::Secret;
use crate::thrown::{made_by_factories, unmade_object};

/// A private key, which signs: an RSA key, an EC key on P-256 or P-384, or
/// an Ed25519 key. It is held as the crate holds it, as PKCS#8 in a
/// secret: a dump shows its kind, its name and its redaction, it has no
/// string, it cannot be serialised, and its bytes leave only through
/// `exposePkcs8()` and `exposePem()`, which the caller writes.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\PrivateKey")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct PrivateKey(Option<lunarlight_crypto::PrivateKey>);

#[php_impl]
impl PrivateKey {
    /// How many bytes an Ed25519 key's seed is.
    #[php(name = "ED25519_SEED_LENGTH")]
    const ED25519_SEED_LENGTH: usize = ED25519_SEED_LENGTH;

    /// The key the one PEM block `pem` holds: a `PRIVATE KEY`, which is
    /// PKCS#8, an `RSA PRIVATE KEY`, which is PKCS#1, or an `EC PRIVATE
    /// KEY`, which is SEC1, named after the secret. An encrypted key is
    /// refused: the password is the caller's to apply.
    ///
    /// # Errors
    ///
    /// A `KeyError` where it is not one such block, or what it holds cannot
    /// be read, naming the secret.
    #[php(sensitive(pem))]
    pub fn from_pem(pem: &Secret) -> Result<Self, PhpException> {
        read(lunarlight_crypto::PrivateKey::from_pem(&text(pem)))
    }

    /// The key a DER PKCS#8 `PrivateKeyInfo` or `OneAsymmetricKey` holds
    /// (RFC 5958), named after the secret.
    ///
    /// # Errors
    ///
    /// A `KeyError` where it is not one, or holds a key of another
    /// algorithm or curve.
    #[php(sensitive(der))]
    pub fn from_pkcs8(der: &Secret) -> Result<Self, PhpException> {
        read(lunarlight_crypto::PrivateKey::from_pkcs8(der.0.clone()))
    }

    /// The RSA key a DER PKCS#1 `RSAPrivateKey` holds, named after the
    /// secret.
    ///
    /// # Errors
    ///
    /// A `KeyError` where it is not one with two primes.
    #[php(sensitive(der))]
    pub fn from_pkcs1(der: &Secret) -> Result<Self, PhpException> {
        read(lunarlight_crypto::PrivateKey::from_pkcs1(&der.0))
    }

    /// The EC key a DER SEC1 `ECPrivateKey` holds (RFC 5915), which names
    /// its curve, named after the secret.
    ///
    /// # Errors
    ///
    /// A `KeyError` where it is not one, names no curve, or another than
    /// P-256 and P-384.
    #[php(sensitive(der))]
    pub fn from_sec1(der: &Secret) -> Result<Self, PhpException> {
        read(lunarlight_crypto::PrivateKey::from_sec1(&der.0))
    }

    /// The EC key on `curve` whose private value is `private`, big-endian at
    /// the curve's length, and whose public point is `point`, uncompressed,
    /// named after the secret. The point is not held to the private value
    /// here: what signs with the key refuses one that is not its own.
    ///
    /// # Errors
    ///
    /// A `KeyError` where `point` is not a point of the curve's length, and
    /// of `Reason::Invalid` where `private` is not as long as the curve's
    /// private values.
    #[php(sensitive(private, point))]
    pub fn ec(
        curve: Curve,
        private: &Secret,
        point: BinarySlice<u8>,
    ) -> Result<Self, PhpException> {
        read(lunarlight_crypto::PrivateKey::from_ec(
            curve.read(),
            &private.0,
            point.into(),
        ))
    }

    /// The Ed25519 key whose 32 bytes of seed are `seed`, named after the
    /// secret.
    ///
    /// # Errors
    ///
    /// A `KeyError` of `Reason::Invalid` where they are not 32 bytes.
    #[php(sensitive(seed))]
    pub fn ed25519(seed: &Secret) -> Result<Self, PhpException> {
        read(lunarlight_crypto::PrivateKey::from_ed25519(&seed.0))
    }

    /// A key of `kind` drawn from `random`, a `Random\Randomizer`, PHP's
    /// own where it is left out, written as PKCS#8 as OpenSSL writes it and
    /// named after no secret: an Ed25519 key from 32 bytes, its seed, and a
    /// key on P-256 or P-384 from the curve's length of bytes, read
    /// big-endian and drawn again where they are zero or not below the
    /// curve's order, four times at most. The same bytes draw the same key
    /// in every language.
    ///
    /// # Errors
    ///
    /// A `DrawError` of `DrawReason::Unsupported` for a key of any other
    /// kind, asked before anything is drawn, of `DrawReason::Unavailable`
    /// where the randomizer gives no bytes, with what it threw before it,
    /// and of `DrawReason::OutOfRange` where no draw is a scalar of the
    /// curve; and a `TypeError` for a randomizer of another type.
    pub fn drawn(kind: KeyKind, random: Option<&Zval>) -> Result<Self, PhpException> {
        drawing_or(
            random,
            |drawn| AwsLc::new(drawn).drawn(kind.read()),
            |error, previous| DrawError::thrown(&error, previous),
        )
        .map(Self::of)
    }

    /// An RSA key of `bits` bits, 2048, 3072, 4096 or 8192, with the public
    /// exponent 65537, which AWS-LC searches for with the system's source
    /// of random bytes, written as PKCS#8 and named after no secret.
    ///
    /// # Errors
    ///
    /// A `DrawError` of `DrawReason::UnsupportedBits` for any other size,
    /// asked before anything is drawn.
    pub fn drawn_rsa(bits: i64) -> Result<Self, PhpException> {
        // A size below zero is no size that is drawn, as none is.
        let bits = usize::try_from(bits).unwrap_or(0);
        AwsLc::verifying()
            .drawn_rsa(bits)
            .map(Self::of)
            .map_err(|error| DrawError::thrown(&error, None))
    }

    /// The name of the secret the key was read from, or `null` where it
    /// has none.
    ///
    /// # Errors
    ///
    /// An `Error` where the key was not made by the extension, which PHP
    /// never makes of a final class of it.
    #[php(getter)]
    pub fn get_name(&self) -> Result<Option<String>, PhpException> {
        Ok(self.key()?.name().map(str::to_owned))
    }

    /// The kind of the key.
    ///
    /// # Errors
    ///
    /// As the name.
    pub fn kind(&self) -> Result<KeyKind, PhpException> {
        KeyKind::of(self.key()?.kind())
    }

    /// How it is shown wherever its bytes would be: `[REDACTED:NAME]`, or
    /// `[REDACTED]` where it has no name.
    ///
    /// # Errors
    ///
    /// As the name.
    pub fn redacted(&self) -> Result<String, PhpException> {
        Ok(self.key()?.pkcs8_der().redacted())
    }

    /// The key as PKCS#8 DER, for the code that hands it to another library
    /// and nothing else: whatever is done with what it answers is done by a
    /// caller that wrote `expose`.
    ///
    /// # Errors
    ///
    /// As the name.
    pub fn expose_pkcs8(&self) -> Result<Binary<u8>, PhpException> {
        Ok(Binary::from(self.key()?.pkcs8_der().expose().clone()))
    }

    /// The key as a `PRIVATE KEY` PEM block, for the file a server reads it
    /// from and nothing else: whatever is done with what it answers is done
    /// by a caller that wrote `expose`.
    ///
    /// # Errors
    ///
    /// As the name.
    pub fn expose_pem(&self) -> Result<String, PhpException> {
        Ok(self.key()?.to_pem().expose().clone())
    }

    /// The public half, worked out from the private value by aws-lc.
    ///
    /// # Errors
    ///
    /// A `CryptoError` of `Failure::Refused` where the library does not read
    /// the key, or its public point is not its own.
    pub fn public(&self) -> Result<PublicKey, PhpException> {
        let key = self.key()?;
        drawing(None, |drawn| AwsLc::new(drawn).public_half(key)).map(PublicKey::of)
    }

    /// The public key the key carries beside its private value, as it is
    /// written, and not held to the private value; or `null` where it
    /// carries none.
    ///
    /// # Errors
    ///
    /// As the name.
    pub fn carried(&self) -> Result<Option<PublicKey>, PhpException> {
        Ok(self.key()?.carried().map(PublicKey::of))
    }

    /// What a dump shows of it: its kind, its name and its redaction.
    ///
    /// # Errors
    ///
    /// As the name, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let key = self.key()?;
        let mut shown = ZendHashTable::new();
        shown.insert("kind", key.kind().name())?;
        shown.insert("name", key.name())?;
        shown.insert("key", key.pkcs8_der().redacted())?;
        Ok(shown)
    }
}

impl PrivateKey {
    /// The key it holds.
    ///
    /// # Errors
    ///
    /// An `Error` where it holds none, which only an object PHP made with
    /// no constructor does, and PHP makes none of a final class of the
    /// extension.
    pub(crate) fn key(&self) -> Result<&lunarlight_crypto::PrivateKey, PhpException> {
        self.0.as_ref().ok_or_else(unmade_object)
    }

    /// The object of `key`.
    pub(crate) const fn of(key: lunarlight_crypto::PrivateKey) -> Self {
        Self(Some(key))
    }
}

/// The key `read` read, or its refusal, to be thrown.
///
/// # Errors
///
/// The `KeyError` it answers.
fn read(
    read: Result<lunarlight_crypto::PrivateKey, lunarlight_crypto::KeyError>,
) -> Result<PrivateKey, PhpException> {
    read.map(PrivateKey::of).map_err(KeyError::thrown)
}

/// What reads the key a secret holds for signing under an algorithm. Only
/// its static `read()` is called.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Key")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Key;

#[php_impl]
impl Key {
    /// The key `text` holds for signing under `algorithm`, named after the
    /// secret: for an HMAC, a `SharedKey` of the bytes of the text, as a
    /// webhook's signing secret is written; for any other algorithm, the
    /// `PrivateKey` of one PEM block, whatever its kind. A key of another
    /// kind than the algorithm takes is refused where it signs.
    ///
    /// # Errors
    ///
    /// A `KeyError` as `SharedKey` or `PrivateKey::fromPem()` refuses the
    /// text, naming the secret.
    #[php(sensitive(text))]
    pub fn read(algorithm: Algorithm, text: &Secret) -> Result<Zval, PhpException> {
        let read = lunarlight_crypto::Key::read(algorithm.read(), &super::key::text(text))
            .map_err(KeyError::thrown)?;
        let key = match read {
            lunarlight_crypto::Key::Shared(key) => SharedKey(key).into_zval(false),
            lunarlight_crypto::Key::Private(key) => PrivateKey::of(key).into_zval(false),
        };
        key.map_err(PhpException::from)
    }
}

/// What `work` answers of the key PHP handed over to sign with under
/// `algorithm`, as the crate borrows one: a `SharedKey`, a `PrivateKey`,
/// or a `Secret` whose text `Key::read()` reads for the algorithm.
///
/// # Errors
///
/// A `CryptoError` of `Failure::Unread` where the secret holds no key,
/// with the `KeyError` it holds as its message, a `TypeError` for a value
/// of another type, and what `work` answers.
pub(crate) fn signing<T>(
    algorithm: Algorithm,
    key: &Zval,
    work: impl FnOnce(lunarlight_crypto::SigningKey<'_>) -> Result<T, PhpException>,
) -> Result<T, PhpException> {
    if let Some(shared) = key.extract::<ClassRef<SharedKey>>() {
        return work(lunarlight_crypto::SigningKey::Shared(&shared.0));
    }
    if let Some(private) = key.extract::<ClassRef<PrivateKey>>() {
        return work(lunarlight_crypto::SigningKey::Private(private.key()?));
    }
    let secret = key.extract::<ClassRef<Secret>>().ok_or_else(|| {
        failure::type_error("a key that signs is a SharedKey, a PrivateKey or a Secret")
    })?;
    let read = lunarlight_crypto::Key::read(algorithm.read(), &text(&secret))
        .map_err(|error| CryptoError::thrown(error.into(), None))?;
    work(read.signing())
}
