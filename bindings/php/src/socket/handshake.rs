//! `Lunarlight\Socket\Handshake` and `Place`: how a WebSocket is opened,
//! and where its URL leads, read once for every reader.
//!
//! A handshake's URL may carry a ticket to connect with and its headers'
//! values a token, so each is held as the crate holds it, a `SecretText`,
//! and a dump shows the URL withheld and the headers by their names.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};

use super::NotASocket;
use crate::http::headed::Headed;
use crate::http::refusal::Refusal;
use crate::http::{Headers, changed, headed, held, secret_text, text_of, url_of};
use crate::number::{limit, whole};
use crate::secret::{Misdirected, SecretText};
use crate::thrown::made_by_factories;

/// How a WebSocket is opened: where, with which headers and sub-protocols,
/// and how long a message it reads. Each step answers a new handshake.
///
/// A socket to a `ws:` URL is never secured, so it sends no secret in its
/// handshake unless the handshake allows cleartext. A secret bound to hosts
/// is sent to no other, whatever the handshake allows.
#[php_class]
#[php(name = "Lunarlight\\Socket\\Handshake")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default)]
pub struct Handshake(pub(crate) Option<lunarlight_socket::Handshake>);

#[php_impl]
impl Handshake {
    /// The most bytes of one message read where nothing says otherwise,
    /// 16 MiB: larger than any message a chat service's gateway sends.
    const MESSAGE: i64 = 16 << 20;

    /// A handshake to `url`, a text, a `Secret` or a `SecretText`, with no
    /// headers or sub-protocols, reading messages of up to `MESSAGE` bytes.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `url` is none of those.
    #[php(sensitive(url))]
    pub fn __construct(url: &Zval) -> Result<Self, PhpException> {
        Ok(Self(Some(lunarlight_socket::Handshake::new(url_of(url)?))))
    }

    /// The same handshake, which also sends the header `name` with
    /// `value`, a text held as a secret but where the header is known to
    /// carry none, a `Secret` or a `SecretText`. One that cannot be written
    /// as one header is held all the same, and `unsendable()` says why it
    /// is not sent.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `value` is none of those.
    #[php(sensitive(value))]
    pub fn header(&self, name: &str, value: &Zval) -> Result<Self, PhpException> {
        headed(self.0.as_ref(), name, value).map(Self)
    }

    /// The same handshake, which also offers the sub-protocol `name`, after
    /// any it offers already.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    pub fn protocol(&self, name: String) -> Result<Self, PhpException> {
        self.changed(|handshake| handshake.protocol(name))
    }

    /// The same handshake, reading no message longer than `most` bytes; a
    /// longer one closes the socket with `1009`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `most` is below 0, and as `protocol()`.
    pub fn at_most(&self, most: i64) -> Result<Self, PhpException> {
        let most = limit(most)?;
        self.changed(|handshake| handshake.at_most(most))
    }

    /// The same handshake, which may send a secret over a socket that is
    /// not secured, for a network nobody else is on.
    ///
    /// # Errors
    ///
    /// As `protocol()`.
    pub fn cleartext_allowed(&self) -> Result<Self, PhpException> {
        self.changed(lunarlight_socket::Handshake::cleartext_allowed)
    }

    /// Its URL.
    ///
    /// # Errors
    ///
    /// As `protocol()`.
    pub fn url(&self) -> Result<SecretText, PhpException> {
        Ok(secret_text(self.held()?.url.clone()))
    }

    /// The headers it sends beside the protocol's own, in order.
    ///
    /// # Errors
    ///
    /// As `protocol()`.
    pub fn headers(&self) -> Result<Headers, PhpException> {
        Ok(Headers(self.held()?.headers.clone()))
    }

    /// The sub-protocols it offers, in the order they are preferred.
    ///
    /// # Errors
    ///
    /// As `protocol()`.
    #[php(getter)]
    pub fn get_protocols(&self) -> Result<Vec<String>, PhpException> {
        Ok(self.held()?.protocols.clone())
    }

    /// The most bytes of one message it reads.
    ///
    /// # Errors
    ///
    /// As `protocol()`.
    #[php(getter)]
    pub fn get_most(&self) -> Result<i64, PhpException> {
        Ok(whole(self.held()?.most))
    }

    /// Whether it may send a secret before the socket is secured.
    ///
    /// # Errors
    ///
    /// As `protocol()`.
    #[php(getter)]
    pub fn get_cleartext(&self) -> Result<bool, PhpException> {
        Ok(self.held()?.cleartext)
    }

    /// Where its URL leads, read as every reader reads it.
    ///
    /// # Errors
    ///
    /// A `NotASocket` where no socket is opened to the URL, and as
    /// `protocol()`.
    pub fn place(&self) -> Result<Place, PhpException> {
        let place = self.held()?.place().map_err(NotASocket::thrown)?;
        Ok(Place(Some(place)))
    }

    /// The `http:` or `https:` URL the socket shares a host and a port
    /// with, its secrets where they were.
    ///
    /// # Errors
    ///
    /// As `place()`.
    pub fn web(&self) -> Result<SecretText, PhpException> {
        let web = self.held()?.web().map_err(NotASocket::thrown)?;
        Ok(secret_text(web))
    }

    /// The same handshake, to the socket URL the web URL `web` spells, as
    /// a policy that judged the web URL hands it back.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `web` is no text, `Secret` or `SecretText`, and
    /// as `place()`.
    #[php(sensitive(web))]
    pub fn at_web(&self, web: &Zval) -> Result<Self, PhpException> {
        let web = url_of(web)?;
        let handshake = self.held()?.clone().at_web(&web);
        Ok(Self(Some(handshake.map_err(NotASocket::thrown)?)))
    }

    /// Whether the socket is secured: whether its URL is a `wss:` one.
    ///
    /// # Errors
    ///
    /// As `protocol()`.
    pub fn secured(&self) -> Result<bool, PhpException> {
        Ok(self.held()?.secured())
    }

    /// Whether its URL or a header's value holds a secret.
    ///
    /// # Errors
    ///
    /// As `protocol()`.
    pub fn holds_secret(&self) -> Result<bool, PhpException> {
        Ok(self.held()?.holds_secret())
    }

    /// Whether it would send a secret over a socket that is not secured,
    /// which it does not unless it allows cleartext.
    ///
    /// # Errors
    ///
    /// As `protocol()`.
    pub fn exposes_secret(&self) -> Result<bool, PhpException> {
        Ok(self.held()?.exposes_secret())
    }

    /// The bound secret it would take where it may not go, in its URL or in
    /// a header's value, and the host, or `null` where each may go to the
    /// host its URL names. A `wss:` socket is judged as an `https:` request
    /// is and a `ws:` one as plain `http`, whatever the handshake allows.
    ///
    /// # Errors
    ///
    /// As `protocol()`.
    pub fn misdirected(&self) -> Result<Option<Misdirected>, PhpException> {
        Ok(self.held()?.misdirected().map(Misdirected::of))
    }

    /// Why it cannot be sent, or `null` where it can: a sub-protocol or a
    /// header's name that is no token, a header's value that is no
    /// field-value, a header the protocol writes itself, a secret bound to
    /// other hosts than its URL's, or a secret over a socket that is not
    /// secured. Every socket asks before it opens anything.
    ///
    /// # Errors
    ///
    /// As `protocol()`.
    pub fn unsendable(&self) -> Result<Option<String>, PhpException> {
        Ok(self.held()?.unsendable())
    }

    /// Why a server's answer that chose the sub-protocols `chosen` is
    /// refused, or `null` where it is taken: it chose one of those offered,
    /// or none where none was offered.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a member of `chosen` is no text, and as
    /// `protocol()`.
    pub fn unchosen(&self, chosen: &ZendHashTable) -> Result<Option<&'static str>, PhpException> {
        let chosen = chosen
            .values()
            .map(text_of)
            .collect::<Result<Vec<_>, _>>()?;
        let chosen: Vec<&str> = chosen.iter().map(String::as_str).collect();
        Ok(self.held()?.unchosen(&chosen))
    }

    /// What a dump shows: its URL withheld, the names of its headers, its
    /// sub-protocols, a credential in one withheld, its bound and whether it allows cleartext.
    ///
    /// # Errors
    ///
    /// As `protocol()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let handshake = self.held()?;
        let mut shown = ZendHashTable::new();
        shown.insert("url", handshake.url.without_credentials())?;
        let names = handshake.headers.iter().map(|(name, _)| name.clone());
        shown.insert("headers", names.collect::<Vec<_>>())?;
        let protocols = lunarlight_http::withheld::shown_protocols(&handshake.protocols);
        shown.insert("protocols", protocols)?;
        shown.insert("most", whole(handshake.most))?;
        shown.insert("cleartext", handshake.cleartext)?;
        Ok(shown)
    }
}

impl Handshake {
    /// The crate's handshake.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor.
    pub(crate) fn held(&self) -> Result<&lunarlight_socket::Handshake, PhpException> {
        held(self.0.as_ref())
    }

    /// The handshake `change` makes of a copy of this one.
    fn changed(
        &self,
        change: impl FnOnce(lunarlight_socket::Handshake) -> lunarlight_socket::Handshake,
    ) -> Result<Self, PhpException> {
        changed(self.0.as_ref(), change).map(Self)
    }
}

impl Headed for lunarlight_socket::Handshake {
    fn headed(self, name: &str, value: lunarlight_secret::SecretText) -> Self {
        self.header(name, value)
    }
}

/// Where a WebSocket's URL leads: whether it is secured, the host and port
/// a dial takes, the authority the `Host` header writes, and the path and
/// query asked for. The path and query may hold a ticket, so they are
/// behind `target()`, and a dump shows where it leads alone.
#[php_class]
#[php(name = "Lunarlight\\Socket\\Place")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Place(Option<lunarlight_socket::Place>);

#[php_impl]
impl Place {
    /// Whether the socket is secured with TLS from its first byte.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_secured(&self) -> Result<bool, PhpException> {
        Ok(self.at()?.secured())
    }

    /// The host, as a dial takes it: an IPv6 address without its brackets.
    ///
    /// # Errors
    ///
    /// As `secured`.
    #[php(getter)]
    pub fn get_host(&self) -> Result<String, PhpException> {
        Ok(self.at()?.host().to_owned())
    }

    /// The port: the URL's, or 443 for `wss:` and 80 for `ws:`.
    ///
    /// # Errors
    ///
    /// As `secured`.
    #[php(getter)]
    pub fn get_port(&self) -> Result<i64, PhpException> {
        Ok(i64::from(self.at()?.port()))
    }

    /// The host and the port as the URL writes them, which is what the
    /// `Host` header carries.
    ///
    /// # Errors
    ///
    /// As `secured`.
    #[php(getter)]
    pub fn get_authority(&self) -> Result<String, PhpException> {
        Ok(self.at()?.authority().to_owned())
    }

    /// The path and the query asked for, from the `/` that begins them,
    /// without the fragment, which is never sent.
    ///
    /// # Errors
    ///
    /// As `secured`.
    pub fn target(&self) -> Result<String, PhpException> {
        Ok(self.at()?.target().to_owned())
    }

    /// What a dump shows: whether it is secured, its host and its port.
    ///
    /// # Errors
    ///
    /// As `secured`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("secured", self.get_secured()?)?;
        shown.insert("host", self.get_host()?)?;
        shown.insert("port", self.get_port()?)?;
        Ok(shown)
    }
}

impl Place {
    /// The crate's value it holds.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor.
    fn at(&self) -> Result<&lunarlight_socket::Place, PhpException> {
        held(self.0.as_ref())
    }
}
