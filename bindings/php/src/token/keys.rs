//! `Lunarlight\Token\Signing`, the key new tokens are signed with, and `Keys`,
//! every key a token is read under.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_crypto_native::AwsLc;
use lunarlight_token::{Error, Kind};

use super::{At, Claims, Expect, Mint, Minted, TokenError};
use crate::crypto::{PrivateKey, PublicKey, SharedKey, drawing_or};
use crate::number::whole;
use crate::polled::at_once;
use crate::secret::Secret;
use crate::thrown::never_made;
use crate::time::told;

/// The one key new tokens are signed with, under its id. A key is rotated by
/// signing with a new one under a new id while `Keys` still holds the old
/// one.
#[php_class]
#[php(name = "Lunarlight\\Token\\Signing")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Signing(lunarlight_token::Signing);

#[php_impl]
impl Signing {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// Tokens signed with HMAC-SHA-256 under `key`, named `id`.
    ///
    /// # Errors
    ///
    /// A `TokenError` where `id` is no name a token carries, or `key` is
    /// shorter than `Keys::FEWEST_KEY_BYTES`.
    #[php(sensitive(key))]
    pub fn hmac(id: &str, key: &SharedKey) -> Result<Self, PhpException> {
        let signing = lunarlight_token::Signing::hmac(id, key.0.clone());
        signing.map(Self).map_err(TokenError::thrown)
    }

    /// Tokens signed with Ed25519 by `key`, named `id`. Whoever reads them
    /// holds its public half under the same id.
    ///
    /// # Errors
    ///
    /// A `TokenError` where `id` is no name a token carries, or `key` is not
    /// an Ed25519 key.
    #[php(sensitive(key))]
    pub fn ed25519(id: &str, key: &PrivateKey) -> Result<Self, PhpException> {
        let signing = lunarlight_token::Signing::ed25519(id, key.key()?.clone());
        signing.map(Self).map_err(TokenError::thrown)
    }

    /// The id its tokens carry.
    #[php(getter)]
    pub fn get_id(&self) -> String {
        self.0.id().to_owned()
    }

    /// A token as `mint` asks, issued at the second `clock` tells, and
    /// numbered by bytes drawn from `random`, a `Random\Randomizer`.
    ///
    /// # Errors
    ///
    /// A `TokenError` where `mint` is outside what a token carries, there were
    /// no bytes to draw or the key does not sign, and a `TypeError` for a
    /// clock or a randomizer of another type.
    pub fn mint(
        &self,
        mint: &Mint,
        random: Option<&Zval>,
        clock: Option<&Zval>,
    ) -> Result<Minted, PhpException> {
        let (clock, asked) = (At(told(clock)?), mint.asked());
        let minted = drawing_or(
            random,
            |drawn| {
                let signer = AwsLc::new(drawn);
                let minted = self.0.mint(&signer, drawn, &clock, &asked);
                at_once(minted, Error::from(Kind::Crypto))
            },
            TokenError::after,
        );
        minted.map(Minted)
    }
}

/// Every key a token is read under, each by its id. A token is read under the
/// key it names alone, by the algorithm that key is for.
#[php_class]
#[php(name = "Lunarlight\\Token\\Keys")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Keys(lunarlight_token::Keys);

#[php_impl]
impl Keys {
    /// The fewest bytes of a shared key a token is signed with.
    const FEWEST_KEY_BYTES: i64 = 32;

    /// No keys, which read no token.
    pub fn __construct() -> Self {
        Self(lunarlight_token::Keys::new())
    }

    /// These keys, and tokens signed with HMAC-SHA-256 under `key`, named
    /// `id`.
    ///
    /// # Errors
    ///
    /// A `TokenError` where `id` is no name a token carries or names a key
    /// already held, or `key` is shorter than `Keys::FEWEST_KEY_BYTES`.
    #[php(sensitive(key))]
    pub fn hmac(&self, id: &str, key: &SharedKey) -> Result<Self, PhpException> {
        let keys = self.0.clone().hmac(id, key.0.clone());
        keys.map(Self).map_err(TokenError::thrown)
    }

    /// These keys, and tokens signed with Ed25519 by the private half of
    /// `key`, named `id`.
    ///
    /// # Errors
    ///
    /// A `TokenError` where `id` is no name a token carries or names a key
    /// already held, or `key` is not an Ed25519 key.
    pub fn ed25519(&self, id: &str, key: &PublicKey) -> Result<Self, PhpException> {
        let keys = self.0.clone().ed25519(id, key.key()?.clone());
        keys.map(Self).map_err(TokenError::thrown)
    }

    /// The ids of the keys, in the order they were added.
    pub fn ids(&self) -> Vec<String> {
        self.0.ids().map(str::to_owned).collect()
    }

    /// How many keys there are.
    #[php(getter)]
    pub fn get_size(&self) -> i64 {
        whole(self.0.len())
    }

    /// The claims of `presented`, where it is a token for what `expect` says,
    /// signed under one of these keys, at the time `clock` tells.
    ///
    /// # Errors
    ///
    /// A `TokenError` where it is not, or what is expected is nothing a token
    /// carries, a `TypeError` for a clock of another type, and a `ValueError`
    /// where `presented` is not UTF-8.
    #[php(sensitive(presented))]
    pub fn read(
        &self,
        presented: &Secret,
        expect: &Expect,
        clock: Option<&Zval>,
    ) -> Result<Claims, PhpException> {
        let (presented, clock) = (presented.text()?, At(told(clock)?));
        let (verifier, expect) = (AwsLc::verifying(), expect.asked());
        let claims = self.0.read(&verifier, &clock, presented.expose(), &expect);
        let claims = at_once(claims, Error::from(Kind::Crypto));
        claims.map(Claims).map_err(TokenError::thrown)
    }
}
