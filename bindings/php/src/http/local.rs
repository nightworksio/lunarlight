//! `Lunarlight\Http\Listening`: a guard for an API that listens on this
//! machine, which holds a request's `Host` and `Origin` to the names it
//! answers to at its port, so a page that rebinds a name to it is refused.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::refusal::Refusal as _;
use super::{Headers, HostName, NotHere, held};
use crate::number;
use crate::thrown::made_by_factories;

/// Where a local API listens: its port, whether it is served over TLS,
/// whether it is offered past this machine, the names it answers to
/// besides loopback's, and how strictly it reads an address and its port.
/// Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Listening")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Listening(Option<lunarlight_http::Listening>);

#[php_impl]
impl Listening {
    /// Listening on this machine and nowhere else, at `port`, over plain
    /// HTTP.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `port` is no port.
    pub fn here(port: i64) -> Result<Self, PhpException> {
        Ok(Self(Some(lunarlight_http::Listening::here(number::count(
            port, "a port",
        )?))))
    }

    /// The same, served over TLS, so that a `Host` naming no port names
    /// 443.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    pub fn encrypted(&self) -> Result<Self, PhpException> {
        Ok(Self(Some(held(self.0.as_ref())?.clone().encrypted())))
    }

    /// The same, offered past this machine, so that a host written as an
    /// address answers too.
    ///
    /// # Errors
    ///
    /// As `encrypted()`.
    pub fn beyond(&self) -> Result<Self, PhpException> {
        Ok(Self(Some(held(self.0.as_ref())?.clone().beyond())))
    }

    /// The same, answering to `127.0.0.1` and `[::1]` alone of the loopback
    /// addresses, as they are written, and with its port alone.
    ///
    /// # Errors
    ///
    /// As `encrypted()`.
    pub fn strictly(&self) -> Result<Self, PhpException> {
        Ok(Self(Some(held(self.0.as_ref())?.clone().strictly())))
    }

    /// The same, answering to `name` too, compared without regard to case
    /// or the dot of the root.
    ///
    /// # Errors
    ///
    /// As `encrypted()`.
    pub fn named(&self, name: &HostName) -> Result<Self, PhpException> {
        let name = held(name.0.as_ref())?.clone();
        Ok(Self(Some(held(self.0.as_ref())?.clone().named(name))))
    }

    /// The port it listens on.
    ///
    /// # Errors
    ///
    /// As `encrypted()`.
    #[php(getter)]
    pub fn get_port(&self) -> Result<i64, PhpException> {
        Ok(i64::from(held(self.0.as_ref())?.port()))
    }

    /// Whether a request to `url` is to this machine itself, by the host it
    /// is written with: `localhost` or a name under it, or a loopback
    /// address, whatever its port.
    #[php(sensitive(url))]
    pub fn stays_here(url: &str) -> bool {
        lunarlight_http::local::stays_here(url)
    }

    /// That a request with `headers` came to where this listens: one
    /// `Host`, naming a name it answers to at its port, and at most one
    /// `Origin`, `http` or `https` and nothing but the scheme and the
    /// authority, naming the same. A request with no `Origin` is refused
    /// where its `Sec-Fetch-Site` says `cross-site`.
    ///
    /// # Errors
    ///
    /// A `NotHere` of `host` or `origin` where it did not, and as
    /// `encrypted()`.
    pub fn admits(&self, headers: &Headers) -> Result<(), PhpException> {
        held(self.0.as_ref())?
            .admits(&headers.0)
            .map_err(NotHere::thrown)
    }

    /// That the one `Host` of `headers` names a name this answers to at
    /// its port, whatever the `Origin` says.
    ///
    /// # Errors
    ///
    /// A `NotHere` of `host` where it does not, and as `encrypted()`.
    pub fn admits_host(&self, headers: &Headers) -> Result<(), PhpException> {
        held(self.0.as_ref())?
            .admits_host(&headers.0)
            .map_err(NotHere::thrown)
    }

    /// That the `Origin` of `headers`, where it has one, names an origin
    /// this listens at, whatever the `Host` says, and that a request with
    /// none has no `Sec-Fetch-Site` that says `cross-site`, which a
    /// browser sends for a navigation or an image of a page of another
    /// site. A request with neither is let through.
    ///
    /// # Errors
    ///
    /// A `NotHere` of `origin` where it does not, and as `encrypted()`.
    pub fn admits_origin(&self, headers: &Headers) -> Result<(), PhpException> {
        held(self.0.as_ref())?
            .admits_origin(&headers.0)
            .map_err(NotHere::thrown)
    }
}
