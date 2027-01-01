//! `Lunarlight\Socket\Dial`: where a connection goes, and how it is
//! secured as it opens.

use std::net::IpAddr;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ClassRef, ZendHashTable};

use super::NotADial;
use crate::failure;
use crate::http::held;
use crate::ip::Address;
use crate::refusal::Refusal;
use crate::secret::{Misdirected, Secret};
use crate::thrown::made_by_factories;

/// Where a connection goes, and how it is secured as it opens: with TLS
/// from its first byte, as SMTP's port 465 is, or plain, as port 587 is
/// before `STARTTLS`. Either way the certificate is checked for the host
/// named here, and a plain connection writes no secret until it is secured
/// unless the dial allows cleartext. It is a value: nothing here connects.
#[php_class]
#[php(name = "Lunarlight\\Socket\\Dial")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Dial(Option<lunarlight_socket::Dial>);

#[php_impl]
impl Dial {
    /// A connection to `host` on `port`, secured with TLS from its first
    /// byte. `host` is a host name as DNS writes it, or an address written
    /// as one is: four decimal numbers, or IPv6 text with or without its
    /// brackets; `127.1` is neither.
    ///
    /// # Errors
    ///
    /// A `NotADial` where `host` is neither or `port` is 0, and a
    /// `ValueError` where `port` is not from 0 to 65535.
    pub fn tls(host: &str, port: i64) -> Result<Self, PhpException> {
        let dialed = lunarlight_socket::Dial::tls(host, port_of(port)?);
        Ok(Self(Some(dialed.map_err(NotADial::thrown)?)))
    }

    /// A connection to `host` on `port` that opens plain, and may be turned
    /// to TLS in place by its protocol, or never is. `host` is read as
    /// `tls()` reads it.
    ///
    /// # Errors
    ///
    /// As `tls()`.
    pub fn plain(host: &str, port: i64) -> Result<Self, PhpException> {
        let dialed = lunarlight_socket::Dial::plain(host, port_of(port)?);
        Ok(Self(Some(dialed.map_err(NotADial::thrown)?)))
    }

    /// The same dial, which may write a secret over the connection before
    /// it is secured, for a network nobody else is on.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    pub fn cleartext_allowed(&self) -> Result<Self, PhpException> {
        let dial = self.at()?.clone();
        Ok(Self(Some(dial.cleartext_allowed())))
    }

    /// The same dial, whose protocol writes `secret` once it is open, after
    /// any it writes already. It keeps the secret's name and the hosts it is
    /// bound to, and never its value; one bound to none changes nothing.
    ///
    /// # Errors
    ///
    /// As `cleartextAllowed()`.
    pub fn writing(&self, secret: &Secret) -> Result<Self, PhpException> {
        let dial = self.at()?.clone();
        Ok(Self(Some(dial.writing(&secret.0))))
    }

    /// The first secret it is `writing()` that may not go where it leads, and
    /// the host, or `null` where each may. A connection that opens plain
    /// writes its secrets once it is secured, unless the dial allows
    /// cleartext: then only a binding that takes plain `http` lets them go.
    /// A protocol that writes one before TLS starts, over a dial that does not
    /// say so, is not caught here: refusing every plain dial would refuse
    /// `STARTTLS` with it.
    ///
    /// # Errors
    ///
    /// As `cleartextAllowed()`.
    pub fn misdirects(&self) -> Result<Option<Misdirected>, PhpException> {
        Ok(self.at()?.misdirects().map(Misdirected::of))
    }

    /// The host, as a name is written or as an address is: IPv6 without
    /// its brackets.
    ///
    /// # Errors
    ///
    /// As `cleartextAllowed()`.
    #[php(getter)]
    pub fn get_host(&self) -> Result<String, PhpException> {
        Ok(self.at()?.host().to_owned())
    }

    /// The address the host is written as, or `null` where it is a name.
    ///
    /// # Errors
    ///
    /// As `cleartextAllowed()`.
    #[php(getter)]
    pub fn get_address(&self) -> Result<Option<Address>, PhpException> {
        Ok(self.at()?.address().map(Address))
    }

    /// The addresses the connection is held to, as a policy judged them,
    /// or `null` where it is held to none.
    ///
    /// # Errors
    ///
    /// As `cleartextAllowed()`.
    #[php(getter)]
    pub fn get_addresses(&self) -> Result<Option<Vec<Address>>, PhpException> {
        let addresses = self.at()?.addresses.as_ref();
        Ok(addresses.map(|held| held.iter().copied().map(Address).collect()))
    }

    /// The port, never 0.
    ///
    /// # Errors
    ///
    /// As `cleartextAllowed()`.
    #[php(getter)]
    pub fn get_port(&self) -> Result<i64, PhpException> {
        Ok(i64::from(self.at()?.port()))
    }

    /// Whether the connection is secured with TLS from its first byte.
    ///
    /// # Errors
    ///
    /// As `cleartextAllowed()`.
    #[php(getter)]
    pub fn get_opens_secured(&self) -> Result<bool, PhpException> {
        Ok(self.at()?.opens_secured())
    }

    /// Whether a secret may be written over it before it is secured.
    ///
    /// # Errors
    ///
    /// As `cleartextAllowed()`.
    #[php(getter)]
    pub fn get_allows_cleartext(&self) -> Result<bool, PhpException> {
        Ok(self.at()?.allows_cleartext())
    }

    /// Why `secret` may not be written to this connection, or `null` where
    /// it may: a secret bound to hosts goes to the dial's host where it is
    /// one of them, and only once the connection is `secured`, unless its
    /// binding takes a plain one. A protocol asks before it writes a
    /// secret, and says whether TLS is on by then; whether the dial allows
    /// cleartext changes nothing here.
    ///
    /// # Errors
    ///
    /// As `cleartextAllowed()`.
    pub fn misdirected(
        &self,
        secret: &Secret,
        secured: bool,
    ) -> Result<Option<Misdirected>, PhpException> {
        let refused = self.at()?.misdirected(&secret.0, secured);
        Ok(refused.map(Misdirected::of))
    }

    /// The same dial, held to `addresses`, a list of `Address`: the only
    /// ones the connection may be made to, which a policy judges in place
    /// of looking the host up.
    ///
    /// # Errors
    ///
    /// As `cleartextAllowed()`, and a `TypeError` where an entry is no
    /// address.
    pub fn held_to(&self, addresses: &ZendHashTable) -> Result<Self, PhpException> {
        let mut dial = self.at()?.clone();
        dial.addresses = Some(listed(addresses)?);
        Ok(Self(Some(dial)))
    }

    /// Where it goes, as an error names it: the host and the port, an IPv6
    /// address in brackets.
    ///
    /// # Errors
    ///
    /// As `cleartextAllowed()`.
    pub fn place(&self) -> Result<String, PhpException> {
        Ok(self.at()?.place().redacted())
    }
}

/// `port` as a port.
///
/// # Errors
///
/// A `ValueError` where it is not from 0 to 65535.
fn port_of(port: i64) -> Result<u16, PhpException> {
    let port = u16::try_from(port).ok();
    port.ok_or("a port is a whole number from 0 to 65535")
        .map_err(failure::value_error)
}

/// The addresses `addresses`, a list of `Address`, holds.
///
/// # Errors
///
/// A `TypeError` where an entry is no address.
pub(crate) fn listed(addresses: &ZendHashTable) -> Result<Vec<IpAddr>, PhpException> {
    let listed = addresses.values().map(|address| {
        let address = address.extract::<ClassRef<Address>>();
        address
            .map(|address| address.0)
            .ok_or_else(|| failure::type_error("each is a Lunarlight\\Ip\\Address"))
    });
    listed.collect()
}

impl Dial {
    /// `dial`, as PHP holds it.
    #[cfg(feature = "egress")]
    pub(crate) const fn of(dial: lunarlight_socket::Dial) -> Self {
        Self(Some(dial))
    }

    /// The crate's value it holds.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor.
    pub(crate) fn at(&self) -> Result<&lunarlight_socket::Dial, PhpException> {
        held(self.0.as_ref())
    }
}
