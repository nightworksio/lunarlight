//! `Lunarlight\OAuth\ProviderKeys`, the keys a provider signs its tokens
//! with, fetched from where its metadata says and kept for as long as its
//! answer allows, over the crate's.

use std::time::Duration;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_oauth::Error;

use super::sending::sending;
use super::{Metadata, OAuthError, seconds};
use crate::at::At;
use crate::crypto::{Algorithm, JwkSet, Limits};
use crate::polled::at_once;
use crate::secret::Secret;
use crate::time::told;

/// What a `ProviderKeys` is made of: the crate's own is made again of it
/// for each object that holds one, since the crate's keeps what it fetched
/// and cannot be copied.
#[derive(Clone)]
pub(super) struct Recipe {
    metadata: lunarlight_oauth::Metadata,
    least: Option<Duration>,
    most: Option<Duration>,
    last: Option<Duration>,
    between: Option<Duration>,
    limits: Option<lunarlight_crypto::Limits>,
}

impl Recipe {
    /// The crate's keys of this recipe, with nothing fetched yet.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_setting` where the metadata names no
    /// `jwks_uri`.
    pub(super) fn made(&self) -> Result<lunarlight_oauth::ProviderKeys, PhpException> {
        let mut keys =
            lunarlight_oauth::ProviderKeys::new(&self.metadata).map_err(OAuthError::thrown)?;
        if let Some(least) = self.least {
            keys = keys.least(least);
        }
        if let Some(most) = self.most {
            keys = keys.most(most);
        }
        if let Some(last) = self.last {
            keys = keys.last(last);
        }
        if let Some(between) = self.between {
            keys = keys.between(between);
        }
        if let Some(limits) = self.limits {
            keys = keys.limits(limits);
        }
        Ok(keys)
    }
}

/// The keys a provider signs its tokens with, fetched from the `jwks_uri`
/// its metadata names. A set is kept for as long as its answer's
/// `Cache-Control` says, within `LEAST` and `MOST` seconds, and a key it
/// does not hold fetches it again, no sooner than `BETWEEN` seconds after
/// the last fetch, so a token naming a key nobody has cannot make every
/// check ask the provider. Where a fetch fails, the set kept is used for
/// `LAST` seconds more. It sends nothing itself: each request goes through
/// the callable handed to `key()` and `keyOf()`. Its builders answer new
/// keys with nothing fetched yet.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\ProviderKeys")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct ProviderKeys {
    pub(super) recipe: Recipe,
    keys: lunarlight_oauth::ProviderKeys,
}

impl ProviderKeys {
    /// The keys of `recipe`.
    ///
    /// # Errors
    ///
    /// As `Recipe::made`.
    fn of(recipe: Recipe) -> Result<Self, PhpException> {
        Ok(Self {
            keys: recipe.made()?,
            recipe,
        })
    }

    /// The same keys, with `change` made to their recipe.
    ///
    /// # Errors
    ///
    /// As `Recipe::made`.
    fn changed(&self, change: impl FnOnce(&mut Recipe)) -> Result<Self, PhpException> {
        let mut recipe = self.recipe.clone();
        change(&mut recipe);
        Self::of(recipe)
    }
}

#[php_impl]
impl ProviderKeys {
    /// The fewest seconds a set is kept, whatever its answer says.
    const LEAST: u64 = lunarlight_oauth::ProviderKeys::LEAST.as_secs();

    /// The most seconds a set is kept, whatever its answer says.
    const MOST: u64 = lunarlight_oauth::ProviderKeys::MOST.as_secs();

    /// How many seconds past its time a set is still used where it cannot
    /// be fetched again.
    const LAST: u64 = lunarlight_oauth::ProviderKeys::LAST.as_secs();

    /// The fewest seconds between two fetches of the set.
    const BETWEEN: u64 = lunarlight_oauth::ProviderKeys::BETWEEN.as_secs();

    /// The keys of the issuer `metadata` describes, fetched from its
    /// `jwks_uri`.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_setting` where it names no `jwks_uri`.
    pub fn __construct(metadata: &Metadata) -> Result<Self, PhpException> {
        Self::of(Recipe {
            metadata: metadata.0.clone(),
            least: None,
            most: None,
            last: None,
            between: None,
            limits: None,
        })
    }

    /// The same keys, kept for `least` seconds at least.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero.
    pub fn least(&self, least: i64) -> Result<Self, PhpException> {
        let least = seconds(least)?;
        self.changed(|recipe| recipe.least = Some(least))
    }

    /// The same keys, kept for `most` seconds at most.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero.
    pub fn most(&self, most: i64) -> Result<Self, PhpException> {
        let most = seconds(most)?;
        self.changed(|recipe| recipe.most = Some(most))
    }

    /// The same keys, a set used `last` seconds past its time where it
    /// cannot be fetched again.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero.
    pub fn last(&self, last: i64) -> Result<Self, PhpException> {
        let last = seconds(last)?;
        self.changed(|recipe| recipe.last = Some(last))
    }

    /// The same keys, fetched no sooner than `between` seconds after the
    /// last fetch.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero.
    pub fn between(&self, between: i64) -> Result<Self, PhpException> {
        let between = seconds(between)?;
        self.changed(|recipe| recipe.between = Some(between))
    }

    /// The same keys, their set read within `limits`.
    ///
    /// # Errors
    ///
    /// None the limits make: the metadata was read when the keys were made.
    pub fn limits(&self, limits: &Limits) -> Result<Self, PhpException> {
        let limits = limits.read();
        self.changed(|recipe| recipe.limits = Some(limits))
    }

    /// The issuer whose keys they are.
    #[php(getter)]
    pub fn get_issuer(&self) -> String {
        self.keys.issuer().to_owned()
    }

    /// Where they are fetched from.
    #[php(getter)]
    pub fn get_jwks_uri(&self) -> String {
        self.keys.jwks_uri().to_owned()
    }

    /// The set of the one key a token signed under `algorithm` is checked
    /// with, named `id` where its header names one, sending through `send`,
    /// a callable that takes a `Lunarlight\Http\Request` and answers its
    /// `Lunarlight\Http\Response`, at the time `clock` tells, or PHP's own
    /// where it is left out.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `unfit_key` for an algorithm of a shared key, or
    /// where the key of that id is of another kind; of `unknown_key` where
    /// the set holds no such key; and where the set could not be fetched
    /// and none kept has the key: of `unanswered` where nothing answered,
    /// with what `send` threw before it; of `busy` and `refused` for a
    /// status that is no success; of `too_large` for an answer past the
    /// limits; and of `malformed` for one that is no key set. A `TypeError`
    /// where `send` is no callable or answered no `Response`, or the clock
    /// is of another type.
    pub fn key(
        &self,
        send: &Zval,
        algorithm: Algorithm,
        id: Option<&str>,
        clock: Option<&Zval>,
    ) -> Result<JwkSet, PhpException> {
        let at = At(told(clock)?);
        let key = sending(
            send,
            |sent| {
                let algorithm = algorithm.read();
                let key = async { self.keys.key(sent, &at, id, algorithm).await.map_err(Some) };
                at_once(key, None::<Error>)
            },
            OAuthError::after,
        );
        key.map(JwkSet)
    }

    /// The set of the one key `token`, a JWS in the compact form, is
    /// checked with, as its header names it, as `key()` finds it. The
    /// token is not checked.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `malformed` where it is no JWS, marks a member of
    /// its header as critical or names no algorithm JWS registers a
    /// signature under, and as `key()` throws; a `ValueError` where it is
    /// not UTF-8.
    #[php(sensitive(token))]
    pub fn key_of(
        &self,
        send: &Zval,
        token: &Secret,
        clock: Option<&Zval>,
    ) -> Result<JwkSet, PhpException> {
        let (token, at) = (token.text()?, At(told(clock)?));
        let key = sending(
            send,
            |sent| {
                let key = async {
                    self.keys
                        .key_of(sent, &at, token.expose())
                        .await
                        .map_err(Some)
                };
                at_once(key, None::<Error>)
            },
            OAuthError::after,
        );
        key.map(JwkSet)
    }
}
