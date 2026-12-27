//! A native process that serves an application and opens nothing for it.

use std::fmt;
use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_clock::SystemClock;
use lunarlight_moth::{App, Hold, Level, Line, Runs};
use lunarlight_moth_queue::{AppQueues as _, Consumers};
use lunarlight_queue::{Backlog, DynBacklog};
use lunarlight_rand::SystemRandom;
use lunarlight_redact::Redactor;
use tokio::net::TcpListener;
use tokio::sync::watch;

use crate::connections::{Connections, GRACE, Terms};
#[cfg(feature = "tls")]
use crate::doors::Serves;
use crate::doors::{Beside, Opening};
use crate::error::HostError;
use crate::jobs;
use crate::notes::Notes;
use crate::polling;
use crate::serve::{self, Background};
use crate::task::stopped;
use crate::timer::TokioTimer;
#[cfg(feature = "tls")]
use crate::tls::Tls;

/// The line a server writes as it starts over queues a stop empties.
const FORGETS: &str = "the queues are kept in memory: a stop loses every message they hold, those set aside among them";

/// A native process that serves an application and opens nothing for it: no
/// database, no egress and no queue but the one it is [handed](Self::queue).
///
/// It serves a request, a stream, a WebSocket and a scheduled job as a
/// `Host` does, its connections held by the same [`Connections`]. What the
/// application's context holds is the application's to make.
///
/// ```no_run
/// use lunarlight_moth::App;
/// use lunarlight_moth_tokio::{Server, listen_address};
/// use lunarlight_secret::EnvSecrets;
/// use lunarlight_settings::Reader;
///
/// #[tokio::main(flavor = "current_thread")]
/// async fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let secrets = EnvSecrets::from_env();
///     let mut from = Reader::new(&secrets);
///     let listen = listen_address(&mut from).await;
///     let listen = from.finish(|| listen)?;
///     let app = App::new(()).get("/hello", || async { "hello" })?;
///     Server::new().serve(app, listen).await?;
///     Ok(())
/// }
/// ```
pub struct Server {
    terms: Terms,
    /// What it polls, and how long it waits after a poll that found little.
    queue: Option<(Arc<dyn DynBacklog + Send>, Duration)>,
    /// What it serves through its listeners.
    opening: Opening,
    notes: Notes,
}

/// How it holds its connections, and how long it gives them as it stops.
impl fmt::Debug for Server {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Server")
            .field("connections", &self.terms.connections)
            .field("grace", &self.terms.grace)
            .finish_non_exhaustive()
    }
}

impl Default for Server {
    fn default() -> Self {
        Self::new()
    }
}

impl Server {
    /// A server that holds its connections as [`Connections::new`] says,
    /// gives its work twenty seconds to finish as it stops, and writes what
    /// it says of itself to the process's standard error.
    #[must_use]
    pub fn new() -> Self {
        Self {
            terms: Terms {
                connections: Connections::new(),
                grace: GRACE,
            },
            queue: None,
            opening: Opening::new(),
            notes: Notes::new(),
        }
    }

    /// The same, holding its connections as `connections` says.
    #[must_use]
    pub fn connections(mut self, connections: Connections) -> Self {
        self.terms.connections = connections;
        self
    }

    /// The same, serving the application over `tls` on the address it is told,
    /// for a process clients reach with no proxy in front. A listener
    /// [beside it](Self::beside) says for itself how it is served.
    #[cfg(feature = "tls")]
    #[must_use]
    pub fn tls(mut self, tls: Tls) -> Self {
        self.opening.first = Serves::Tls(tls);
        self
    }

    /// The same, serving what `beside` says on a listener of its own as well:
    /// the application in plain text, a redirect to TLS, or the health routes
    /// alone. It is called once for each.
    #[must_use]
    pub fn beside(mut self, beside: Beside) -> Self {
        self.opening.beside.push(beside);
        self
    }

    /// The same, giving the requests in flight and a scheduled job that is
    /// running `grace` to finish once it is told to stop, before they are
    /// cut. What the application keeps to do once it has answered is done
    /// after, for what is left of `grace` and five seconds more.
    #[must_use]
    pub fn grace(mut self, grace: Duration) -> Self {
        self.terms.grace = grace;
        self
    }

    /// The same, polling `queue` for the messages of the queues the
    /// application consumes, at once again where a poll took a whole batch and
    /// after `pause` otherwise. The application sends with a clone of it that
    /// its context holds.
    ///
    /// It is a queue in a key-value store the program opened, or one in its
    /// memory, whose messages a stop loses: a line at `warning` says so as the
    /// server starts.
    ///
    /// ```
    /// use std::sync::Arc;
    /// use std::time::Duration;
    ///
    /// use lunarlight_clock::SystemClock;
    /// use lunarlight_moth_tokio::Server;
    /// use lunarlight_queue::KvQueue;
    ///
    /// let queue = KvQueue::in_memory(SystemClock, Duration::from_secs(60))?;
    /// let server = Server::new().queue(Arc::new(queue), Duration::from_secs(1));
    /// # drop(server);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn queue<B: Backlog + Send + 'static>(mut self, queue: Arc<B>, pause: Duration) -> Self {
        let queue: Arc<dyn DynBacklog + Send> = queue;
        self.queue = Some((queue, pause));
        self
    }

    /// The same, writing what it says of itself to `sink`, each a line as
    /// `lunarlight_moth`'s `host_line` writes one.
    #[must_use]
    pub fn notes(mut self, sink: impl Fn(&Line) + Send + Sync + 'static) -> Self {
        self.notes.sink = Arc::new(sink);
        self
    }

    /// The same, passing what it says of itself through `redactor`: the one
    /// the application's lines pass through, which knows the secrets it
    /// holds.
    #[must_use]
    pub fn redactor(mut self, redactor: Redactor) -> Self {
        self.notes.redactor = Some(redactor);
        self
    }

    /// Serves `app` on `listen` until the process is told to stop, by
    /// `SIGTERM` or ctrl-c, as [`Server::serve_on`] says.
    ///
    /// The signals are listened for before the address is, so a process
    /// that is listening is one a signal stops rather than ends.
    ///
    /// # Errors
    ///
    /// [`HostError::Signal`] where the signals cannot be listened for,
    /// [`HostError::Bind`] where the address cannot be, and as
    /// [`Server::serve_on`] says.
    pub async fn serve<C: Send + Sync + 'static, K: Hold>(
        self,
        app: App<C, K>,
        listen: SocketAddr,
    ) -> Result<(), HostError> {
        let (listener, signalled) = serve::bound(listen).await?;
        self.serve_on(app, listener, signalled).await
    }

    /// Serves `app` on the connections `listener` accepts until `stop` is
    /// done.
    ///
    /// The application is given this machine's source of random bytes for
    /// its requests' ids and started, its start steps run; its scheduled
    /// jobs are fired at the instants their schedules fire; the queue the
    /// server was handed is polled and each message handed to its consumer;
    /// and each connection is served as [`Connections`] says. Once `stop` is
    /// done, no connection is accepted, no job or poll begins, and what is under way
    /// is given its grace. The process's panics are written where the
    /// server's lines are, through the application's redactor, once it
    /// started.
    ///
    /// # Errors
    ///
    /// [`HostError::Bind`] and [`HostError::Start`] where a listener
    /// [beside it](Self::beside) cannot be listened on, or its application does
    /// not start. [`HostError::Start`] where the application did not start, one that
    /// consumes a queue among them where the server was handed none to poll: a
    /// consumer nothing is handed to would be found out by the messages that
    /// pile up. Nothing is served then.
    pub async fn serve_on<C: Send + Sync + 'static, K: Hold>(
        self,
        app: App<C, K>,
        listener: TcpListener,
        stop: impl Future<Output = ()>,
    ) -> Result<(), HostError> {
        let Self {
            terms,
            queue,
            opening,
            notes,
        } = self;
        let doors = opening
            .opened(listener, terms.connections.protocols)
            .await?;
        let app = app.random(SystemRandom).clock(SystemClock);
        let mut runs = Runs::nothing().jobs().afterwards().streams();
        if let Some((queue, _)) = &queue {
            runs = runs.feature::<Consumers>();
            if !queue.lasts() {
                notes.write(Level::Warning, FORGETS);
            }
        }
        let mut app = app.start(runs).await.map_err(HostError::Start)?;
        notes.panics(&app);
        let queues = app.take_queues();
        let app = Arc::new(app);
        let (stopping, told) = watch::channel(false);
        let mut tasks = jobs::spawned(&app, &told, &notes);
        if let (Some((queue, pause)), Some(queues)) = (queue, queues) {
            let (told, notes) = (told.clone(), notes.clone());
            tasks.spawn(async move {
                let queues = Arc::new(queues);
                polling::poll(queue, queues, &TokioTimer, pause, stopped(told), &notes).await;
            });
        }
        let background = Background { tasks, stopping };
        serve::listening(app, doors, stop, background, terms, &notes).await;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
