//! A request in the parts a dynamic backend and Fastly's request take, and
//! the name of the backend it goes through.

use std::time::Duration;

use lunarlight_egress::{Policy, as_judged, counted, held_to_addresses};
use lunarlight_http::{HttpError, Request, UnansweredKind};
use lunarlight_url::{Host, Position, Url};

/// The longest name Fastly takes for a backend, in bytes.
pub(crate) const MOST_NAME_BYTES: usize = 255;

/// How long a backend waits, in the milliseconds Fastly counts in: to
/// connect, and for any one part of an answer. The whole of an answer is
/// the client's to time, not the backend's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Limits {
    /// How long a connection may take to open.
    pub(crate) connect_ms: u32,
    /// How long the head of an answer, and each part of its body after the
    /// one before, may take: the policy's longest wait.
    pub(crate) wait_ms: u32,
}

impl Limits {
    /// The limits of `policy`, rounded up to a millisecond, as a wait of
    /// none would go off at once. Fastly takes a limit shorter than 2³²
    /// milliseconds, about 50 days, so a longer one is the longest it does.
    pub(crate) fn of(policy: &Policy) -> Self {
        Self {
            connect_ms: counted(policy.connect.ceil_millis(), u32::MAX),
            wait_ms: counted(policy.longest_wait().ceil_millis(), u32::MAX),
        }
    }

    /// How long a backend may take to open a connection.
    pub(crate) fn connect(self) -> Duration {
        Duration::from_millis(u64::from(self.connect_ms))
    }

    /// How long a backend may wait for the head of an answer, and between
    /// two parts of its body: the policy's idle, or its total where that is
    /// shorter, as no part of an answer may take longer than all of it.
    pub(crate) fn wait(self) -> Duration {
        Duration::from_millis(u64::from(self.wait_ms))
    }
}

/// Where a backend leads, as Fastly tells it of one.
///
/// A backend found under its name is asked for this before it is used: the
/// service's own settings, or another part of the service, may have made
/// one under that name that leads to another origin, sends another `Host`,
/// or checks certificates otherwise. Fastly does not tell how a backend
/// checks a certificate or what it names in the handshake, so a backend is
/// used only where it is dynamic, made by the program and not by the
/// service's settings, and where it leads is where this client would have
/// sent it.
///
/// How long a backend waits is not asked. Fastly's local runtime, Viceroy,
/// does not tell a backend's timeouts, and Fastly's SDK ends the program
/// where a host does not, with no way to ask that fails instead. The limits
/// lead a backend's name and are never cut from it, so one found by the
/// name was made with them, and the client holds an answer to its whole
/// limit whatever the backend waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reach {
    /// Whether the program made it, rather than the service's settings.
    pub(crate) dynamic: bool,
    /// The host it connects to.
    pub(crate) host: String,
    /// The port it connects to.
    pub(crate) port: u16,
    /// Whether it connects over TLS.
    pub(crate) secure: bool,
    /// The `Host` it sends in place of the request's, where it has one, as
    /// the bytes Fastly gives back.
    pub(crate) host_override: Option<Vec<u8>>,
}

/// A request in the parts a backend and Fastly's request take. It holds
/// them with their secrets in them, so it has no `Debug`.
pub(crate) struct Asked {
    /// The URL, without its fragment, which no service is sent, as Fastly's
    /// library takes it.
    pub(crate) url: url::Url,
    /// Whether it is sent over TLS.
    pub(crate) secure: bool,
    /// The host, as the URL spells it: a domain in ASCII, an IPv4 address,
    /// or an IPv6 one in brackets.
    pub(crate) host: String,
    /// Whether the host is a domain, which TLS names to the service.
    pub(crate) domain: bool,
    /// The port, the scheme's own where the URL names none.
    pub(crate) port: u16,
    /// The host and the port as the URL spells them, the `Host` a service
    /// is sent.
    pub(crate) authority: String,
    /// The headers.
    pub(crate) headers: Vec<(String, Vec<u8>)>,
}

impl Asked {
    /// `request` in its parts, or why it cannot be sent: first what no
    /// client sends, as [`Request::unsendable`] says, such as a header that
    /// cannot be written as one header, which the host would refuse in words
    /// of its own; then what this host cannot keep or read.
    pub(crate) fn of(request: &Request) -> Result<Self, HttpError> {
        if let Some(refused) = request.unsendable() {
            return Err(refused);
        }
        let refused = |why: &str| HttpError::new(UnansweredKind::Refused, &request.url, why);
        if let Some(why) = held_to_addresses(request.addresses.as_deref()) {
            return Err(refused(why));
        }
        let read =
            Url::parse(&request.url.expose()).map_err(|_| refused("its URL cannot be read"))?;
        let secure = match read.scheme() {
            "https" => true,
            "http" => false,
            _ => return Err(refused("Fastly sends HTTP and HTTPS alone")),
        };
        // No URL of these schemes is read without a host, so the empty one
        // is never taken; and a URL that names no port is sent to its
        // scheme's own.
        let domain = matches!(read.host(), Some(Host::Domain(_)));
        let host = read.host_str().unwrap_or_default().to_owned();
        let port = read.port().unwrap_or(if secure { 443 } else { 80 });
        // The run of the host and the port holds no login.
        let authority = read
            .slice(Position::BeforeHost..Position::AfterPort)
            .unwrap_or_default()
            .to_owned();
        // Fastly's library takes a URL as a type of its own and reads it
        // again, and a reader that differs on a name may refuse one this
        // one took: such a request is refused here, rather than handed to a
        // library that ends the program where it cannot read a URL. The
        // backend connects to, and names in the `Host`, the host and the
        // port this reading holds, but the request line is written from
        // the library's, so one it reads as leading elsewhere is not sent
        // either.
        let sent = read
            .expose_slice(..Position::AfterQuery)
            .unwrap_or_default();
        let url =
            url::Url::parse(sent).map_err(|_| refused("Fastly's library cannot read its URL"))?;
        let url = as_judged(sent, url).map_err(refused)?;
        let headers = request
            .headers
            .iter()
            .map(|(name, value)| (name.clone(), value.expose().as_bytes().to_vec()))
            .collect();
        Ok(Self {
            url,
            secure,
            host,
            domain,
            port,
            authority,
            headers,
        })
    }

    /// Where the backend connects: the host and the port.
    pub(crate) fn target(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    /// The name of the backend this goes through.
    ///
    /// A backend is made once in a service's run and found by its name
    /// after that, so the name says all that makes one backend another:
    /// the limits it waits by, to connect and for each part of an answer,
    /// its scheme, its host and its port, as
    /// `1000ms 30000ms https://api.example:443`. Fastly takes a name of
    /// [`MOST_NAME_BYTES`] at most, so a longer one is cut there, the limits
    /// first, so that only the end of a long host is lost. A name that was
    /// cut is shared by every host that begins as it does, and one that is
    /// whole may have been taken by a backend the service's settings or
    /// another part of it made, so a backend found by either is asked for
    /// its [`Reach`] before it is used.
    pub(crate) fn backend(&self, limits: Limits) -> String {
        let scheme = if self.secure { "https" } else { "http" };
        let name = format!(
            "{}ms {}ms {scheme}://{}:{}",
            limits.connect_ms, limits.wait_ms, self.host, self.port
        );
        // A URL of these schemes writes every host in ASCII, so any byte
        // ends a character and a long name is always cut.
        let cut = name.get(..MOST_NAME_BYTES).map(str::to_owned);
        cut.unwrap_or(name)
    }

    /// Where the backend this goes through leads, as this client makes it:
    /// dynamic, to the host and the port, sending them as `Host`.
    pub(crate) fn reach(&self) -> Reach {
        Reach {
            dynamic: true,
            host: self.host.clone(),
            port: self.port,
            secure: self.secure,
            host_override: Some(self.authority.as_bytes().to_vec()),
        }
    }
}

/// Why a backend found under the name of the one `asked` goes through,
/// which reaches as `found` does, is not used, or nothing where it is the
/// one this client would have made: a backend of the service's settings is
/// not, as Fastly does not tell how it checks a certificate.
pub(crate) fn unusable(asked: &Asked, found: &Reach) -> Option<&'static str> {
    if !found.dynamic {
        Some("a backend of its name is one of the service's settings")
    } else if *found != asked.reach() {
        Some("a backend of its name leads elsewhere")
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
