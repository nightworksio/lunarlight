//! Connections made to where a dial is held.

use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWrite};

use lunarlight_egress::{Outward, Policy};
use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_native::Accepting;
use lunarlight_rand::{Random, SystemRandom};
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, Dialer, DynStream, DynWebSocket, Guarded, Handshake, WebSockets};
use rustls::pki_types::ServerName;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

use crate::error::BuildError;
use crate::link::Link;
use crate::proxy::{Via, via};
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
    via: Option<Via>,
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
    /// is asked anything.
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
        let via = via(policy.through(), environment)?;
        let tls = lunarlight_native::client(&Accepting::of(policy))?;
        Ok(Self {
            connect: policy.connect,
            checks: policy.outward != Outward::InternalAllowed,
            tls: TlsConnector::from(Arc::new(tls)),
            via,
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
    /// says, within the time a connection may take to open.
    pub(crate) async fn wire(&self, dial: &Dial) -> Result<Wire, HttpError> {
        let place = dial.place();
        let opened = tokio::time::timeout(self.connect, self.opened(dial, &place)).await;
        opened.unwrap_or_else(|_| {
            Err(HttpError::new(
                UnansweredKind::TimedOut,
                &place,
                "it did not open in time",
            ))
        })
    }

    async fn opened(&self, dial: &Dial, place: &SecretText) -> Result<Wire, HttpError> {
        let link = self.link(dial, place).await?;
        if !dial.opens_secured() {
            return Ok(Wire::Plain(link));
        }
        let secured = secure(&self.tls, dial.host(), link).await;
        secured
            .map(|tls| Wire::Tls(Box::new(tls)))
            .map_err(|why| HttpError::new(UnansweredKind::Unconnected, place, why))
    }

    /// A link to where `dial` is held: to each address it is held to in
    /// turn, or to its host where it is held to none and that is allowed;
    /// through the proxy where there is one and the host is not one it is
    /// bypassed for.
    async fn link(&self, dial: &Dial, place: &SecretText) -> Result<Link, HttpError> {
        let refused = |why: &str| HttpError::new(UnansweredKind::Refused, place, why);
        let unconnected = |why: String| HttpError::new(UnansweredKind::Unconnected, place, why);
        let targets: Vec<Target> = match &dial.addresses {
            None if self.checks => {
                return Err(refused(
                    "the addresses its host stands for were not checked",
                ));
            }
            None => vec![Target::Named(dial.host().to_owned(), dial.port())],
            Some(addresses) => {
                // A host written as an address is connected to as written.
                let written = dial.address();
                if addresses.is_empty() || written.is_some_and(|at| !addresses.contains(&at)) {
                    return Err(refused("its host stands for no address it may connect to"));
                }
                let at = |address: &IpAddr| Target::At(SocketAddr::new(*address, dial.port()));
                addresses.iter().map(at).collect()
            }
        };
        let via = self.via.as_ref().filter(|via| !via.bypasses(dial.host()));
        let mut last = String::from("there is nowhere to connect to");
        for target in targets {
            let connected = match (via, &target) {
                (Some(via), _) => via.tunnel(&self.tls, &target.to_string()).await,
                (None, Target::At(address)) => TcpStream::connect(address).await.map(Link::Socket),
                (None, Target::Named(host, port)) => TcpStream::connect((host.as_str(), *port))
                    .await
                    .map(Link::Socket),
            };
            match connected {
                Ok(link) => return Ok(link),
                Err(error) => last = error.to_string(),
            }
        }
        Err(unconnected(last))
    }
}

/// Where a socket is connected to.
enum Target {
    At(SocketAddr),
    Named(String, u16),
}

/// As a `CONNECT` names it: a host or an address, and the port.
impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::At(address) => write!(f, "{address}"),
            Self::Named(host, port) => write!(f, "{host}:{port}"),
        }
    }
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
        let wire = self.wire(&dial).await?;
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
            .field("via", &self.via)
            .finish_non_exhaustive()
    }
}
