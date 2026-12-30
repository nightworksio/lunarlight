//! `Lunarlight\OAuth\ProviderMetadata`, an issuer's metadata, fetched
//! from where it publishes it and kept for as long as its answer allows,
//! over the crate's.

use std::time::Duration;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_oauth::Error;

use super::discovery::WellKnown;
use super::sending::sending;
use super::{Metadata, OAuthError, seconds};
use crate::at::At;
use crate::crypto::at_once;
use crate::time::told;

/// What a `ProviderMetadata` is made of: the crate's own is made again of
/// it for each object that holds one, since the crate's keeps what it
/// fetched and cannot be copied.
#[derive(Clone)]
struct Recipe {
    well_known: WellKnown,
    issuer: String,
    least: Option<Duration>,
    most: Option<Duration>,
    last: Option<Duration>,
    between: Option<Duration>,
}

impl Recipe {
    /// The crate's metadata of this recipe, with nothing fetched yet.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_url` where the issuer is not one a
    /// credential may be sent to.
    fn made(&self) -> Result<lunarlight_oauth::ProviderMetadata, PhpException> {
        let mut kept =
            lunarlight_oauth::ProviderMetadata::new(self.well_known.read(), &self.issuer)
                .map_err(OAuthError::thrown)?;
        if let Some(least) = self.least {
            kept = kept.least(least);
        }
        if let Some(most) = self.most {
            kept = kept.most(most);
        }
        if let Some(last) = self.last {
            kept = kept.last(last);
        }
        if let Some(between) = self.between {
            kept = kept.between(between);
        }
        Ok(kept)
    }
}

/// An issuer's metadata, fetched from where its `WellKnown` says. It is
/// kept for as long as its answer's `Cache-Control` says, within `LEAST`
/// and `MOST` seconds, and fetched no sooner than `BETWEEN` seconds after
/// the last fetch. Where a fetch fails, the metadata kept is used until it
/// is `LAST` seconds old, so a provider out of reach for a while stops no
/// sign-in. It sends nothing itself: each request goes through the
/// callable handed to `metadata()`. Its builders answer new metadata with
/// nothing fetched yet.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\ProviderMetadata")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct ProviderMetadata {
    recipe: Recipe,
    kept: lunarlight_oauth::ProviderMetadata,
}

impl ProviderMetadata {
    /// The metadata of `recipe`.
    ///
    /// # Errors
    ///
    /// As `Recipe::made`.
    fn of(recipe: Recipe) -> Result<Self, PhpException> {
        Ok(Self {
            kept: recipe.made()?,
            recipe,
        })
    }

    /// The same metadata, with `change` made to its recipe.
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
impl ProviderMetadata {
    /// The fewest seconds metadata is kept, whatever its answer says.
    const LEAST: u64 = lunarlight_oauth::ProviderMetadata::LEAST.as_secs();

    /// The most seconds metadata is kept, whatever its answer says.
    const MOST: u64 = lunarlight_oauth::ProviderMetadata::MOST.as_secs();

    /// How many seconds old metadata grows before it is used no more,
    /// though none other could be fetched.
    const LAST: u64 = lunarlight_oauth::ProviderMetadata::LAST.as_secs();

    /// The fewest seconds between two fetches of the metadata.
    const BETWEEN: u64 = lunarlight_oauth::ProviderMetadata::BETWEEN.as_secs();

    /// The metadata of `issuer`, published where `well_known` says, at
    /// `/.well-known/openid-configuration` where it is left out.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_url` where `issuer` is not one a credential
    /// may be sent to, or has a query or a fragment.
    pub fn __construct(issuer: &str, well_known: Option<WellKnown>) -> Result<Self, PhpException> {
        Self::of(Recipe {
            well_known: well_known.unwrap_or_default(),
            issuer: issuer.to_owned(),
            least: None,
            most: None,
            last: None,
            between: None,
        })
    }

    /// The same metadata, kept for `least` seconds at least.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero.
    pub fn least(&self, least: i64) -> Result<Self, PhpException> {
        let least = seconds(least)?;
        self.changed(|recipe| recipe.least = Some(least))
    }

    /// The same metadata, kept for `most` seconds at most.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero.
    pub fn most(&self, most: i64) -> Result<Self, PhpException> {
        let most = seconds(most)?;
        self.changed(|recipe| recipe.most = Some(most))
    }

    /// The same metadata, used no more once it is `last` seconds old.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero.
    pub fn last(&self, last: i64) -> Result<Self, PhpException> {
        let last = seconds(last)?;
        self.changed(|recipe| recipe.last = Some(last))
    }

    /// The same metadata, fetched no sooner than `between` seconds after
    /// the last fetch.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero.
    pub fn between(&self, between: i64) -> Result<Self, PhpException> {
        let between = seconds(between)?;
        self.changed(|recipe| recipe.between = Some(between))
    }

    /// The issuer whose metadata it is.
    #[php(getter)]
    pub fn get_issuer(&self) -> String {
        self.kept.issuer().to_owned()
    }

    /// Where it is fetched from.
    #[php(getter)]
    pub fn get_url(&self) -> String {
        self.kept.url().to_owned()
    }

    /// The issuer's metadata, the kept one or fetched where that is due,
    /// sending through `send`, a callable that takes a
    /// `Lunarlight\Http\Request` and answers its `Lunarlight\Http\Response`,
    /// at the time `clock` tells, or PHP's own where it is left out.
    ///
    /// # Errors
    ///
    /// Where it could not be fetched and none is kept that is younger than
    /// `LAST`: an `OAuthError` of `unanswered` where nothing answered, with
    /// what `send` threw before it, and as `Metadata::read()` throws for
    /// the answer. A `TypeError` where `send` is no callable or answered no
    /// `Response`, or the clock is of another type.
    pub fn metadata(&self, send: &Zval, clock: Option<&Zval>) -> Result<Metadata, PhpException> {
        let at = At(told(clock)?);
        let metadata = sending(
            send,
            |sent| {
                let metadata = async { self.kept.metadata(sent, &at).await.map_err(Some) };
                at_once(metadata, None::<Error>)
            },
            OAuthError::after,
        );
        metadata.map(Metadata)
    }
}
