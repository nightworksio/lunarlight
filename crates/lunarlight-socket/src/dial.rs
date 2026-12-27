//! Where a connection goes, and how it is secured as it opens.

use std::fmt;
use std::net::{IpAddr, Ipv6Addr};

use lunarlight_http::base::bracketed;
use lunarlight_http::{HostName, HostNameError};
use lunarlight_secret::{Carried, Misdirected, Secret, SecretText};
use zeroize::Zeroize;

/// The host of a dial: a name a resolver is asked for, or an address.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Host {
    Name(HostName),
    Address(IpAddr),
}

/// Where a connection goes, and how it is secured as it opens.
///
/// A connection is secured with TLS from its first byte, as SMTP's port 465
/// is, or opens plain, as port 587 does before `STARTTLS`, and is turned to
/// TLS in place where its protocol says so. Either way the certificate is
/// checked for the host named here.
///
/// A plain connection writes no secret until it is secured: a password sent
/// before `STARTTLS` is read by whoever sits on the path, and one who strips
/// the server's offer of TLS can see to it that it never is. A dial that
/// knows it is for a network nobody else is on says so with
/// [`cleartext_allowed`](Self::cleartext_allowed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dial {
    host: Host,
    written: String,
    port: u16,
    tls: bool,
    cleartext: bool,
    /// The bound secrets its protocol writes once it is open, by their names
    /// and their hosts alone.
    writes: Vec<Carried>,
    /// The addresses its host was checked against, and the only ones the
    /// connection may be made to.
    ///
    /// Written by `lunarlight-egress` once the host has passed its policy,
    /// and kept by every adapter: it looks no name up again, and connects to
    /// one of these or to nothing. TLS still checks the certificate for the
    /// host's name.
    pub addresses: Option<Vec<IpAddr>>,
}

impl Dial {
    /// A connection to `host` on `port`, secured with TLS from its first
    /// byte.
    ///
    /// `host` is a host name as DNS writes it, as `lunarlight_http`'s
    /// [`HostName`] reads one, or an address written as one is: four
    /// decimal numbers, or IPv6 text with or without its brackets.
    ///
    /// # Errors
    ///
    /// Where `host` is neither, or `port` is 0, as [`NotADial`] says.
    pub fn tls(host: &str, port: u16) -> Result<Self, NotADial> {
        Self::new(host, port, true)
    }

    /// A connection to `host` on `port` that opens plain, and may be turned
    /// to TLS in place by its protocol, or never is. `host` is read as
    /// [`tls`](Self::tls) reads it.
    ///
    /// # Errors
    ///
    /// Where `host` is neither a name nor an address, or `port` is 0, as
    /// [`NotADial`] says.
    pub fn plain(host: &str, port: u16) -> Result<Self, NotADial> {
        Self::new(host, port, false)
    }

    fn new(host: &str, port: u16, tls: bool) -> Result<Self, NotADial> {
        if port == 0 {
            return Err(NotADial::Port);
        }
        let host = read(host)?;
        let written = match &host {
            Host::Name(name) => name.as_str().to_owned(),
            Host::Address(address) => address.to_string(),
        };
        Ok(Self {
            host,
            written,
            port,
            tls,
            cleartext: false,
            writes: Vec::new(),
            addresses: None,
        })
    }

    /// The same dial, which may write a secret before it is secured.
    ///
    /// For a network nobody else is on, such as a mail server on this
    /// machine. Anywhere else a secret written plain is a secret given to
    /// whoever is on the path.
    #[must_use]
    pub fn cleartext_allowed(self) -> Self {
        Self {
            cleartext: true,
            ..self
        }
    }

    /// The same dial, whose protocol writes `secret` once it is open, after
    /// any it writes already.
    ///
    /// The dial keeps the secret's name and the hosts it is bound to, and
    /// never its value, so that whoever judges the dial refuses it where the
    /// secret may not go, before a name is looked up or a connection made. A
    /// secret bound to no hosts may be written anywhere, and changes nothing.
    #[must_use]
    pub fn writing<T: Zeroize>(mut self, secret: &Secret<T>) -> Self {
        self.writes.extend(secret.carried());
        self
    }

    /// The first bound secret the dial is [`writing`](Self::writing) that may
    /// not go where it leads, and the host, or nothing where each may.
    ///
    /// A connection that opens plain writes no secret until it is secured,
    /// so its secrets are judged as sent over TLS, unless the dial [allows
    /// cleartext](Self::cleartext_allowed): then they are judged as sent in
    /// the clear, which only a binding that takes plain `http` lets them be.
    ///
    /// A protocol that writes one before TLS starts, over a dial that does
    /// not say so, is not caught here: refusing every plain dial would refuse
    /// `STARTTLS` with it. Every stream of the kit's own refuses that write.
    #[must_use]
    pub fn misdirects(&self) -> Option<Misdirected> {
        let secured = self.tls || !self.cleartext;
        self.writes
            .iter()
            .find_map(|carried| carried.misdirected(Some(self.host()), secured))
    }

    /// The host, as a name is written or as an address is: IPv6 without its
    /// brackets.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.written
    }

    /// The address the host is written as, where it is one.
    #[must_use]
    pub const fn address(&self) -> Option<IpAddr> {
        match self.host {
            Host::Address(address) => Some(address),
            Host::Name(_) => None,
        }
    }

    /// The port, never 0.
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }

    /// Whether the connection is secured with TLS from its first byte.
    #[must_use]
    pub const fn opens_secured(&self) -> bool {
        self.tls
    }

    /// Whether a secret may be written over it before it is secured.
    #[must_use]
    pub const fn allows_cleartext(&self) -> bool {
        self.cleartext
    }

    /// Why `secret` may not be written to this connection, or nothing
    /// where it may: a secret bound to hosts goes to the dial's host where
    /// it is one of them, and only once the connection is `secured`, unless
    /// its binding takes a plain one.
    ///
    /// A protocol writes a secret after the dial opens, such as a password
    /// once `STARTTLS` is done. One that knows its secrets before it dials
    /// says so with [`writing`](Self::writing), and the dial is judged for
    /// them. One that learns of a secret later asks this before it writes
    /// it, and says whether TLS is on by then. It is `lunarlight_secret`'s one judgement, asked of the dial's host, so
    /// a connection and a request are held to a binding alike. Whether the
    /// dial [allows cleartext](Self::cleartext_allowed) changes nothing
    /// here: where a bound secret may go is its binding's to say.
    #[must_use]
    pub fn misdirected<T: Zeroize>(
        &self,
        secret: &Secret<T>,
        secured: bool,
    ) -> Option<Misdirected> {
        secret.misdirected(Some(self.host()), secured)
    }

    /// Where it goes, as an error names it: the host and the port, an IPv6
    /// address in brackets.
    #[must_use]
    pub fn place(&self) -> SecretText {
        let place = match self.host {
            Host::Address(IpAddr::V6(address)) => format!("[{address}]:{}", self.port),
            Host::Address(IpAddr::V4(_)) | Host::Name(_) => {
                format!("{}:{}", self.written, self.port)
            }
        };
        SecretText::plain(place)
    }
}

/// `text` as a host: an address written as one is, or else a host name.
///
/// An address is read strictly, so `127.1` and `0x7f000001`, which some
/// readers take for an address, are neither an address here nor a name:
/// the name's grammar refuses a last label that is a number.
fn read(text: &str) -> Result<Host, NotADial> {
    match bracketed(text).map(str::parse::<Ipv6Addr>) {
        Some(Ok(address)) => return Ok(Host::Address(IpAddr::V6(address))),
        Some(Err(_)) => return HostName::new(text).map(Host::Name).map_err(NotADial::Host),
        None => {}
    }
    match text.parse::<IpAddr>() {
        Ok(address) => Ok(Host::Address(address)),
        Err(_) => HostName::new(text).map(Host::Name).map_err(NotADial::Host),
    }
}

/// What a dial was given that no connection can be made to.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum NotADial {
    /// The host is neither an address written as one is nor a host name, as
    /// the host name's own error says.
    Host(HostNameError),
    /// Port 0, which a listener is given to choose one by itself, and which
    /// nothing listens on.
    Port,
}

impl NotADial {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Host(_) => "host",
            Self::Port => "port",
        }
    }
}

impl fmt::Display for NotADial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Host(why) => write!(f, "the host is neither an address nor a host name: {why}"),
            Self::Port => f.write_str("port 0 is no port a connection is made to"),
        }
    }
}

impl std::error::Error for NotADial {}

#[cfg(test)]
mod tests;
