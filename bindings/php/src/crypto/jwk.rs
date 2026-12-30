//! `Lunarlight\Crypto\Jwk`: one JSON Web Key (RFC 7517), the key and what
//! its writer says it is for.
//!
//! A JWK with private members holds a private key beside its public key,
//! and one of type `oct` a shared key, each a secret as the crate holds
//! it: a dump shows its kind, its id and its key's redaction, it has no
//! string, it cannot be serialised, and its private key or shared key is
//! reached through `private()`, `shared()` or `signing()`, whose bytes
//! leave only through a method whose name starts with `expose`. What a
//! JWK writes of itself, `toPublicJson()`, is its public members alone, so
//! a private key's JWK is published as its public half.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};

use super::{Algorithm, KeyError, KeyKind, PrivateKey, PublicKey, SharedKey};
use crate::secret::Secret;
use crate::thrown::{made_by_factories, unmade_object};

/// One JSON Web Key: an RSA key, an EC key on P-256 or P-384, an Ed25519
/// key, or a shared secret, public or private, with its `kid`, `alg` and
/// `use` where its writer gives them. It is held as the crate holds it: a
/// dump shows its kind, its id and its key's redaction, it has no string,
/// and it cannot be serialised.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Jwk")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Jwk(Option<lunarlight_crypto::Jwk>);

#[php_impl]
impl Jwk {
    /// The JWK the text `json` holds, which may be a private key's, so no
    /// trace shows it. A private or shared key kept among secrets is read
    /// by `readSecret()`, which names it.
    ///
    /// # Errors
    ///
    /// A `KeyError` where it is longer than `PublicKey::MOST_TEXT_BYTES`,
    /// is not a JSON object, or is not a key of type `RSA`, `EC` on P-256 or
    /// P-384, `OKP` on Ed25519, or `oct`, with the members its type
    /// requires.
    #[php(sensitive(json))]
    pub fn read(json: BinarySlice<u8>) -> Result<Self, PhpException> {
        lunarlight_crypto::Jwk::read(json.into())
            .map(Self::of)
            .map_err(KeyError::thrown)
    }

    /// The JWK the secret `json` holds, its key named after the secret.
    ///
    /// # Errors
    ///
    /// A `KeyError` as `read()` refuses it, naming the secret.
    #[php(sensitive(json))]
    pub fn read_secret(json: &Secret) -> Result<Self, PhpException> {
        lunarlight_crypto::Jwk::read_secret(&super::key::text(json))
            .map(Self::of)
            .map_err(KeyError::thrown)
    }

    /// The JWK of the public key `key`, with no `kid`, `alg` or `use`, for
    /// a set that is published; `null` for an ML-DSA key, which JWS gives
    /// no form.
    ///
    /// # Errors
    ///
    /// An `Error` where the key was not made by the extension.
    pub fn public_of(key: &PublicKey) -> Result<Option<Self>, PhpException> {
        let key = key.key()?.clone();
        Ok(lunarlight_crypto::Jwk::public_of(key).map(Self::of))
    }

    /// The same key, named `id` by its `kid`.
    ///
    /// # Errors
    ///
    /// As `id()`.
    pub fn with_id(&self, id: &str) -> Result<Self, PhpException> {
        Ok(Self::of(self.jwk()?.clone().with_id(id)))
    }

    /// The same key, for `algorithm` alone by its `alg`: its JWS name, and
    /// none where JWS gives it none, since a JWK names an algorithm by that
    /// name alone.
    ///
    /// # Errors
    ///
    /// As `id()`.
    pub fn with_algorithm(&self, algorithm: Algorithm) -> Result<Self, PhpException> {
        let jwk = self.jwk()?.clone();
        Ok(Self::of(jwk.with_algorithm(algorithm.read())))
    }

    /// The same key, for `usage` alone by its `use`: `sig` for a key that
    /// signs, `enc` for one that encrypts.
    ///
    /// # Errors
    ///
    /// As `id()`.
    pub fn with_usage(&self, usage: &str) -> Result<Self, PhpException> {
        Ok(Self::of(self.jwk()?.clone().with_usage(usage)))
    }

    /// The key as a set publishes it: the public members its type
    /// requires, and its `kid`, `alg` and `use` where it has them, in the
    /// order of their names and with no whitespace; `null` for a shared
    /// key or an ML-DSA key, neither of which is published. A private key
    /// is written as its public half alone, so the same set is the same
    /// bytes in every language and no private member is published.
    ///
    /// # Errors
    ///
    /// As `id()`.
    pub fn to_public_json(&self) -> Result<Option<String>, PhpException> {
        Ok(self.jwk()?.to_public_json())
    }

    /// Its `kid`, or `null` where it has none.
    ///
    /// # Errors
    ///
    /// An `Error` where the key was not made by the extension, which PHP
    /// never makes of a final class of it.
    pub fn id(&self) -> Result<Option<String>, PhpException> {
        Ok(self.jwk()?.id().map(str::to_owned))
    }

    /// Its `alg`, as it is written, or `null` where it has none.
    ///
    /// # Errors
    ///
    /// As `id()`.
    pub fn algorithm(&self) -> Result<Option<String>, PhpException> {
        Ok(self.jwk()?.algorithm().map(str::to_owned))
    }

    /// Its `use`, or `null` where it has none.
    ///
    /// # Errors
    ///
    /// As `id()`.
    pub fn usage(&self) -> Result<Option<String>, PhpException> {
        Ok(self.jwk()?.usage().map(str::to_owned))
    }

    /// The kind of its key.
    ///
    /// # Errors
    ///
    /// As `id()`.
    pub fn kind(&self) -> Result<KeyKind, PhpException> {
        KeyKind::of(self.jwk()?.kind())
    }

    /// Its public key, or `null` for a shared secret.
    ///
    /// # Errors
    ///
    /// As `id()`.
    pub fn public(&self) -> Result<Option<PublicKey>, PhpException> {
        Ok(self.jwk()?.public().cloned().map(PublicKey::of))
    }

    /// Its private key, or `null` where it has no private members.
    ///
    /// # Errors
    ///
    /// As `id()`.
    pub fn private(&self) -> Result<Option<PrivateKey>, PhpException> {
        Ok(self.jwk()?.private().cloned().map(PrivateKey::of))
    }

    /// Its shared secret, or `null` where it is of another type than
    /// `oct`.
    ///
    /// # Errors
    ///
    /// As `id()`.
    pub fn shared(&self) -> Result<Option<SharedKey>, PhpException> {
        Ok(self.jwk()?.shared().cloned().map(SharedKey))
    }

    /// The key it signs with, a `SharedKey` or a `PrivateKey`, or `null`
    /// for a public key alone.
    ///
    /// # Errors
    ///
    /// As `id()`.
    pub fn signing(&self) -> Result<Zval, PhpException> {
        let jwk = self.jwk()?;
        let key = match (jwk.shared(), jwk.private()) {
            (Some(shared), _) => SharedKey(shared.clone()).into_zval(false),
            (None, Some(private)) => PrivateKey::of(private.clone()).into_zval(false),
            (None, None) => Ok(Zval::null()),
        };
        key.map_err(PhpException::from)
    }

    /// The key it checks a signature with: a `SharedKey`, or the
    /// `PublicKey` of a public or private key.
    ///
    /// # Errors
    ///
    /// As `id()`.
    pub fn verifying(&self) -> Result<Zval, PhpException> {
        let jwk = self.jwk()?;
        let key = match (jwk.shared(), jwk.public()) {
            (Some(shared), _) => SharedKey(shared.clone()).into_zval(false),
            (None, public) => public.cloned().map(PublicKey::of).into_zval(false),
        };
        key.map_err(PhpException::from)
    }

    /// Whether it is a key `algorithm` signs or checks with: of the kind it
    /// takes, with an `alg` that is its JWS name where it has one, and a
    /// `use` of `sig` where it has one.
    ///
    /// # Errors
    ///
    /// As `id()`.
    pub fn fits(&self, algorithm: Algorithm) -> Result<bool, PhpException> {
        Ok(self.jwk()?.fits(algorithm.read()))
    }

    /// What a dump shows of it: its kind, its id, and the redaction of a
    /// private or shared key, or `null` for a public key alone.
    ///
    /// # Errors
    ///
    /// As `id()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let jwk = self.jwk()?;
        let redacted = match (jwk.shared(), jwk.private()) {
            (Some(shared), _) => Some(shared.secret().redacted()),
            (None, private) => private.map(|private| private.pkcs8_der().redacted()),
        };
        let mut shown = ZendHashTable::new();
        shown.insert("kind", jwk.kind().name())?;
        shown.insert("id", jwk.id())?;
        shown.insert("key", redacted)?;
        Ok(shown)
    }
}

impl Jwk {
    /// The object of `jwk`.
    pub(crate) const fn of(jwk: lunarlight_crypto::Jwk) -> Self {
        Self(Some(jwk))
    }

    /// The JWK it holds.
    ///
    /// # Errors
    ///
    /// An `Error` where it holds none, which only an object PHP made with
    /// no constructor does, and PHP makes none of a final class of the
    /// extension.
    pub(crate) fn jwk(&self) -> Result<&lunarlight_crypto::Jwk, PhpException> {
        self.0.as_ref().ok_or_else(unmade_object)
    }
}
