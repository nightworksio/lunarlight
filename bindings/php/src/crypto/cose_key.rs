//! `Lunarlight\Crypto\CoseKey`: a public key read from a `COSE_Key`, with
//! the algorithm it is for and the bytes it was read from. Nothing in it
//! is a secret.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{Algorithm, PublicKey};
use crate::number::whole;
use crate::thrown::{made_by_factories, unmade_object};

/// A public key read from a `COSE_Key` by `PublicKey::fromCose()`, with the
/// algorithm its `alg` names, which fits it, and how many bytes it took.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\CoseKey")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct CoseKey(Option<lunarlight_crypto::CoseKey>);

#[php_impl]
impl CoseKey {
    /// The key.
    ///
    /// # Errors
    ///
    /// An `Error` where the key was not made by the extension, which PHP
    /// never makes of a final class of it.
    pub fn key(&self) -> Result<PublicKey, PhpException> {
        Ok(PublicKey::of(self.read()?.key().clone()))
    }

    /// The algorithm the key is for.
    ///
    /// # Errors
    ///
    /// As `key()`, and an `Error` that names an algorithm PHP has no case
    /// for, which no build of the extension's own crate makes.
    pub fn algorithm(&self) -> Result<Algorithm, PhpException> {
        Algorithm::of_crate(self.read()?.algorithm())
    }

    /// The bytes the key was read from, from the start of what was handed
    /// over: where what follows it begins.
    ///
    /// # Errors
    ///
    /// As `key()`.
    pub fn length(&self) -> Result<i64, PhpException> {
        Ok(whole(self.read()?.length()))
    }
}

impl CoseKey {
    /// The object of `read`.
    pub(crate) const fn of(read: lunarlight_crypto::CoseKey) -> Self {
        Self(Some(read))
    }

    /// The key it holds.
    ///
    /// # Errors
    ///
    /// An `Error` where it holds none, which only an object PHP made with
    /// no constructor does.
    fn read(&self) -> Result<&lunarlight_crypto::CoseKey, PhpException> {
        self.0.as_ref().ok_or_else(unmade_object)
    }
}
