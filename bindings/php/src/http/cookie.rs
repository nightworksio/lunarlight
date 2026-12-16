//! Cookies (RFC 6265): `SetCookie`, one a service answered with, read as a
//! user agent reads it and written as a server writes it, its `SameSite`,
//! and `Cookies`, a request's `Cookie` header read and written.
//!
//! A cookie is a session, so its value is a `Secret` throughout: a dump
//! shows a cookie's name and attributes and its value's redaction, and
//! the value leaves only through `value()->expose()`.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_http::cookie;

use super::refusal::Refusal as _;
use super::refusal::kinds;
use super::{CookieError, held, listed, pairs_of, secret, secret_text, text_of};
use crate::failure;
use crate::secret::{Secret, SecretText};
use crate::thrown::made_by_factories;
use crate::time;

kinds!(
    /// Where a cookie may be sent from another site, as its `SameSite`
    /// says.
    SameSite = "Lunarlight\\Http\\SameSite", default Strict, [
        /// Only with a request the site itself started.
        Strict = "Strict": "Strict",
        /// With a request the site started, and with a top-level navigation
        /// to it from elsewhere.
        Lax = "Lax": "Lax",
        /// With every request. A browser asks for `Secure` beside it.
        None = "None": "None",
    ]
);

impl SameSite {
    /// The crate's case this one is.
    const fn read(self) -> cookie::SameSite {
        match self {
            Self::Strict => cookie::SameSite::Strict,
            Self::Lax => cookie::SameSite::Lax,
            Self::None => cookie::SameSite::None,
        }
    }

    /// The case the crate's is.
    const fn of_read(read: cookie::SameSite) -> Self {
        match read {
            cookie::SameSite::Strict => Self::Strict,
            cookie::SameSite::Lax => Self::Lax,
            cookie::SameSite::None => Self::None,
        }
    }
}

/// A cookie: its name, its value as a `Secret`, and its attributes. Each
/// attribute is set on a copy, which is refused where it would not read
/// back as it was given.
#[php_class]
#[php(name = "Lunarlight\\Http\\SetCookie")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default)]
pub struct SetCookie(pub(crate) Option<cookie::SetCookie>);

#[php_impl]
impl SetCookie {
    /// The most bytes of a cookie's name and value together.
    const MOST_BYTES: i64 = 4096;

    /// The longest a cookie lives, in seconds: 400 days.
    const MOST_MAX_AGE: i64 = 400 * 24 * 60 * 60;

    /// The cookie `name` of `value`, with no attribute.
    ///
    /// # Errors
    ///
    /// A `CookieError` of `name` where the name is no token, or of `value`
    /// where the value holds a byte a cookie does not, and a `ValueError`
    /// where it is not UTF-8.
    #[php(sensitive(value))]
    pub fn __construct(name: &str, value: &Secret) -> PhpResult<Self> {
        cookie::SetCookie::new(name, value.text()?)
            .map(|made| Self(Some(made)))
            .map_err(CookieError::thrown)
    }

    /// `text`, one `Set-Cookie` value, read as a user agent reads it, or
    /// `null` where it is no cookie.
    #[php(sensitive(text))]
    pub fn parse(text: &str) -> Option<Self> {
        cookie::SetCookie::parse(text).map(|read| Self(Some(read)))
    }

    /// The same cookie, expiring at `at`, a `DateTimeInterface`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `at` is no date, and an `Error` where PHP made
    /// it with no constructor, which it never does.
    pub fn expires(&self, at: &Zval) -> PhpResult<Self> {
        let at = time::given(at)?;
        Ok(Self(Some(self.cookie()?.clone().expires(at))))
    }

    /// The same cookie, living `seconds`, at most 400 days.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `seconds` is below zero, and as `expires()`.
    pub fn max_age(&self, seconds: i64) -> PhpResult<Self> {
        let seconds = u32::try_from(seconds)
            .map_err(|_| failure::value_error("a cookie lives from 0 seconds, at most 400 days"))?;
        Ok(Self(Some(self.cookie()?.clone().max_age(seconds))))
    }

    /// The same cookie, sent to `domain` and every host under it.
    ///
    /// # Errors
    ///
    /// A `CookieError` of `attribute` where it would not read back, and as
    /// `expires()`.
    pub fn domain(&self, domain: &str) -> PhpResult<Self> {
        self.cookie()?
            .clone()
            .domain(domain)
            .map(|made| Self(Some(made)))
            .map_err(CookieError::thrown)
    }

    /// The same cookie, sent below `path` alone.
    ///
    /// # Errors
    ///
    /// As `domain()`.
    pub fn path(&self, path: &str) -> PhpResult<Self> {
        self.cookie()?
            .clone()
            .path(path)
            .map(|made| Self(Some(made)))
            .map_err(CookieError::thrown)
    }

    /// The same cookie, sent over `https` alone.
    ///
    /// # Errors
    ///
    /// As `expires()`.
    pub fn secure(&self) -> PhpResult<Self> {
        Ok(Self(Some(self.cookie()?.clone().secure())))
    }

    /// The same cookie, kept from a page's scripts.
    ///
    /// # Errors
    ///
    /// As `expires()`.
    pub fn http_only(&self) -> PhpResult<Self> {
        Ok(Self(Some(self.cookie()?.clone().http_only())))
    }

    /// The same cookie, sent from another site as `same_site` says.
    ///
    /// # Errors
    ///
    /// As `expires()`.
    pub fn same_site(&self, same_site: SameSite) -> PhpResult<Self> {
        Ok(Self(Some(
            self.cookie()?.clone().same_site(same_site.read()),
        )))
    }

    /// Its name.
    ///
    /// # Errors
    ///
    /// As `expires()`.
    #[php(getter)]
    pub fn get_name(&self) -> PhpResult<String> {
        Ok(self.cookie()?.name().to_owned())
    }

    /// When it expires, as its `Expires` says, or `null`.
    ///
    /// # Errors
    ///
    /// As `expires()`.
    #[php(getter)]
    pub fn get_expires_at(&self) -> PhpResult<Option<Zval>> {
        self.cookie()?.expires_at().map(time::date).transpose()
    }

    /// How long it lives, in seconds, as its `Max-Age` says, or `null`.
    ///
    /// # Errors
    ///
    /// As `expires()`.
    #[php(getter)]
    pub fn get_max_age_seconds(&self) -> PhpResult<Option<i64>> {
        Ok(self.cookie()?.max_age_seconds().map(i64::from))
    }

    /// Its `Domain`, as written, or `null`.
    ///
    /// # Errors
    ///
    /// As `expires()`.
    #[php(getter)]
    pub fn get_domain_named(&self) -> PhpResult<Option<String>> {
        Ok(self.cookie()?.domain_named().map(str::to_owned))
    }

    /// Its `Path`, as written, or `null`.
    ///
    /// # Errors
    ///
    /// As `expires()`.
    #[php(getter)]
    pub fn get_path_named(&self) -> PhpResult<Option<String>> {
        Ok(self.cookie()?.path_named().map(str::to_owned))
    }

    /// Its `SameSite`, or `null`.
    ///
    /// # Errors
    ///
    /// As `expires()`.
    #[php(getter)]
    pub fn get_same_site_named(&self) -> PhpResult<Option<SameSite>> {
        Ok(self.cookie()?.same_site_named().map(SameSite::of_read))
    }

    /// Whether it is `Secure`.
    ///
    /// # Errors
    ///
    /// As `expires()`.
    pub fn is_secure(&self) -> PhpResult<bool> {
        Ok(self.cookie()?.is_secure())
    }

    /// Whether it is `HttpOnly`.
    ///
    /// # Errors
    ///
    /// As `expires()`.
    pub fn is_http_only(&self) -> PhpResult<bool> {
        Ok(self.cookie()?.is_http_only())
    }

    /// Its value.
    ///
    /// # Errors
    ///
    /// As `expires()`.
    pub fn value(&self) -> PhpResult<Zval> {
        Ok(secret(self.cookie()?.value()))
    }

    /// It as a `Set-Cookie` writes it, its value a secret.
    ///
    /// # Errors
    ///
    /// As `expires()`.
    pub fn header(&self) -> PhpResult<SecretText> {
        Ok(secret_text(self.cookie()?.header()))
    }

    /// What a dump shows of it: its `Set-Cookie` with its value redacted.
    ///
    /// # Errors
    ///
    /// As `expires()`, and memory for the array.
    pub fn __debug_info(&self) -> PhpResult<ZBox<ZendHashTable>> {
        let mut shown = ZendHashTable::new();
        shown.insert("cookie", self.cookie()?.header().redacted())?;
        Ok(shown)
    }
}

impl SetCookie {
    /// The cookie it holds.
    fn cookie(&self) -> PhpResult<&cookie::SetCookie> {
        held(self.0.as_ref())
    }
}

/// The `Cookie` header of a request: read into each name and value, and
/// written from them.
#[php_class]
#[php(name = "Lunarlight\\Http\\Cookies")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Cookies;

#[php_impl]
impl Cookies {
    /// The most bytes of a `Cookie` header that is read.
    const MOST_HEADER_BYTES: i64 = 16 << 10;

    /// Each cookie of `header`, a `Cookie` header, as a pair of its name
    /// and its value, in order.
    ///
    /// # Errors
    ///
    /// Memory for the list.
    #[php(sensitive(header))]
    pub fn read(header: &str) -> PhpResult<ZBox<ZendHashTable>> {
        listed(
            cookie::cookies(header)
                .into_iter()
                .map(|(name, value)| (name, secret(&value))),
        )
    }

    /// The `Cookie` header carrying `pairs`, each a name and its value, a
    /// text or a `Secret`, as RFC 6265 writes one: `a=1; b=2`.
    ///
    /// # Errors
    ///
    /// A `CookieError` of `name` or `value` where a name is no token or a
    /// value holds a byte a cookie does not, and a `TypeError` where a
    /// member is no such pair.
    #[php(sensitive(pairs))]
    pub fn header(pairs: &ZendHashTable) -> PhpResult<SecretText> {
        let given = pairs_of(pairs)?
            .into_iter()
            .map(|(name, value)| Ok((text_of(name)?, value_of(value)?)))
            .collect::<PhpResult<Vec<_>>>()?;
        cookie::cookie_header(given.iter().map(|(name, value)| (name.as_str(), value)))
            .map(secret_text)
            .map_err(CookieError::thrown)
    }
}

/// A cookie's value PHP handed over: a `Secret`, or a text held as one.
///
/// # Errors
///
/// A `TypeError` where it is neither, and a `ValueError` where a secret is
/// not UTF-8.
fn value_of(value: &Zval) -> PhpResult<lunarlight_secret::Secret<String>> {
    if let Some(secret) = value.extract::<ClassRef<Secret>>() {
        return secret.text();
    }
    text_of(value).map(lunarlight_secret::Secret::new)
}
