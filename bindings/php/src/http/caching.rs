//! `Lunarlight\Http\CacheControl`: how long an answer is kept and by whom,
//! written from typed directives, none contradicting another.

use std::time::Duration;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_http::caching;

use super::{held, held_by};
use crate::entries::invalid_argument_exception;
use crate::number;
#[cfg(feature = "problem")]
use crate::problem::{Explain, PhpInterfaceExplain};
use crate::refusal::{Refusal as _, kinds, refusal};
use crate::thrown::{made_by_factories, thrown_by_factories};

kinds!(
    /// Why directives are no `CacheControl`.
    CacheControlFault = "Lunarlight\\Http\\CacheControlFault", default Empty, [
        /// There are none.
        Empty = "Empty": "empty",
        /// One is given twice.
        Repeated = "Repeated": "repeated",
        /// Two say opposite things.
        Contradiction = "Contradiction": "contradiction",
    ]
);

refusal!(
    /// Directives that are no `CacheControl`: why.
    CacheControlError = "Lunarlight\\Http\\CacheControlError" extends invalid_argument_exception "\\InvalidArgumentException",
    told caching::CacheControlError, reason CacheControlFault
);

/// One thing a `CacheControl` tells a cache of an answer. Only the
/// extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\CacheDirective")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct CacheDirective(Option<caching::CacheDirective>);

/// The time of `seconds`.
///
/// # Errors
///
/// A `ValueError` where it is below zero.
fn time(seconds: i64) -> Result<Duration, PhpException> {
    Ok(Duration::from_secs(number::count(seconds, "a time")?))
}

#[php_impl]
impl CacheDirective {
    /// Any cache may keep it, whatever credential the request carried.
    pub fn public() -> Self {
        Self(Some(caching::CacheDirective::Public))
    }

    /// Its one client's own cache may keep it, and none that several share.
    pub fn private() -> Self {
        Self(Some(caching::CacheDirective::Private))
    }

    /// No cache keeps it.
    pub fn no_store() -> Self {
        Self(Some(caching::CacheDirective::NoStore))
    }

    /// A cache that keeps it asks whether it still holds before each use.
    pub fn no_cache() -> Self {
        Self(Some(caching::CacheDirective::NoCache))
    }

    /// It is handed on as it is, not compressed or made smaller.
    pub fn no_transform() -> Self {
        Self(Some(caching::CacheDirective::NoTransform))
    }

    /// Once it is past its time, it is not used without asking.
    pub fn must_revalidate() -> Self {
        Self(Some(caching::CacheDirective::MustRevalidate))
    }

    /// As `mustRevalidate()`, for a cache several share.
    pub fn proxy_revalidate() -> Self {
        Self(Some(caching::CacheDirective::ProxyRevalidate))
    }

    /// Only a cache that understands its status keeps it.
    pub fn must_understand() -> Self {
        Self(Some(caching::CacheDirective::MustUnderstand))
    }

    /// It does not change while it is fresh, so a reload does not ask (RFC
    /// 8246).
    pub fn immutable() -> Self {
        Self(Some(caching::CacheDirective::Immutable))
    }

    /// It is fresh for `seconds`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `seconds` is below zero.
    pub fn max_age(seconds: i64) -> Result<Self, PhpException> {
        time(seconds).map(|time| Self(Some(caching::CacheDirective::MaxAge(time))))
    }

    /// It is fresh for `seconds` in a cache several share.
    ///
    /// # Errors
    ///
    /// As `maxAge()`.
    pub fn shared_max_age(seconds: i64) -> Result<Self, PhpException> {
        time(seconds).map(|time| Self(Some(caching::CacheDirective::SharedMaxAge(time))))
    }

    /// Once it is past its time, it may be used for `seconds` while a cache
    /// asks for another (RFC 5861).
    ///
    /// # Errors
    ///
    /// As `maxAge()`.
    pub fn stale_while_revalidate(seconds: i64) -> Result<Self, PhpException> {
        time(seconds).map(|time| Self(Some(caching::CacheDirective::StaleWhileRevalidate(time))))
    }

    /// Once it is past its time, it may be used for `seconds` where asking
    /// for another fails (RFC 5861).
    ///
    /// # Errors
    ///
    /// As `maxAge()`.
    pub fn stale_if_error(seconds: i64) -> Result<Self, PhpException> {
        time(seconds).map(|time| Self(Some(caching::CacheDirective::StaleIfError(time))))
    }
}

/// A `Cache-Control` of an answer: what it tells each cache on its way,
/// each directive once and none contradicting another. Only the extension
/// makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\CacheControl")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct CacheControl(Option<caching::CacheControl>);

#[php_impl]
impl CacheControl {
    /// The most seconds a directive names, 2^31: a longer time is written
    /// as that.
    const MOST_SECONDS: i64 = 2_147_483_648;

    /// The answer's `directives`, a list of `CacheDirective`s, in their
    /// order.
    ///
    /// # Errors
    ///
    /// A `CacheControlError` where there are none, one is given twice or
    /// two say opposite things, such as `public` and `no-store`; and a
    /// `TypeError` where a member of `directives` is no `CacheDirective`.
    pub fn of(directives: &ZendHashTable) -> Result<Self, PhpException> {
        let directives = directives
            .values()
            .map(|directive| {
                held_by(
                    directive,
                    "each directive is a Lunarlight\\Http\\CacheDirective",
                    |directive: &CacheDirective| directive.0.as_ref(),
                )
            })
            .collect::<Result<Vec<_>, PhpException>>()?;
        caching::CacheControl::new(directives)
            .map(|kept| Self(Some(kept)))
            .map_err(CacheControlError::thrown)
    }

    /// `private, no-store`: the answer is its one client's, and no cache
    /// keeps it.
    pub fn unkept() -> Self {
        Self(Some(caching::CacheControl::unkept()))
    }

    /// The `Cache-Control` whose value is `text`, several lines of it
    /// joined with commas, or `null` where it is not one `of()` makes.
    pub fn read(text: &str) -> Option<Self> {
        caching::CacheControl::read(text).map(|kept| Self(Some(kept)))
    }

    /// Whether it holds the directive `name`, whatever time that names.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    pub fn holds(&self, name: &str) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.holds(name))
    }

    /// The same, kept by no cache that several clients share: `private`
    /// first, and without what is said to such a cache alone.
    ///
    /// # Errors
    ///
    /// As `holds()`.
    pub fn unshared(&self) -> Result<Self, PhpException> {
        Ok(Self(Some(held(self.0.as_ref())?.unshared())))
    }

    /// The header's value.
    ///
    /// # Errors
    ///
    /// As `holds()`.
    pub fn write(&self) -> Result<String, PhpException> {
        Ok(held(self.0.as_ref())?.to_string())
    }
}
