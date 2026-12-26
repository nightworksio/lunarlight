//! One connection of a client's, served by `hyper` in HTTP/1.1 or HTTP/2
//! until it ends or the process stops, and carried on past its answer
//! where that upgraded it to a WebSocket.

use std::convert::Infallible;
use std::fmt;
use std::future::Future;
use std::net::IpAddr;
use std::pin::{Pin, pin};
use std::sync::Arc;

use http::header::HOST;
use http::{HeaderValue, Request};
use hyper::body::Incoming;
use hyper::service::service_fn;
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};
use hyper_util::server::conn::auto;
use lunarlight_moth::{App, Hold, Level, Peer};
use lunarlight_port::{Raced, first};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::watch;

use crate::body::{Carrying, respond};
use crate::notes::Notes;
use crate::task::stopped;

/// What serves each connection of a process.
pub(crate) struct Serving<C, K: Hold> {
    app: Arc<App<C, K>>,
    builder: auto::Builder<TokioExecutor>,
    /// Whether the process stops.
    told: watch::Receiver<bool>,
    notes: Notes,
}

impl<C: Send + Sync + 'static, K: Hold> Serving<C, K> {
    /// What serves `app` over each connection, until `told` says the
    /// process stops.
    pub(crate) fn new(app: Arc<App<C, K>>, told: watch::Receiver<bool>, notes: Notes) -> Self {
        Self {
            app,
            builder: builder(),
            told,
            notes,
        }
    }

    /// Serves `stream`, the connection `client` made, until it ends: each
    /// request with the [`Peer`] that connected beside it, where the
    /// listener knows one, and with a `Host`, as [`hosted`] says.
    ///
    /// A connection upgraded to a WebSocket is handed back once its `101`
    /// is sent, and served on here, so that the process's stop waits for it
    /// as for any other.
    pub(crate) async fn carry<S>(self: Arc<Self>, stream: S, client: Option<IpAddr>)
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let carrying = Carrying::new(self.told.clone(), self.notes.clone());
        let carried = carrying.clone();
        let (app, peer) = (Arc::clone(&self.app), client.map(Peer::new));
        let service = service_fn(move |mut request: Request<Incoming>| {
            let (app, carrying) = (Arc::clone(&app), carrying.clone());
            if let Some(peer) = peer {
                request.extensions_mut().insert(peer);
            }
            hosted(&mut request);
            async move { Ok::<_, Infallible>(respond(&app, request, &carrying).await) }
        });
        let connection = self
            .builder
            .serve_connection_with_upgrades(TokioIo::new(stream), service)
            .into_owned();
        self.run(connection, auto::UpgradeableConnection::graceful_shutdown)
            .await;
        if let Some(socket) = carried.socket() {
            socket.await;
        }
    }

    /// Runs `connection` until it ends, `finish` asking it to begin no
    /// other request once the process stops.
    ///
    /// The connection is let go of as this is done: one that broke off
    /// before its `101` was sent still holds what would hand it back, and a
    /// WebSocket's work that waited for it would wait for ever.
    async fn run<F, E>(&self, connection: F, finish: fn(Pin<&mut F>))
    where
        F: Future<Output = Result<(), E>>,
        E: fmt::Display,
    {
        let mut connection = pin!(connection);
        let ended = match first(connection.as_mut(), stopped(self.told.clone())).await {
            Raced::One(ended) => ended,
            Raced::Other(()) => {
                finish(connection.as_mut());
                connection.await
            }
        };
        if let Err(error) = ended {
            self.notes.write(
                Level::Debug,
                &format!("a connection ended in an error: {error}"),
            );
        }
    }
}

/// What serves a connection: HTTP/1.1 or HTTP/2, as the connection's first
/// bytes say, each on tokio's timer, so that a client that never finishes
/// its request's head is let go of after `hyper`'s thirty seconds.
fn builder() -> auto::Builder<TokioExecutor> {
    let mut builder = auto::Builder::new(TokioExecutor::new());
    builder.http1().timer(TokioTimer::new());
    builder.http2().timer(TokioTimer::new());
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
