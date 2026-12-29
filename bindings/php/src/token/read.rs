//! `Lunarlight\Token\Expect`, what a presented token has to be, `Claims`, what
//! one that holds claims, and `Spend`, what spending it once asks of a store.

use std::time::Duration;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;

use super::{Hash, TokenError};
use crate::number::{count, whole};
use crate::thrown::never_made;
use crate::time;

/// What a presented token has to be: for a purpose, within a leeway of its
/// times, and from an issuer and for an audience where they are named.
#[php_class]
#[php(name = "Lunarlight\\Token\\Expect")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Expect {
    purpose: String,
    leeway: Duration,
    issuer: Option<String>,
    audience: Option<String>,
}

#[php_impl]
impl Expect {
    /// The seconds the clock of whoever made a token may be off by, where
    /// nothing else is asked.
    const LEEWAY: i64 = 60;

    /// A token for `purpose`, its times read with `leeway` seconds,
    /// `Expect::LEEWAY` where it is left out, made by `issuer` where it is
    /// named, and for `audience`: where none is named, a token that says whom
    /// it is for is refused.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `leeway` is below zero.
    pub fn __construct(
        purpose: String,
        leeway: Option<i64>,
        issuer: Option<String>,
        audience: Option<String>,
    ) -> Result<Self, PhpException> {
        let leeway = count(leeway.unwrap_or(Self::LEEWAY), "a leeway")?;
        Ok(Self {
            purpose,
            leeway: Duration::from_secs(leeway),
            issuer,
            audience,
        })
    }

    /// What it is for.
    #[php(getter)]
    pub fn get_purpose(&self) -> String {
        self.purpose.clone()
    }

    /// The seconds its times are read with.
    #[php(getter)]
    pub fn get_leeway(&self) -> i64 {
        whole(self.leeway.as_secs())
    }

    /// Who made it.
    #[php(getter)]
    pub fn get_issuer(&self) -> Option<String> {
        self.issuer.clone()
    }

    /// Who reads it.
    #[php(getter)]
    pub fn get_audience(&self) -> Option<String> {
        self.audience.clone()
    }
}

impl Expect {
    /// What the crate is asked.
    pub(super) fn asked(&self) -> lunarlight_token::Expect<'_> {
        let mut asked = lunarlight_token::Expect::new(&self.purpose).leeway(self.leeway);
        if let Some(issuer) = &self.issuer {
            asked = asked.issuer(issuer);
        }
        if let Some(audience) = &self.audience {
            asked = asked.audience(audience);
        }
        asked
    }
}

/// What a token that holds claims.
#[php_class]
#[php(name = "Lunarlight\\Token\\Claims")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Claims(pub(super) lunarlight_token::Claims);

#[php_impl]
impl Claims {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The id of the key it was signed under.
    #[php(getter)]
    pub fn get_key_id(&self) -> String {
        self.0.key_id().to_owned()
    }

    /// What it is for.
    #[php(getter)]
    pub fn get_purpose(&self) -> String {
        self.0.purpose().to_owned()
    }

    /// When it was issued.
    #[php(getter)]
    pub fn get_issued(&self) -> Result<Zval, PhpException> {
        time::date(self.0.issued())
    }

    /// When it expires, without the leeway.
    #[php(getter)]
    pub fn get_expires(&self) -> Result<Zval, PhpException> {
        time::date(self.0.expires())
    }

    /// The subject it carries, where it carries one.
    #[php(getter)]
    pub fn get_subject(&self) -> Option<String> {
        self.0.subject().map(str::to_owned)
    }

    /// Who it says made it, where it says.
    #[php(getter)]
    pub fn get_issuer(&self) -> Option<String> {
        self.0.issuer().map(str::to_owned)
    }

    /// The hash of the token, by which its issuer finds what it kept of it.
    #[php(getter)]
    pub fn get_hash(&self) -> Hash {
        Hash(*self.0.hash())
    }

    /// What the application's store is asked, for a token that is used once.
    #[php(getter)]
    pub fn get_spend(&self) -> Spend {
        Spend(*self.0.spend())
    }

    /// The same claims, where `written` says that the store took `$spend` as
    /// the first to write it.
    ///
    /// # Errors
    ///
    /// A `TokenError` where it did not: the token was used before.
    pub fn once(&self, written: bool) -> Result<Self, PhpException> {
        let claims = self.0.clone().once(written);
        claims.map(Self).map_err(TokenError::thrown)
    }
}

/// What a token used once asks of the application's store: to write `$hash`
/// where nothing is written yet, in one step, and to keep it until `$until`.
/// One step is an insert a unique key refuses; a read and then a write lets
/// two that arrive together both succeed.
#[php_class]
#[php(name = "Lunarlight\\Token\\Spend")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Spend(lunarlight_token::Spend);

#[php_impl]
impl Spend {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The key the store writes.
    #[php(getter)]
    pub fn get_hash(&self) -> Hash {
        Hash(*self.0.hash())
    }

    /// Until when the store keeps it: the token's expiry and the leeway it was
    /// read with.
    #[php(getter)]
    pub fn get_until(&self) -> Result<Zval, PhpException> {
        time::date(self.0.until())
    }
}
