//! The connections a native process accepts, each served by `hyper` in
//! HTTP/1.1 or HTTP/2, a connection upgraded to a WebSocket carried on
//! past its answer, and its stop: no connection accepted after it, and the
//! work under way given its grace.

use std::convert::Infallible;
use std::future::Future;
use std::io;
use std::net::IpAddr;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use http::header::HOST;
use http::{HeaderValue, Request};
use hyper::body::Incoming;
use hyper::service::service_fn;
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder;
use lunarlight_moth::{App, Hold, Level, Peer, Then};
use lunarlight_port::{Raced, first};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinSet;

use crate::body::{Carrying, respond};
use crate::connections::Terms;
use crate::notes::{Notes, Seldom};
use crate::task::{isolated, stopped};

/// How often a process asks its application for the work it does once it
/// has answered: what is due by then, such as a batch of spans whose oldest
/// has waited its most, waits no longer than this past it.
const AFTERWARDS: Duration = Duration::from_secs(1);

/// How long the work an application does once it has answered is given as
/// the process stops, after the work under way is done or cut: what is held
/// is sent then, however the grace was spent.
const LAST: Duration = Duration::from_secs(5);

/// What hands over the connections a process accepts.
pub(crate) trait Listener {
    /// A connection.
    type Stream: AsyncRead + AsyncWrite + Unpin + Send + 'static;

    /// The next connection, once one is made, and the address of the
    /// client that made it, where the listener knows one.
    fn accept(&mut self) -> impl Future<Output = io::Result<(Self::Stream, Option<IpAddr>)>>;
}

impl Listener for TcpListener {
    type Stream = TcpStream;

    async fn accept(&mut self) -> io::Result<(TcpStream, Option<IpAddr>)> {
        TcpListener::accept(self)
            .await
            .map(|(stream, client)| (stream, Some(client.ip())))
    }
}

/// The work a host runs beside its connections, and how it is told to
/// stop.
pub(crate) struct Background {
    /// The scheduled jobs and the poll of the queues.
    pub(crate) tasks: JoinSet<()>,
    /// What tells them to stop.
    pub(crate) stopping: watch::Sender<bool>,
}

/// Serves `app` on each connection `listener` accepts until `stop` is
/// done, each request with the [`Peer`] that connected beside it, for the
/// application's rate limits and its handlers, and with a `Host`, as
/// [`hosted`] says; then accepts no other, asks each connection and
/// `background` to stop, and gives them the grace of `terms` to finish
/// before they are cut.
///
/// A connection that is asked to stop answers the requests under way and
/// no other: an idle one closes at once, one in HTTP/1.1 closes after its
/// answer, and one in HTTP/2 says so to its client and finishes its
/// streams. A stream of events ends, and a WebSocket is closed with
/// `1001`, which its work hears as it next receives.
///
/// The work `app` does once it has answered is done each second, beside
/// the connections, and once more as the process stops, for all that is
/// held: after the work under way is done or its grace is spent, for at
/// most [`LAST`].
pub(crate) async fn serve<C, K, L>(
    app: Arc<App<C, K>>,
    mut listener: L,
    stop: impl Future<Output = ()>,
    mut background: Background,
    terms: Terms,
    notes: &Notes,
) where
    C: Send + Sync + 'static,
    K: Hold,
    L: Listener,
{
    let Terms {
        connections: held,
        grace,
    } = terms;
    let builder = builder();
    let unaccepted = Seldom::default();
    let mut connections = JoinSet::new();
    let mut after = JoinSet::new();
    after.spawn(afterwards(
        Arc::clone(&app),
        background.stopping.subscribe(),
        notes.clone(),
    ));
    let mut stop = pin!(stop);
    loop {
        let accepted = first(stop.as_mut(), listener.accept()).await;
        match accepted {
            Raced::One(()) => break,
            Raced::Other(Ok((stream, client))) => {
                let app = Arc::clone(&app);
                let peer = client.map(Peer::new);
                let told = background.stopping.subscribe();
                let carrying = Carrying::new(told.clone(), notes.clone());
                let carried = carrying.clone();
                let service = service_fn(move |mut request: Request<Incoming>| {
                    let (app, carrying) = (Arc::clone(&app), carrying.clone());
                    if let Some(peer) = peer {
                        request.extensions_mut().insert(peer);
                    }
                    hosted(&mut request);
                    async move { Ok::<_, Infallible>(respond(&app, request, &carrying).await) }
                });
                let connection = builder
                    .serve_connection_with_upgrades(TokioIo::new(stream), service)
                    .into_owned();
                let notes = notes.clone();
                connections.spawn(async move {
                    let mut connection = pin!(connection);
                    let ended = match first(connection.as_mut(), stopped(told)).await {
                        Raced::One(ended) => ended,
                        Raced::Other(()) => {
                            connection.as_mut().graceful_shutdown();
                            connection.await
                        }
                    };
                    if let Err(error) = ended {
                        notes.write(
                            Level::Debug,
                            &format!("a connection ended in an error: {error}"),
                        );
                    }
                    // A connection upgraded to a WebSocket is handed back
                    // once its `101` is sent, and served on here, so that
                    // the process's stop waits for it as for any other.
                    if let Some(socket) = carried.socket() {
                        socket.await;
                    }
                });
            }
            Raced::Other(Err(error)) => {
                if let Some(count) = unaccepted.due() {
                    notes.write(
                        Level::Warning,
                        &format!("connections not accepted: {count}, the last by: {error}"),
                    );
                }
                if given_up(&error) {
                    continue;
                }
                let rested = first(stop.as_mut(), tokio::time::sleep(held.rest)).await;
                if let Raced::One(()) = rested {
                    break;
                }
            }
        }
        // The connections that closed are let go of as the process runs,
        // and not kept until it stops.
        while connections.try_join_next().is_some() {}
    }
    drop(listener);
    background.stopping.send_replace(true);
    let tasks = &mut background.tasks;
    let drained = async {
        while connections.join_next().await.is_some() {}
        while tasks.join_next().await.is_some() {}
        while after.join_next().await.is_some() {}
    };
    let raced = first(drained, tokio::time::sleep(grace)).await;
    match raced {
        Raced::One(()) => notes.write(Level::Info, "stopped"),
        Raced::Other(()) => notes.write(
            Level::Warning,
            &format!(
                "stopped after {} ms of grace, cutting connections: {}, and jobs and polls: {}",
                grace.as_millis(),
                connections.len(),
                background.tasks.len()
            ),
        ),
    }
    connections.abort_all();
    background.tasks.abort_all();
    after.abort_all();
    // The process ends once this is done, so what is held is done now,
    // whether the work under way was done or cut.
    let last = first(answered(&app, Then::Stops, notes), tokio::time::sleep(LAST)).await;
    if let Raced::Other(()) = last {
        notes.write(
            Level::Warning,
            &format!(
                "the work after the answers was cut after {} ms",
                LAST.as_millis()
            ),
        );
    }
}

/// Whether `error` is a connection its own client gave up on before it was
/// accepted, which says nothing of the next one: a listener that rested
/// after it would be deaf for as long as a client cared to keep it so.
fn given_up(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::ConnectionAborted
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::Interrupted
    )
}

/// Does the work `app` does once it has answered, as each [`AFTERWARDS`]
/// passes, until `told` says the process stops: what is due by then, as
/// the process goes on.
///
/// The work is asked for on a timer, not after each answer, so a process
/// that answers many requests at once sends what they kept together; and
/// once more as the process stops, by [`serve`], for all that is held.
async fn afterwards<C: Send + Sync + 'static, K: Hold>(
    app: Arc<App<C, K>>,
    told: watch::Receiver<bool>,
    notes: Notes,
) {
    let mut stop = pin!(stopped(told));
    loop {
        if let Raced::One(()) = first(stop.as_mut(), tokio::time::sleep(AFTERWARDS)).await {
            return;
        }
        answered(&app, Then::Runs, &notes).await;
    }
}

/// Does the work `app` does once it has answered, `then` saying whether the
/// process goes on, as a task of its own: work that panics ends itself
/// alone, and is noted, and the next is asked for all the same. The work
/// is asked for inside the task too, as what asks for it is a feature
/// crate's code.
async fn answered<C: Send + Sync + 'static, K: Hold>(
    app: &Arc<App<C, K>>,
    then: Then,
    notes: &Notes,
) {
    let app = Arc::clone(app);
    let done = isolated(async move {
        if let Some(work) = app.afterwards(then) {
            work.await;
        }
    })
    .await;
    if done.is_none() {
        notes.write(
            Level::Error,
            "the work after the answers stopped with a panic",
        );
    }
}

/// What serves a connection: HTTP/1.1 or HTTP/2, as the connection's first
/// bytes say, each on tokio's timer, so that a client that never finishes
/// its request's head is let go of after `hyper`'s thirty seconds.
fn builder() -> Builder<TokioExecutor> {
    let mut builder = Builder::new(TokioExecutor::new());
    builder.http1().timer(hyper_util::rt::TokioTimer::new());
    builder.http2().timer(hyper_util::rt::TokioTimer::new());
    builder
}

/// Done once the process is told to stop: by `SIGTERM`, as a container's
/// orchestrator tells it, or `SIGINT`, as ctrl-c does.
///
/// The signals are listened for from the moment this is called, so a
/// signal sent before the answer is awaited is not lost, and the process
/// is not ended by it.
///
/// # Errors
///
/// Where the operating system will not let the process listen for them.
#[cfg(unix)]
pub(crate) fn signalled() -> io::Result<impl Future<Output = ()> + Send> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    Ok(async move {
        first(terminate.recv(), interrupt.recv()).await;
    })
}

/// Done once the process is told to stop by ctrl-c, the one signal every
/// platform has.
///
/// # Errors
///
/// None here: ctrl-c is listened for once this is awaited.
#[cfg(not(unix))]
pub(crate) fn signalled() -> io::Result<impl Future<Output = ()> + Send> {
    Ok(async {
        tokio::signal::ctrl_c().await.ok();
    })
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
