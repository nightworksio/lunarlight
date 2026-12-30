//! `Lunarlight\Crypto\JwkSet`, the keys of a JWK set (RFC 7517) as an
//! issuer publishes them, and `Limits`, how much of a set is read.
//!
//! A set read from a private keystore holds private keys, so a set is held
//! as a `Jwk` is: a dump shows how many keys it read and passed over, and
//! never a key, it has no string, it cannot be serialised, and the text it
//! is read from is a `SensitiveParameter`. What it writes, `toJson()`, is
//! each key's public members alone.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ClassRef, ZendHashTable};

use super::{Jwk, KeyError};
use crate::failure;
use crate::number::{limit, whole};
use crate::thrown::made_by_factories;

/// How much of a JWK set is read: how many bytes of JSON, and how many
/// keys, those passed over among them. A set is fetched from an issuer, so
/// it is read as a stranger's text, and one past its bounds is refused
/// whole.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Limits(lunarlight_crypto::Limits);

#[php_impl]
impl Limits {
    /// The most bytes of JSON read, unless the limits say otherwise: 256
    /// KiB, room for every key a provider publishes at once, several times
    /// over.
    const MOST_BYTES: usize = lunarlight_crypto::Limits::new().most_bytes();

    /// The most keys in a set, those passed over among them, unless the
    /// limits say otherwise.
    const MOST_KEYS: usize = lunarlight_crypto::Limits::new().most_keys();

    /// The reader's own limits, each its `MOST_` constant.
    pub fn __construct() -> Self {
        Self(lunarlight_crypto::Limits::new())
    }

    /// The same limits, reading at most `bytes` bytes of JSON.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn bytes(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.bytes(limit(bytes)?)))
    }

    /// The same limits, reading a set of at most `keys` keys, those passed
    /// over among them.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `keys` is below 0.
    pub fn keys(&self, keys: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.keys(limit(keys)?)))
    }

    /// The most bytes of JSON.
    pub fn most_bytes(&self) -> i64 {
        whole(self.0.most_bytes())
    }

    /// The most keys in the set, those passed over among them.
    pub fn most_keys(&self) -> i64 {
        whole(self.0.most_keys())
    }
}

#[cfg(feature = "oauth")]
impl Limits {
    /// The crate's limits these are, for an engine that reads a key set it
    /// fetches itself, as a provider's keys are.
    pub(crate) const fn read(&self) -> lunarlight_crypto::Limits {
        self.0
    }
}

/// The keys of a JWK set. A member of a type, a curve or a form that is
/// not read here, or one without a member its type needs, is passed over,
/// as RFC 7517 (section 5) asks, so one new key in a set does not stop the
/// others from being found; `skipped()` counts them, and `skips()` says
/// whether one of them named itself by an id.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\JwkSet")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct JwkSet(pub(crate) lunarlight_crypto::JwkSet);

#[php_impl]
impl JwkSet {
    /// The keys of the set `json` holds, within `limits`, the reader's own
    /// where they are left out. It may be a private keystore, so no trace
    /// shows it.
    ///
    /// # Errors
    ///
    /// A `KeyError` where `json` passes a limit, of `Reason::TooLarge`, or
    /// is not a JSON object with a list of `keys`, of `Reason::Json`.
    #[php(sensitive(json))]
    pub fn read(json: BinarySlice<u8>, limits: Option<&Limits>) -> Result<Self, PhpException> {
        let limits = limits.map_or_else(lunarlight_crypto::Limits::new, |limits| limits.0);
        lunarlight_crypto::JwkSet::read_within(json.into(), limits)
            .map(Self)
            .map_err(KeyError::thrown)
    }

    /// A set of `keys`, in their order, to be published with `toJson()`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where one of them is no `Jwk`, and an `Error` where
    /// one was not made by the extension.
    #[php(sensitive(keys))]
    pub fn of(keys: &ZendHashTable) -> Result<Self, PhpException> {
        let keys = keys
            .values()
            .map(|key| {
                let key = key.extract::<ClassRef<Jwk>>();
                let key =
                    key.ok_or_else(|| failure::type_error("a key is a Lunarlight\\Crypto\\Jwk"));
                key?.jwk().cloned()
            })
            .collect::<Result<Vec<_>, PhpException>>()?;
        Ok(Self(lunarlight_crypto::JwkSet::of(keys)))
    }

    /// The same set with `key` after its keys.
    ///
    /// # Errors
    ///
    /// An `Error` where the key was not made by the extension.
    #[php(sensitive(key))]
    pub fn with(&self, key: &Jwk) -> Result<Self, PhpException> {
        Ok(Self(self.0.clone().with(key.jwk()?.clone())))
    }

    /// The set as an issuer publishes it, `{"keys":[…]}`: each key as
    /// `Jwk::toPublicJson()` writes it, in the order of the set, with no
    /// whitespace, and a shared key or an ML-DSA key left out.
    pub fn to_json(&self) -> String {
        self.0.to_json()
    }

    /// The first key whose `kid` is `id`, or `null`.
    pub fn find(&self, id: &str) -> Option<Jwk> {
        self.0.find(id).cloned().map(Jwk::of)
    }

    /// Every key that was read, in the order of the set.
    pub fn keys(&self) -> Vec<Jwk> {
        self.0.iter().cloned().map(Jwk::of).collect()
    }

    /// The one key that was read, where the set holds exactly one, or
    /// `null`.
    pub fn only(&self) -> Option<Jwk> {
        self.0.only().cloned().map(Jwk::of)
    }

    /// How many members of the set were passed over.
    pub fn skipped(&self) -> i64 {
        whole(self.0.skipped())
    }

    /// Whether a member the set passed over has the `kid` `id`: a token
    /// that names such a key names one that cannot be used, and not one to
    /// fetch the set again for.
    pub fn skips(&self, id: &str) -> bool {
        self.0.skips(id)
    }

    /// What a dump shows of it: how many keys it read and passed over, and
    /// never a key.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("keys", whole(self.0.len()))?;
        shown.insert("skipped", whole(self.0.skipped()))?;
        Ok(shown)
    }
}
