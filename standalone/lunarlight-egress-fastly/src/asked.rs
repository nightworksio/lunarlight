//! A request in the parts a dynamic backend and Fastly's request take, and
//! the name of the backend it goes through.

use lunarlight_egress::{Policy, counted, held_to_addresses};
use lunarlight_http::{HttpError, Request, UnansweredKind};
use url::{Host, Position, Url};

/// The longest name Fastly takes for a backend, in bytes.
pub(crate) const MOST_NAME_BYTES: usize = 255;

/// How long a backend waits, in the milliseconds Fastly counts in: to
/// connect, and for the whole of an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Limits {
    /// How long a connection may take to open.
    pub(crate) connect_ms: u32,
    /// How long the answer may take, from the request to the end of its body.
    pub(crate) total_ms: u32,
}

impl Limits {
    /// The limits of `policy`, rounded up to a millisecond, as a wait of
    /// none would go off at once. Fastly takes a limit shorter than 2³²
    /// milliseconds, about 50 days, so a longer one is the longest it does.
    pub(crate) fn of(policy: &Policy) -> Self {
        Self {
            connect_ms: counted(policy.connect.ceil_millis(), u32::MAX),
            total_ms: counted(policy.total.ceil_millis(), u32::MAX),
        }
    }
}

/// A request in the parts a backend and Fastly's request take. It holds
/// them with their secrets in them, so it has no `Debug`.
pub(crate) struct Asked {
    /// The URL, without its fragment, which no service is sent.
    pub(crate) url: Url,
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
        let mut url =
            Url::parse(&request.url.expose()).map_err(|_| refused("its URL cannot be read"))?;
        let secure = match url.scheme() {
            "https" => true,
            "http" => false,
            _ => return Err(refused("Fastly sends HTTP and HTTPS alone")),
        };
        // `url` reads no URL of these schemes without a host, and knows the
        // port of each, so neither refusal is met through it.
        let (domain, host) = url
            .host()
            .map(|host| (matches!(host, Host::Domain(_)), host.to_string()))
            .ok_or_else(|| refused("its URL names no host"))?;
        let port = url
            .port_or_known_default()
            .ok_or_else(|| refused("its URL names no port"))?;
        url.set_fragment(None);
        let authority = url[Position::BeforeHost..Position::AfterPort].to_owned();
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

    /// The name of the backend this goes through, and whether it is whole.
    ///
    /// A backend is made once in a service's run and found by its name
    /// after that, so the name says all that makes one backend another:
    /// its limits, its scheme, its host and its port, as
    /// `1000ms 30000ms https://api.example:443`. Fastly takes a name of
    /// [`MOST_NAME_BYTES`] at most, so a longer one is cut there, the limits
    /// first, so that only the end of a long host is lost; a backend found
    /// by a name that was cut is asked where it leads before it is used.
    pub(crate) fn backend(&self, limits: Limits) -> (String, bool) {
        let scheme = if self.secure { "https" } else { "http" };
        let name = format!(
            "{}ms {}ms {scheme}://{}:{}",
            limits.connect_ms, limits.total_ms, self.host, self.port
        );
        let whole = name.len() <= MOST_NAME_BYTES;
        // A URL of these schemes writes every host in ASCII, so any byte
        // ends a character and a long name is always cut.
        let cut = name.get(..MOST_NAME_BYTES).map(str::to_owned);
        (cut.unwrap_or(name), whole)
    }
}

#[cfg(test)]
mod tests;
