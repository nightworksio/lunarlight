//! Connections made to where a dial is held.

use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWrite};

use lunarlight_egress::{Outward, Policy};
use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_native::{Accepting, BuildError, Carrying, Proxies};
use lunarlight_rand::{Random, SystemRandom};
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, Dialer, DynStream, DynWebSocket, Guarded, Handshake, WebSockets};
use rustls::pki_types::ServerName;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

use crate::link::Link;
use crate::proxy::tunnel;
use crate::race::{Attempt, HEAD_START, interleaved, raced};
use crate::socket::{self, Draws};
use crate::stream::NativeStream;
use crate::wire::Wire;

/// Connections over tokio, with rustls, as a `Dialer` and as
/// `WebSockets`.
///
/// It decides nothing a policy decides: where a connection may lead was
/// decided before it came here, by `Egress`, which holds the dial to the
/// addresses it checked. This keeps what the dial says of itself, and
/// refuses one that was not checked where the policy has names checked.
///
/// A WebSocket's handshake key and the key each of its frames is masked
/// with are drawn from this machine's own source of random bytes, unless
/// it is told to [draw](Self::drawing) from another.
#[derive(Clone)]
pub struct Native {
    connect: Duration,
    checks: bool,
    tls: TlsConnector,
    proxies: Proxies,
    /// The TLS a proxy is reached over: the policy's roots, and neither the
    /// host's pins nor the identity shown to the host.
    proxy_tls: TlsConnector,
    draws: Draws,
}

impl Native {
    /// Connections as `policy` says, its proxy taken from the environment
    /// where it says so.
    ///
    /// A proxy is taken whatever the policy says of internal addresses.
    /// Where it checks names, every dial is held to the addresses it was
    /// checked for, and the tunnel is asked for one of those addresses,
    /// never a name: the proxy looks nothing up, so it reaches what the
    /// policy checked and nothing else, as a connection made without it
    /// does. A dial held to no address is refused there before the proxy
    /// is asked anything. Which proxy, and which hosts are reached
    /// directly, are `lunarlight_native`'s `Proxies`, as every native
    /// adapter reads them.
    ///
    /// # Errors
    ///
    /// When the policy leaves names unchecked, or when its roots, its
    /// identity or its proxy cannot be read.
    pub fn new(policy: &Policy) -> Result<Self, BuildError> {
        Self::made(policy, |name| {
            std::env::var_os(name).and_then(|value| value.into_string().ok())
        })
    }

    /// [`new`](Self::new), with the environment read through `environment`.
    pub(crate) fn made(
        policy: &Policy,
        environment: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, BuildError> {
        if policy.outward == Outward::NamesUnchecked {
            return Err(BuildError::Unchecked);
        }
        let proxies = Proxies::of(policy, environment)?;
        let tls = lunarlight_native::client(&Accepting::of(policy))?;
        let proxy_tls = lunarlight_native::client(&Accepting::proxy_of(policy))?;
        Ok(Self {
            connect: policy.connect,
            checks: policy.outward != Outward::InternalAllowed,
            tls: TlsConnector::from(Arc::new(tls)),
            proxies,
            proxy_tls: TlsConnector::from(Arc::new(proxy_tls)),
            draws: Arc::new(SystemRandom),
        })
    }

    /// The same connections, a WebSocket's keys drawn from `random`.
    ///
    /// RFC 6455 masks every frame a client sends with a key a script in a
    /// browser could not foretell, so a proxy that caches what passes
    /// cannot be fooled into reading a frame as a request of its own; the
    /// keys are as good as the source they are drawn from.
    #[must_use]
    pub fn drawing(self, random: impl Random + Send + 'static) -> Self {
        Self {
            draws: Arc::new(random),
            ..self
        }
    }

    /// Where a WebSocket's keys are drawn from.
    pub(crate) fn draws(&self) -> Draws {
        Arc::clone(&self.draws)
    }

    /// The bytes of a connection to where `dial` is held, secured as it
    /// says, within the time a connection may take to open. What it
    /// carries says which proxy it goes through, where there is one.
    pub(crate) async fn wire(&self, dial: &Dial, carrying: Carrying) -> Result<Wire, HttpError> {
        let place = dial.place();
        let opened = tokio::time::timeout(self.connect, self.opened(dial, &place, carrying)).await;
        opened.unwrap_or_else(|_| {
            Err(HttpError::new(
                UnansweredKind::TimedOut,
                &place,
                "it did not open in time",
            ))
        })
    }

    async fn opened(
        &self,
        dial: &Dial,
        place: &SecretText,
        carrying: Carrying,
    ) -> Result<Wire, HttpError> {
        let link = self.link(dial, place, carrying).await?;
        if !dial.opens_secured() {
            return Ok(Wire::Plain(link));
        }
        let secured = secure(&self.tls, dial.host(), link).await;
        secured
            .map(|tls| Wire::Tls(Box::new(tls)))
            .map_err(|why| HttpError::new(UnansweredKind::Unconnected, place, why))
    }

    /// A link to where `dial` is held: to the addresses it is held to,
    /// raced as RFC 8305 races them, or to its host where it is held to
    /// none and that is allowed; through the proxy where there is one for
    /// what it carries and the host is not one it is bypassed for.
    async fn link(
        &self,
        dial: &Dial,
        place: &SecretText,
        carrying: Carrying,
    ) -> Result<Link, HttpError> {
        let targets = self
            .targets(dial)
            .map_err(|why| HttpError::new(UnansweredKind::Refused, place, why))?;
        let via = self.proxies.through(carrying, dial.host(), dial.port());
        let attempts: Vec<Attempt<'_, Link>> = match (via, targets) {
            (Some(via), Target::At(addresses)) => interleaved(addresses)
                .into_iter()
                .map(|address| {
                    let tunnelled = tunnel(via, &self.proxy_tls, address.to_string());
                    Box::pin(tunnelled) as Attempt<'_, Link>
                })
                .collect(),
            (Some(via), Target::Named(host, port)) => {
                let tunnelled = tunnel(via, &self.proxy_tls, format!("{host}:{port}"));
                vec![Box::pin(tunnelled)]
            }
            (None, Target::At(addresses)) => connections(addresses),
            (None, Target::Named(host, port)) => {
                let found = tokio::net::lookup_host((host.as_str(), port)).await;
                let found = found.map_err(|error| {
                    HttpError::new(UnansweredKind::Unconnected, place, error.to_string())
                })?;
                connections(found.collect())
            }
        };
        raced(attempts, HEAD_START)
            .await
            .map_err(|why| HttpError::new(UnansweredKind::Unconnected, place, why))
    }

    /// Where `dial` connects to: the addresses it is held to, its host
    /// written as an address, or its name where it is held to none and
    /// that is allowed; or why it connects nowhere.
    fn targets(&self, dial: &Dial) -> Result<Target, &'static str> {
        let port = dial.port();
        // A host written as an address is connected to as written.
        let written = dial.address();
        match &dial.addresses {
            None if self.checks => Err("the addresses its host stands for were not checked"),
            None => Ok(match written {
                Some(address) => Target::At(vec![SocketAddr::new(address, port)]),
                None => Target::Named(dial.host().to_owned(), port),
            }),
            Some(addresses) => {
                if addresses.is_empty() || written.is_some_and(|at| !addresses.contains(&at)) {
                    return Err("its host stands for no address it may connect to");
                }
                let at = |address: &IpAddr| SocketAddr::new(*address, port);
                Ok(Target::At(addresses.iter().map(at).collect()))
            }
        }
    }
}

/// A connection to each of `addresses`, in the order they are raced.
fn connections(addresses: Vec<SocketAddr>) -> Vec<Attempt<'static, Link>> {
    interleaved(addresses)
        .into_iter()
        .map(|address| {
            let connected = async move { TcpStream::connect(address).await.map(Link::Socket) };
            Box::pin(connected) as Attempt<'static, Link>
        })
        .collect()
}

/// Where a connection is made to: addresses, each with the port, as a
/// `CONNECT` names one (an IPv6 address in brackets); or a name and a
/// port, which only a policy that allows internal addresses leaves
/// unchecked.
#[derive(Debug, PartialEq, Eq)]
enum Target {
    At(Vec<SocketAddr>),
    Named(String, u16),
}

/// `socket` secured with TLS for `host`, its certificate checked for that
/// name, which is sent as the server's name, never an address: a host's, or
/// a proxy's.
pub(crate) async fn secure<S: AsyncRead + AsyncWrite + Unpin>(
    tls: &TlsConnector,
    host: &str,
    socket: S,
) -> Result<tokio_rustls::client::TlsStream<S>, String> {
    let name = ServerName::try_from(host.to_owned()).map_err(|error| error.to_string())?;
    tls.connect(name, socket)
        .await
        .map_err(|error| error.to_string())
}

impl Dialer for Native {
    async fn dial(&self, dial: Dial) -> Result<Box<dyn DynStream>, HttpError> {
        let wire = self.wire(&dial, Carrying::Https).await?;
        let stream = NativeStream::new(wire, &dial, self.tls.clone(), self.connect);
        // The rule `Egress` holds every stream to, held here as well, so a
        // stream made without it keeps it too.
        Ok(Box::new(Guarded::stream(stream, &dial)))
    }
}

impl WebSockets for Native {
    async fn open(&self, handshake: Handshake) -> Result<Box<dyn DynWebSocket>, HttpError> {
        let opened = tokio::time::timeout(self.connect, socket::open(self, &handshake)).await;
        let socket = opened.unwrap_or_else(|_| {
            Err(HttpError::new(
                UnansweredKind::TimedOut,
                &handshake.url,
                "it did not open in time",
            ))
        })?;
        Ok(Box::new(Guarded::socket(socket, &handshake)))
    }
}

/// What it connects as, and nothing of the proxy's user.
impl fmt::Debug for Native {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Native")
            .field("connect", &self.connect)
            .field("checks", &self.checks)
            .field("proxies", &self.proxies)
            .finish_non_exhaustive()
    }
}
