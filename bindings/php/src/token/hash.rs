//! `Lunarlight\Token\Hash`: a token as its owner keeps it.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ClassRef, ZendHashTable};

use super::TokenError;
use crate::failure;
use crate::secret::Secret;
use crate::thrown::never_made;

/// A token as its owner keeps it: its SHA-256, `sha256:` and 64 lowercase
/// hex digits. It opens nothing, so it is written as it is.
#[php_class]
#[php(name = "Lunarlight\\Token\\Hash")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Hash(pub(super) lunarlight_token::Hash);

#[php_impl]
impl Hash {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The hash of `token`, the SHA-256 of its bytes.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `token` is not UTF-8.
    #[php(sensitive(token))]
    pub fn of(token: &Secret) -> Result<Self, PhpException> {
        Ok(Self(lunarlight_token::Hash::of(token.text()?.expose())))
    }

    /// The hash `written` names, as it is written when it is a string.
    ///
    /// # Errors
    ///
    /// A `TokenError` where it is not `sha256:` and 64 lowercase hex digits.
    pub fn read(written: &str) -> Result<Self, PhpException> {
        let hash = lunarlight_token::Hash::read(written);
        hash.map(Self).map_err(TokenError::thrown)
    }

    /// The hash whose digits alone are `hex`, as the property `hex` is.
    ///
    /// # Errors
    ///
    /// A `TokenError` where it is not 64 lowercase hex digits.
    pub fn read_hex(hex: &str) -> Result<Self, PhpException> {
        let hash = lunarlight_token::Hash::read_hex(hex);
        hash.map(Self).map_err(TokenError::thrown)
    }

    /// The first of `hashes`, a list of `Hash`, that holds `token`, or nothing
    /// where none does: a token read against the old and the new hash while
    /// it is replaced.
    ///
    /// # Errors
    ///
    /// A `TypeError` where one of them is no `Hash`, and a `ValueError` where
    /// `token` is not UTF-8.
    #[php(sensitive(token))]
    pub fn among(hashes: &ZendHashTable, token: &Secret) -> Result<Option<Hash>, PhpException> {
        let hashes = hashes.values().map(|hash| {
            let hash = hash.extract::<ClassRef<Self>>();
            hash.map(|hash| hash.0)
                .ok_or_else(|| failure::type_error("a Hash was expected"))
        });
        let (hashes, token): (Vec<_>, _) = (hashes.collect::<Result<_, _>>()?, token.text()?);
        Ok(lunarlight_token::Hash::among(&hashes, token.expose())
            .copied()
            .map(Self))
    }

    /// Its 64 hex digits, without the prefix.
    #[php(getter)]
    pub fn get_hex(&self) -> String {
        self.0.hex()
    }

    /// Whether `token` is the token it is the hash of, compared whatever the
    /// first difference.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `token` is not UTF-8.
    #[php(sensitive(token))]
    pub fn holds(&self, token: &Secret) -> Result<bool, PhpException> {
        Ok(self.0.holds(token.text()?.expose()))
    }

    /// Whether `other` is the same hash.
    pub fn equals(&self, other: &Hash) -> bool {
        self.0 == other.0
    }

    /// `sha256:` and its hex digits.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}
