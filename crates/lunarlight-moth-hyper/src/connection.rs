//! One connection of a client's, served by `hyper` in HTTP/1.1, or in
//! HTTP/2 where the application says one may speak it, until it ends or
//! the process stops, and carried on past its answer where that upgraded
//! it to a WebSocket.

use std::convert::Infallible;
use std::fmt;
use std::future::Future;
use std::net::IpAddr;
use std::num::NonZeroU32;
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::time::Duration;

use http::header::HOST;
use http::{HeaderMap, HeaderValue, Request, Response};
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};
use hyper_util::server::conn::auto;
use lunarlight_log::Level;
use lunarlight_moth::{App, Encrypted, Hold, Peer, Unserved};
use lunarlight_native::clients::Seat;
use lunarlight_port::{Raced, first};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::watch;
#[cfg(feature = "tls")]
use tokio_rustls::TlsAcceptor;
#[cfg(feature = "tls")]
use tokio_rustls::server::TlsStream;

use crate::body::{Carrying, Sent, respond, taken};
use crate::clients::{Clients, Crowding};
use crate::connections::{Connections, Full, Protocols, Terms};
use crate::doors::Through;
use crate::notes::Notes;
use crate::open::Holding;
use crate::places::{Place, Places};
use crate::stalled::Stalling;
use crate::task::stopped;
#[cfg(feature = "tls")]
use crate::tls::ClientCertificate;
use crate::wakes::Wakes;

/// The longest a client is given for a request's head, ten years: `hyper`
/// adds the time it is told to an instant, and one the instant cannot hold
/// would end the connection in a panic.
const MOST_HEAD_WAIT: Duration = Duration::from_hours(87_600);

/// What each request of a connection is handed with.
#[derive(Clone)]
struct Arrived {
    /// Whoever made it, where the listener knows.
    peer: Option<Peer>,
    /// Whether it is over TLS this process ended.
    encrypted: bool,
    /// The certificate its client showed, where it was asked for one.
    #[cfg(feature = "tls")]
    certificate: Option<ClientCertificate>,
}

impl Arrived {
    /// A connection in plain text that `client` made.
    fn plain(client: Option<IpAddr>) -> Self {
        Self {
            peer: client.map(Peer::new),
            encrypted: false,
            #[cfg(feature = "tls")]
            certificate: None,
        }
    }

    /// Puts what it says beside `request`.
    fn beside<B>(self, request: &mut Request<B>) {
        let extensions = request.extensions_mut();
        if let Some(peer) = self.peer {
            extensions.insert(peer);
        }
        if self.encrypted {
            extensions.insert(Encrypted);
        }
        #[cfg(feature = "tls")]
        if let Some(certificate) = self.certificate {
            extensions.insert(certificate);
        }
    }
}

/// What serves each connection of a process.
pub(crate) struct Serving<C, K: Hold> {
    app: Arc<App<C, K>>,
    /// What each is held to.
    pub(crate) terms: Terms,
    /// The places of what they hold open, a stream or a WebSocket each.
    held: Arc<Places>,
    /// The places of what connections from this machine hold open, where some are
    /// kept for them: as many as there are connections, so that none is refused
    /// for what others hold.
    held_here: Arc<Places>,
    /// The clients that hold a place, where each is bounded.
    clients: Option<Clients>,
    /// Whether the process stops.
    pub(crate) told: watch::Receiver<bool>,
    /// Where the jobs its answers wake are left.
    wakes: Wakes,
    pub(crate) notes: Notes,
}

impl<C: Send + Sync + 'static, K: Hold> Serving<C, K> {
    /// What serves `app` over each connection, held to `terms`, until
    /// `told` says the process stops, the jobs its answers wake left in
    /// `wakes`.
    pub(crate) fn new(
        app: Arc<App<C, K>>,
        terms: Terms,
        told: watch::Receiver<bool>,
        wakes: Wakes,
        notes: Notes,
    ) -> Self {
        let Connections { most, full, .. } = terms.connections;
        let kept = match full {
            Full::Waits => 0,
            Full::Closes { loopback } => loopback,
        };
        Self {
            app,
            terms,
            held: Arc::new(Places::new(terms.connections.held)),
            held_here: Arc::new(Places::new(most.get().saturating_add(kept))),
            clients: terms.connections.per_client.map(Clients::new),
            told,
            wakes,
            notes,
        }
    }

    /// Whether a connection of `client`, the address the socket says, is from the
    /// machine the process runs on, and places are kept for those. A proxy the
    /// application trusts carries the requests of others, wherever it runs.
    pub(crate) fn is_here(&self, client: Option<IpAddr>) -> bool {
        let keeps = matches!(
            self.terms.connections.full,
            Full::Closes { loopback } if loopback > 0
        );
        // A listener of both families hears IPv4 as an IPv6 address.
        let client = client.map(|client| client.to_canonical());
        keeps && client.is_some_and(|client| client.is_loopback() && !self.is_proxy(client))
    }

    /// The place `client` takes with a connection served `through` a door,
    /// where its places are bounded, and it is neither from this machine, as
    /// [`is_here`](Self::is_here) says, nor a proxy the application trusts.
    /// One to an application aside takes none.
    ///
    /// # Errors
    ///
    /// [`Crowding`] where it holds as many as it may.
    pub(crate) fn arrived(
        &self,
        client: Option<IpAddr>,
        through: &Through,
    ) -> Result<Option<Seat>, Crowding> {
        let (Some(clients), Some(client)) = (&self.clients, client) else {
            return Ok(None);
        };
        if through.is_aside() || self.is_proxy(client) || self.is_here(Some(client)) {
            return Ok(None);
        }
        clients.seat(Peer::new(client), &self.notes).map(Some)
    }

    /// The place the client of a request of `headers` takes, where its places
    /// are bounded and the request came through `peer`, a proxy the
    /// application trusts, which names that client. A request the proxy sends
    /// for itself, as it asks after the process's health, takes none.
    ///
    /// One that was passed on and names nobody that can be read is counted for
    /// the proxy it is known by: its client may have written it so, to be
    /// counted nowhere.
    ///
    /// # Errors
    ///
    /// [`Crowding`] where it holds as many as it may.
    fn asked(&self, peer: Option<Peer>, headers: &HeaderMap) -> Result<Option<Seat>, Crowding> {
        let (Some(clients), Some(proxies), Some(peer)) = (&self.clients, self.app.proxies(), peer)
        else {
            return Ok(None);
        };
        let client = proxies.client(peer, headers);
        let own = self.is_proxy(client.address()) && !proxies.passed_on(headers);
        if own || !self.is_proxy(peer.address()) {
            return Ok(None);
        }
        clients.seat(client, &self.notes).map(Some)
    }

    /// Whether `address` is a proxy's the application trusts.
    fn is_proxy(&self, address: IpAddr) -> bool {
        self.app
            .proxies()
            .is_some_and(|proxies| proxies.hold(address))
    }

    /// The answer to `request`, which `arrived` so, over the connection
    /// `carrying` is of, by what is served `through` its door: the
    /// application's, unless its client holds as many places as it may, or
    /// the answer of what takes the platform's own calls ahead of it.
    async fn answered(
        &self,
        arrived: Arrived,
        through: Through,
        mut request: Request<Incoming>,
        mut carrying: Carrying,
    ) -> Response<Sent> {
        let peer = arrived.peer;
        hosted(&mut request);
        arrived.beside(&mut request);
        if let Through::Redirect(to) = &through {
            return to.answer(&request);
        }
        if let Through::Aside(app) = through {
            return app.asked(request, carrying).await;
        }
        if let Through::Ahead(ahead) = &through
            && ahead.takes(request.method(), request.uri().path())
        {
            return taken(&self.app, ahead.as_ref(), request, &carrying).await;
        }
        let Ok(seat) = self.asked(peer, request.headers()) else {
            return Unserved::Crowding.response().map(Sent::whole);
        };
        carrying.seat = seat.map(Arc::new);
        respond(&self.app, request, &carrying).await
    }

    /// Serves `stream`, the connection `client` made, until it ends, by what
    /// is served `through` its door: each
    /// request with the [`Peer`] that connected beside it, where the
    /// listener knows one, and with a `Host`, as [`hosted`] says.
    ///
    /// A connection upgraded to a WebSocket is handed back once its `101`
    /// is sent, and served on here, so that the process's stop waits for it
    /// as for any other, and in the one `place` the connection has, of the
    /// process and of its client.
    pub(crate) async fn carry<S>(
        self: Arc<Self>,
        stream: S,
        client: Option<IpAddr>,
        through: Through,
        place: (Place, Option<Seat>),
    ) where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let arrived = Arrived::plain(client);
        // Beneath any TLS, which takes a write long before its client reads it.
        let stream = Stalling::new(stream, self.terms.connections.stalled);
        #[cfg(feature = "tls")]
        if let Through::Tls(secured) = &through {
            // Each on the heap, so that a connection in plain text is no larger
            // for what TLS holds.
            let stream = Box::pin(self.secured(stream, &secured.acceptor)).await;
            if let Some(stream) = stream {
                let arrived = Arrived {
                    encrypted: true,
                    certificate: ClientCertificate::shown(&stream),
                    ..arrived
                };
                Box::pin(self.over(stream, arrived, through)).await;
            }
            return;
        }
        self.over(stream, arrived, through).await;
        drop(place);
    }

    /// `stream` over TLS, once its client finished the handshake; or none where
    /// that failed, was not done in the time a head has, or the process stops
    /// first, as nothing was asked yet.
    #[cfg(feature = "tls")]
    async fn secured<S>(&self, stream: S, acceptor: &TlsAcceptor) -> Option<TlsStream<S>>
    where
        S: AsyncRead + AsyncWrite + Unpin,
    {
        let late = tokio::time::sleep(self.terms.connections.head);
        let over = first(stopped(self.told.clone()), late);
        match first(acceptor.accept(stream), over).await {
            Raced::One(Ok(stream)) => Some(stream),
            Raced::One(Err(error)) => {
                let said = format!("a TLS handshake failed: {error}");
                self.notes.write(Level::Debug, &said);
                None
            }
            Raced::Other(Raced::One(())) => None,
            Raced::Other(Raced::Other(())) => {
                let said = "a TLS handshake was not done in time";
                self.notes.write(Level::Debug, said);
                None
            }
        }
    }

    /// Serves the connection `stream`, which `arrived` so, until it ends, by
    /// what is served `through` its door.
    async fn over<S>(self: Arc<Self>, stream: S, arrived: Arrived, through: Through)
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let held = if self.is_here(arrived.peer.map(Peer::address)) {
            &self.held_here
        } else {
            &self.held
        };
        let carrying = Carrying::new(
            self.told.clone(),
            self.terms.connections.body,
            self.terms.connections.message,
            Arc::clone(held),
            self.wakes.clone(),
            self.notes.clone(),
        );
        let carried = carrying.clone();
        let serving = Arc::clone(&self);
        let service = service_fn(move |request: Request<Incoming>| {
            let (serving, carrying) = (Arc::clone(&serving), carrying.clone());
            let (arrived, through) = (arrived.clone(), through.clone());
            async move {
                let answer = serving.answered(arrived, through, request, carrying);
                Ok::<_, Infallible>(answer.await)
            }
        });
        let io = TokioIo::new(stream);
        match self.terms.connections.protocols {
            Protocols::One => {
                let connection = one(&self.terms.connections)
                    .serve_connection(io, service)
                    .with_upgrades();
                let finish = http1::UpgradeableConnection::graceful_shutdown;
                self.run(connection, finish, &carried.holding).await;
            }
            Protocols::OneAndTwo { streams } => {
                let connection = one_and_two(&self.terms.connections, streams)
                    .serve_connection_with_upgrades(io, service)
                    .into_owned();
                let finish = auto::UpgradeableConnection::graceful_shutdown;
                self.run(connection, finish, &carried.holding).await;
            }
        }
        if let Some(socket) = carried.socket() {
            socket.await;
        }
    }

    /// Runs `connection` until it ends, `finish` asking it to begin no
    /// other request once the process stops or its life is over, which what
    /// it is `holding` open puts off.
    ///
    /// The process cuts what outlasts its stop, so only what outlasts the
    /// connection's own life is cut here.
    ///
    /// The connection is let go of as this is done: one that broke off
    /// before its `101` was sent still holds what would hand it back, and a
    /// WebSocket's work that waited for it would wait for ever.
    ///
    /// An answer in pieces that is still open past its own time ends the
    /// connection it has to itself, whatever the connection is at.
    async fn run<F, E>(&self, connection: F, finish: fn(Pin<&mut F>), holding: &Holding)
    where
        F: Future<Output = Result<(), E>>,
        E: fmt::Display,
    {
        let lived = self.lived(connection, finish, holding);
        let (level, line) = match first(lived, holding.overdue()).await {
            Raced::One(Some(Ok(()))) => return,
            Raced::One(Some(Err(error))) => (
                Level::Debug,
                format!("a connection ended in an error: {error}"),
            ),
            Raced::One(None) => (
                Level::Debug,
                format!(
                    "a connection was cut {} ms after its life was over",
                    self.terms.grace.as_millis()
                ),
            ),
            Raced::Other(()) => (
                Level::Warning,
                "the answer broke off: its client did not take it in time".to_owned(),
            ),
        };
        self.notes.write(level, &line);
    }

    /// Runs `connection` as [`run`](Self::run) says, and answers how it ended:
    /// nothing where it was cut, its life and the grace after it over.
    async fn lived<F, E>(
        &self,
        connection: F,
        finish: fn(Pin<&mut F>),
        holding: &Holding,
    ) -> Option<Result<(), E>>
    where
        F: Future<Output = Result<(), E>>,
    {
        let mut connection = pin!(connection);
        let Terms { connections, grace } = self.terms;
        let over = first(
            stopped(self.told.clone()),
            holding.outlived(connections.life),
        );
        match first(connection.as_mut(), over).await {
            Raced::One(ended) => Some(ended),
            Raced::Other(Raced::One(())) => {
                finish(connection.as_mut());
                Some(connection.await)
            }
            Raced::Other(Raced::Other(())) => {
                finish(connection.as_mut());
                match first(connection, holding.outlived(grace)).await {
                    Raced::One(ended) => Some(ended),
                    Raced::Other(()) => None,
                }
            }
        }
    }
}

/// What serves a connection in HTTP/1.1 alone, on tokio's timer, which a
/// client that never finishes its request's head is let go of by.
///
/// It is `hyper`'s own server of HTTP/1.1, as the one that reads which of
/// the two a connection speaks cannot be told to speak HTTP/1.1 alone where
/// it hands an upgraded connection back.
fn one(connections: &Connections) -> http1::Builder {
    let mut builder = http1::Builder::new();
    builder
        .timer(TokioTimer::new())
        .header_read_timeout(connections.head.min(MOST_HEAD_WAIT))
        .keep_alive(connections.kept);
    builder
}

/// What serves a connection in HTTP/1.1 or HTTP/2, as its first bytes say,
/// each on tokio's timer, `streams` requests of HTTP/2 at a time.
fn one_and_two(connections: &Connections, streams: NonZeroU32) -> auto::Builder<TokioExecutor> {
    let mut builder = auto::Builder::new(TokioExecutor::new());
    builder
        .http1()
        .timer(TokioTimer::new())
        .header_read_timeout(connections.head.min(MOST_HEAD_WAIT))
        .keep_alive(connections.kept);
    builder
        .http2()
        .timer(TokioTimer::new())
        .max_concurrent_streams(streams.get());
    builder
}

/// Gives `request` a `Host` of the host and the port it was sent to,
/// where it has none. A request in HTTP/2 names them in its `:authority`,
/// which `hyper` puts in its URI and in no `Host`, and the application's
/// guard of where a request was sent and its routes read `Host`, as every
/// request in HTTP/1.1 carries one. A login the authority names is left
/// out, as no `Host` carries one. A `Host` that names another than the
/// authority is left as it is, for the application's guard of where a
/// request was sent to refuse.
fn hosted<B>(request: &mut Request<B>) {
    if request.headers().contains_key(HOST) {
        return;
    }
    let Some(authority) = request.uri().authority() else {
        return;
    };
    let host = match authority.port() {
        Some(port) => format!("{}:{port}", authority.host()),
        None => authority.host().to_owned(),
    };
    if let Ok(value) = HeaderValue::from_str(&host) {
        request.headers_mut().insert(HOST, value);
    }
}

#[cfg(test)]
mod tests;
