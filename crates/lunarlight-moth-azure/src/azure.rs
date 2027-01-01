//! The custom handler the Functions host starts and forwards to: the
//! application served on the port it is told, with the invocations of its
//! triggers taken ahead of it.

use std::fmt;
use std::future::Future;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use lunarlight_clock::SystemClock;
use lunarlight_moth::{App, Hold, Line, Runs};
use lunarlight_moth_hyper::jobs::{self, Jobs};
use lunarlight_moth_hyper::serve::{self, Background};
use lunarlight_moth_hyper::{Connections, GRACE, HostError, Notes, Opening, Terms};
use lunarlight_moth_queue::{AppQueues as _, Consumers};
use lunarlight_rand::SystemRandom;
use lunarlight_redact::Redactor;
use lunarlight_secret::Secrets;
use lunarlight_settings::{Fault, Reader};
use tokio::net::TcpListener;
use tokio::sync::watch;

use crate::invocations::Invocations;

/// The setting the Functions host names the port it forwards to in.
pub const PORT: &str = "FUNCTIONS_CUSTOMHANDLER_PORT";

/// Where the handler listens, asked of `from`, the reader of its settings:
/// the port [`PORT`] names, on this machine alone, as the Functions host
/// that forwards to it runs beside it.
///
/// # Errors
///
/// The [`Fault`] where `PORT` is not set or is no port, which the reader
/// keeps.
pub async fn handler_address<S: Secrets + ?Sized>(
    from: &mut Reader<'_, S>,
) -> Result<SocketAddr, Fault> {
    let port = from.needed::<u16>(PORT).await?;
    Ok(SocketAddr::new(Ipv4Addr::LOCALHOST.into(), port))
}

/// The custom handler of a Function app: a native process that serves an
/// application on the port the Functions host forwards to, and runs its
/// functions' triggers.
///
/// - **An HTTP trigger** is forwarded as its client sent it, where
///   `host.json` sets `enableForwardingHttpRequest`, and the application
///   answers it, as a native process answers one.
/// - **A timer trigger** fires the application's job of the function's
///   name, handed the instant its own schedule was due at nearest to the
///   invocation.
/// - **A queue's trigger** hands its message to the consumer of the queue
///   of the function's name, and sets it aside through the output
///   [`ASIDE`](crate::ASIDE) where the consumer says so.
///
/// The process opens nothing: what the application's context holds is the
/// application's to make. It fires no job at its schedule's instants, as each
/// is the timer's, and polls no queue, as each message is the trigger's.
///
/// A job an answer or a job wakes, a [`Wake`](lunarlight_moth::Wake), is run
/// at its instant in the process, which the platform keeps for as long as it
/// likes: one whose instant is further off than that is not run, and one that
/// must be is a timer's function. A run its timer asks for may overlap one a
/// wake began.
///
/// ```no_run
/// use lunarlight_moth::App;
/// use lunarlight_moth_azure::{Azure, handler_address};
/// use lunarlight_secret::EnvSecrets;
/// use lunarlight_settings::Reader;
///
/// #[tokio::main(flavor = "current_thread")]
/// async fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let secrets = EnvSecrets::from_env();
///     let mut from = Reader::new(&secrets);
///     let listen = handler_address(&mut from).await;
///     let listen = from.finish(|| listen)?;
///     let app = App::new(()).get("/api/hello", || async { "hello" })?;
///     Azure::new().serve(app, listen).await?;
///     Ok(())
/// }
/// ```
pub struct Azure {
    terms: Terms,
    notes: Notes,
}

/// How it holds its connections, and how long it gives them as it stops.
impl fmt::Debug for Azure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Azure")
            .field("connections", &self.terms.connections)
            .field("grace", &self.terms.grace)
            .finish_non_exhaustive()
    }
}

impl Default for Azure {
    fn default() -> Self {
        Self::new()
    }
}

impl Azure {
    /// A handler that holds its connections as [`Connections::new`] says,
    /// gives its work twenty seconds to finish as it stops, and writes what
    /// it says of itself to the process's standard error, which the
    /// Functions host keeps in its log.
    #[must_use]
    pub fn new() -> Self {
        Self {
            terms: Terms {
                connections: Connections::new(),
                grace: GRACE,
            },
            notes: Notes::new(),
        }
    }

    /// The same, holding its connections as `connections` says.
    #[must_use]
    pub fn connections(mut self, connections: Connections) -> Self {
        self.terms.connections = connections;
        self
    }

    /// The same, giving the requests and the invocations under way `grace`
    /// to finish once it is told to stop, before they are cut.
    #[must_use]
    pub fn grace(mut self, grace: Duration) -> Self {
        self.terms.grace = grace;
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
    /// `SIGTERM` or ctrl-c, as [`Azure::serve_on`] says.
    ///
    /// # Errors
    ///
    /// [`HostError::Signal`] where the signals cannot be listened for,
    /// [`HostError::Bind`] where the address cannot be, and as
    /// [`Azure::serve_on`] says.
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
    /// its requests' ids and started, its start steps run; the consumers
    /// it keeps are taken out of it for its queues' triggers. Each request
    /// is the application's, but an invocation of one of its functions: a
    /// `POST` to the path of a job's name or of a queue's it consumes. Once
    /// `stop` is done, no connection is accepted, and what is under way is
    /// given its grace.
    ///
    /// # Errors
    ///
    /// [`HostError::Start`] where the application did not start, one that
    /// keeps what a handler does not run among them, and nothing is served.
    pub async fn serve_on<C: Send + Sync + 'static, K: Hold>(
        self,
        app: App<C, K>,
        listener: TcpListener,
        stop: impl Future<Output = ()>,
    ) -> Result<(), HostError> {
        let Self { terms, notes } = self;
        let app = app.random(SystemRandom).clock(SystemClock);
        let runs = Runs::nothing().jobs().afterwards().feature::<Consumers>();
        let mut app = app.start(runs).await.map_err(HostError::Start)?;
        notes.panics(&app);
        let queues = app.take_queues();
        let app = Arc::new(app);
        // Each job is fired by its timer, and each message handed over by its
        // queue's trigger, so what runs beside the connections is the jobs an
        // answer or a job wakes.
        let (stopping, told) = watch::channel(false);
        let Jobs { tasks, wakes } = jobs::woken(&app, &told, &notes);
        let invocations = Invocations::new(Arc::clone(&app), queues, wakes.clone(), notes.clone());
        let mut opening = Opening::new();
        opening.ahead(Arc::new(invocations));
        let doors = opening
            .opened(listener, terms.connections.protocols)
            .await?;
        let background = Background {
            tasks,
            stopping,
            wakes,
        };
        serve::listening(app, doors, stop, background, terms, &notes).await;
        Ok(())
    }
}
