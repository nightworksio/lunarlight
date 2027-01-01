//! The client a request came from, as the proxies a server trusts name it
//! in `Forwarded` or `X-Forwarded-For`, read from the right and believed
//! no further than they are trusted; and a message's headers without those
//! of one connection, which a proxy drops.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_http::proxy;

use super::{Headers, held, maybe_text_from};
use crate::failure;
use crate::ip::{Address, Range};
use crate::refusal::kinds;
use crate::thrown::made_by_factories;

kinds!(
    /// The header a caller's proxies name each client in.
    Forwarding = "Lunarlight\\Http\\Forwarding", default Forwarded, into proxy::Forwarding, [
        /// `Forwarded` (RFC 7239), whose elements name each client by its
        /// `for`, with the scheme and the host it asked for.
        Forwarded = "Forwarded": "Forwarded",
        /// `X-Forwarded-For`, a list of addresses, each with or without a
        /// port.
        XForwardedFor = "XForwardedFor": "X-Forwarded-For",
    ]
);

/// The readers of what a proxy in front of a server says.
#[php_class]
#[php(name = "Lunarlight\\Http\\Proxy")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Proxy;

#[php_impl]
impl Proxy {
    /// The client of a request that connected from `peer` with `headers`,
    /// as the proxies whose addresses are in `trusted`, a list of `Range`s,
    /// tell it in the header `forwarding` names. Where `peer` is no proxy
    /// the caller trusts, it is the client; otherwise the list is read from
    /// the right, and the first address no trusted proxy is at is the
    /// client. Where an entry cannot be read, the walk stops at the last
    /// address it read.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a member of `trusted` is no `Range`.
    pub fn client(
        peer: &Address,
        headers: &Headers,
        forwarding: Forwarding,
        trusted: &ZendHashTable,
    ) -> Result<Client, PhpException> {
        let trusted = trusted
            .values()
            .map(|range| {
                range
                    .extract::<ClassRef<Range>>()
                    .map(|range| range.0)
                    .ok_or_else(|| {
                        failure::type_error("each trusted proxy is a Lunarlight\\Ip\\Range")
                    })
            })
            .collect::<Result<Vec<_>, PhpException>>()?;
        Ok(Client(Some(proxy::client(
            peer.0,
            &headers.0,
            forwarding.read(),
            &trusted,
        ))))
    }

    /// `headers` without those of one connection: each hop-by-hop header,
    /// and each that `Connection` lists, whatever the case of its name, but
    /// those the server behind a proxy decides by (`Authorization`,
    /// `Cookie`, `Host`, `Forwarded`, the `X-Forwarded-` headers,
    /// `X-Real-IP` and the `Content-` headers of the body), which no
    /// `Connection` strips.
    pub fn end_to_end(headers: &Headers) -> Headers {
        Headers(proxy::end_to_end(&headers.0))
    }
}

/// The client a request came from, as far as the proxies a caller trusts
/// tell it. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Client")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Client(Option<proxy::Client>);

#[php_impl]
impl Client {
    /// The client's address, an IPv4-mapped one as the IPv4 address it
    /// maps.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_address(&self) -> Result<Address, PhpException> {
        Ok(Address(held(self.0.as_ref())?.address()))
    }

    /// The scheme the client asked with, in lower case, where the proxy
    /// that names it said so in a `Forwarded` element, or `null`.
    ///
    /// # Errors
    ///
    /// As `address`.
    #[php(getter)]
    pub fn get_proto(&self) -> Result<Option<String>, PhpException> {
        maybe_text_from(self.0.as_ref(), proxy::Client::proto)
    }

    /// The `Host` the client asked for, as the proxy that names it wrote it
    /// in a `Forwarded` element, or `null`.
    ///
    /// # Errors
    ///
    /// As `address`.
    #[php(getter)]
    pub fn get_host(&self) -> Result<Option<String>, PhpException> {
        maybe_text_from(self.0.as_ref(), proxy::Client::host)
    }
}
