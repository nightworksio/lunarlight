//! `Lunarlight\Http\Base`, the URL a credential may be sent below, and
//! `Plain`, where plain `http` may go; with the readers of a URL's origin,
//! login, host and port that every component that dials or matches a
//! host reads one way.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_http::base;

use super::{AuthorityError, BaseError, held, maybe_text_from, secret_text, text_from};
use crate::refusal::Refusal as _;
use crate::refusal::kinds;
use crate::secret::{Secret, SecretText};
use crate::thrown::made_by_factories;

kinds!(
    /// Where plain `http` may be sent.
    Plain = "Lunarlight\\Http\\Plain", default Refused, into base::Plain, [
        /// Nowhere: only `https`.
        Refused = "Refused": "refused",
        /// To this machine's own loopback address alone: `localhost`,
        /// `127.0.0.1` or `[::1]`.
        Loopback = "Loopback": "loopback",
        /// To any host, as the caller allowed.
        Allowed = "Allowed": "allowed",
    ]
);

/// A URL a credential may be sent below: `https`, or plain `http` where the
/// caller allows it, with a host, and with no login, no fragment, and no
/// query but an endpoint's. It is read byte by byte from the text and kept
/// as written. A token may be written into an endpoint's query by mistake, so
/// a dump shows the URL without its credentials, and the URL and its parts
/// are handed over through methods. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Base")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Base(pub(super) Option<lunarlight_http::Base>);

#[php_impl]
impl Base {
    /// What the secret part of a URL a service led to is named where the
    /// caller has no word of its own for it.
    const LED: &str = base::LED;

    /// `text` as a base, a root other URLs are below, with no query, plain
    /// `http` going where `plain` says.
    ///
    /// # Errors
    ///
    /// A `BaseError` naming its fault, and never the text.
    #[php(sensitive(text), defaults(plain = Plain::Refused))]
    pub fn new(text: &str, plain: Plain) -> Result<Self, PhpException> {
        lunarlight_http::Base::new(text, plain.read())
            .map(|read| Self(Some(read)))
            .map_err(BaseError::thrown)
    }

    /// `text` as an endpoint, which may also have a query.
    ///
    /// # Errors
    ///
    /// As `new()`.
    #[php(sensitive(text), defaults(plain = Plain::Refused))]
    pub fn endpoint(text: &str, plain: Plain) -> Result<Self, PhpException> {
        lunarlight_http::Base::endpoint(text, plain.read())
            .map(|read| Self(Some(read)))
            .map_err(BaseError::thrown)
    }

    /// The origin of any `http` or `https` URL, as a browser compares it:
    /// the scheme and the host in lower case, no login, and the scheme's
    /// own port left out; `null` where it has none.
    #[php(sensitive(url))]
    pub fn origin_of(url: &str) -> Option<String> {
        base::origin_of(url)
    }

    /// Whether `url` carries a login, as any reader of it finds one.
    #[php(sensitive(url))]
    pub fn has_login(url: &str) -> bool {
        base::has_login(url)
    }

    /// `url` with its login left out, as it is where it has none, or `null`
    /// where the login cannot be left out.
    #[php(sensitive(url))]
    pub fn without_login(url: &str) -> Option<String> {
        base::without_login(url)
    }

    /// The GraphQL endpoint beside a REST API at `base`, whose version is
    /// written as the segment `version`: where the version would be.
    #[php(sensitive(base))]
    pub fn graphql_endpoint(base: &str, version: &str) -> String {
        base::graphql_endpoint(base, version)
    }

    /// A URL's authority read as its host, as written, and its port, `null`
    /// where none is written, as a pair.
    ///
    /// # Errors
    ///
    /// An `AuthorityError` of `host` where there is no host or the brackets
    /// of an address are not closed, and of `port` where what follows the
    /// host is no `:` and a port, and memory for the pair.
    #[php(sensitive(authority))]
    pub fn host_and_port(authority: &str) -> Result<ZBox<ZendHashTable>, PhpException> {
        let (host, port) = base::host_and_port(authority).map_err(AuthorityError::thrown)?;
        let mut read = ZendHashTable::new();
        read.push(host)?;
        read.push(port.map(i64::from))?;
        Ok(read)
    }

    /// A URL a service led to, its origin shown and the rest a secret named
    /// `name`, or the whole a secret where it has no origin: a link a
    /// service hands over is often signed.
    #[php(sensitive(url), defaults(name = base::LED))]
    pub fn led(url: &str, name: &str) -> SecretText {
        secret_text(base::led(url, name))
    }

    /// A URL written from the secret `source`, shown by its origin as
    /// `led()` shows one, and bound to the hosts `source` is bound to: a
    /// webhook's address kept as one secret is shown by its origin and
    /// still goes nowhere else.
    #[php(sensitive(url), defaults(name = base::LED))]
    pub fn led_from(source: &Secret, url: &str, name: &str) -> SecretText {
        // The source is asked for its hosts alone, so what stands in for
        // it holds its name and its binding and none of its value.
        let bound: lunarlight_secret::Secret<String> = source.0.derived(String::new());
        secret_text(base::led_from(&bound, url, name))
    }

    /// The URL, as it was written.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    pub fn url(&self) -> Result<String, PhpException> {
        text_from(self.0.as_ref(), lunarlight_http::Base::as_str)
    }

    /// Its path, as it was written: empty where it has none.
    ///
    /// # Errors
    ///
    /// As `url()`.
    pub fn path(&self) -> Result<String, PhpException> {
        text_from(self.0.as_ref(), lunarlight_http::Base::path)
    }

    /// Its query, as it was written, or `null`.
    ///
    /// # Errors
    ///
    /// As `url()`.
    pub fn query(&self) -> Result<Option<String>, PhpException> {
        maybe_text_from(self.0.as_ref(), lunarlight_http::Base::query)
    }

    /// Its origin, as `originOf()` writes it.
    ///
    /// # Errors
    ///
    /// As `url()`.
    #[php(getter)]
    pub fn get_origin(&self) -> Result<String, PhpException> {
        Ok(held(self.0.as_ref())?.origin())
    }

    /// Whether it is plain `http`.
    ///
    /// # Errors
    ///
    /// As `url()`.
    pub fn is_plain(&self) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.is_plain())
    }

    /// Whether it is an origin alone: a path of at most `/`, and no query.
    ///
    /// # Errors
    ///
    /// As `url()`.
    pub fn is_origin(&self) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.is_origin())
    }

    /// Whether `url` is below it, where its credential may go: of the same
    /// origin, with no login, and a path that is its own and then a `/` and
    /// more, compared as it is written, so one a client would send
    /// otherwise is below none.
    ///
    /// # Errors
    ///
    /// As `url()`.
    #[php(sensitive(url))]
    pub fn holds(&self, url: &str) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.holds(url))
    }

    /// What a dump shows of it: its URL without its credentials.
    ///
    /// # Errors
    ///
    /// As `url()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let base = held(self.0.as_ref())?;
        let url = lunarlight_secret::SecretText::plain(base.as_str()).without_credentials();
        let mut shown = ZendHashTable::new();
        shown.insert("url", url)?;
        Ok(shown)
    }
}
