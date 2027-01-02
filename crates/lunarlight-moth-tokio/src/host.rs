//! A native process: what it opens, what it hands an application, and how
//! it serves one.

use std::fmt;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_clock::{Clock as _, SystemClock};
use lunarlight_egress::Egress;
use lunarlight_egress_reqwest::ReqwestHttp;
use lunarlight_egress_tokio::{SystemResolver, TokioDialer};
use lunarlight_files_std::Directory;
use lunarlight_ledger::Ledger;
use lunarlight_log::Line;
use lunarlight_moth::{App, Hold, Runs};
use lunarlight_moth_queue::{AppQueues as _, Consumers};
use lunarlight_queue::SqlQueue;
use lunarlight_rand::SystemRandom;
use lunarlight_redact::Redactor;
use lunarlight_store::SqlKv;
use tokio::net::TcpListener;
use tokio::sync::watch;

#[cfg(feature = "tls")]
use lunarlight_moth_hyper::Tls;
use lunarlight_moth_hyper::jobs::{self, Jobs};
use lunarlight_moth_hyper::serve::{self, Background};
use lunarlight_moth_hyper::task::stopped;
use lunarlight_moth_hyper::{Beside, HostError, Notes, Opening, Terms, TokioTimer, polling};

use crate::config::Config;
use crate::files::TokioFiles;
use crate::store::Store;
use crate::turns::Shared;

/// The requests an application sends, through `lunarlight-egress-reqwest`,
/// each held to the configuration's egress policy.
pub type HttpEgress = Egress<ReqwestHttp, SystemResolver>;

/// The connections an application makes, a stream or a WebSocket, through
/// `lunarlight-egress-tokio`, each held to the configuration's egress
/// policy.
pub type SocketEgress = Egress<TokioDialer, SystemResolver>;

/// The queues of a native process: a table of its database.
pub type TableQueue = SqlQueue<Store, SystemClock>;

/// A native process, opened: its database, its egress, its clock and its
/// randomness, and the queues it polls.
///
/// An application's context is made of what it hands out, the application
/// is built over that context, and [`Host::serve`] runs it, its scheduled
/// jobs and the consumers of its queues among it.
pub struct Host {
    config: Config,
    store: Store,
    http: HttpEgress,
    sockets: SocketEgress,
    queue: Arc<TableQueue>,
    /// Whether the application was handed the queue, whose table its start
    /// then lays out.
    queued: AtomicBool,
    /// What it serves through its listeners.
    opening: Opening,
    notes: Notes,
}

/// What it listens on and its database's dialect: the rest is
/// configuration that may hold a password.
impl fmt::Debug for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Host")
            .field("listen", &self.config.listen)
            .field("store", &self.store)
            .finish_non_exhaustive()
    }
}

impl Host {
    /// The process `config` describes: its egress built from the policy,
    /// and its database opened.
    ///
    /// # Errors
    ///
    /// [`HostError::Egress`] where the policy cannot be built into a client,
    /// [`HostError::Store`] where the database cannot be opened, and
    /// [`HostError::Visibility`] where its queues' messages would be claimed
    /// for less than a millisecond.
    pub async fn open(config: Config) -> Result<Self, HostError> {
        let http =
            lunarlight_egress_reqwest::client(config.egress.clone()).map_err(HostError::Egress)?;
        let sockets =
            lunarlight_egress_tokio::client(config.egress.clone()).map_err(HostError::Egress)?;
        let store = Store::open(&config.backend)
            .await
            .map_err(HostError::Store)?;
        let claims = config.polling.claims;
        let queue = SqlQueue::new(store.clone(), SystemClock, claims.visibility)
            .map_err(HostError::Visibility)?
            .batch(claims.batch)
            .remembering(claims.remembered);
        Ok(Self {
            config,
            store,
            http,
            sockets,
            queue: Arc::new(queue),
            queued: AtomicBool::new(false),
            opening: Opening::new(),
            notes: Notes::new(),
        })
    }

    /// How it runs.
    #[must_use]
    pub const fn config(&self) -> &Config {
        &self.config
    }

    /// Its database, behind the store's `Sql` port: what `lunarlight-sql`
    /// runs an application's statements and migrations over.
    #[must_use]
    pub fn store(&self) -> Store {
        self.store.clone()
    }

    /// The key-value store `name` of its database, behind the store's `Kv`
    /// port, kept in the table `lunarlight_kv`.
    ///
    /// Nothing is asked of the database until it is used; its `lay_out`
    /// makes the table, which an application runs as it starts:
    /// `app.starting("kv", async move { kv.lay_out().await })`. The store
    /// a migration's leases are kept in is laid out with `moth-sql`'s
    /// `before_migrations` instead, so the `migrate` commands lay it out
    /// too.
    #[must_use]
    pub fn kv(&self, name: impl Into<String>) -> SqlKv<Store> {
        SqlKv::new(self.store.clone(), name)
    }

    /// The requests an application sends, held to the configuration's
    /// egress policy.
    #[must_use]
    pub fn http(&self) -> HttpEgress {
        self.http.clone()
    }

    /// The connections an application makes, held to the configuration's
    /// egress policy.
    #[must_use]
    pub fn sockets(&self) -> SocketEgress {
        self.sockets.clone()
    }

    /// Its queues, a table of its database: what an application sends a
    /// message with, as a `lunarlight_queue::Sender`, and what lists,
    /// takes up again and lets go of the messages set aside. The consumers
    /// the application added with `lunarlight_moth_queue::AppQueues` are
    /// handed each message as it serves. The application's start lays
    /// its table out.
    #[must_use]
    pub fn queue(&self) -> Arc<TableQueue> {
        self.queued.store(true, Ordering::Relaxed);
        Arc::clone(&self.queue)
    }

    /// The files below `root`, a directory of the machine, behind the
    /// kit's files port: `lunarlight-files-std`'s, which follows no link on
    /// the way and lands each write whole, each call done on tokio's
    /// threads for blocking work. A file too large to be held whole is written
    /// to it a piece at a time, as a `StagedFiles`.
    ///
    /// The directory is reached as it is named, and nothing is asked of it
    /// until a file is: a write makes the directories on the way where its
    /// `Kept` says so.
    ///
    /// An application that writes files in pieces says who it is with
    /// [`TokioFiles::writing_as`], so that a sweep tells what a crash of its
    /// own left from what another program is writing.
    #[must_use]
    pub fn files(&self, root: impl Into<PathBuf>) -> TokioFiles {
        TokioFiles::new(Directory::new(root))
    }

    /// Its clock: the machine's.
    #[must_use]
    pub const fn clock(&self) -> SystemClock {
        SystemClock
    }

    /// Its source of random bytes: the operating system's, which every new
    /// request's id is drawn from.
    #[must_use]
    pub const fn random(&self) -> SystemRandom {
        SystemRandom
    }

    /// Its timer: tokio's.
    #[must_use]
    pub const fn timer(&self) -> TokioTimer {
        TokioTimer
    }

    /// The same, serving the application over `tls` on the address it is told,
    /// for a process clients reach with no proxy in front. A listener
    /// [beside it](Self::beside) says for itself how it is served.
    #[cfg(feature = "tls")]
    #[must_use]
    pub fn tls(mut self, tls: Tls) -> Self {
        self.opening.tls(tls);
        self
    }

    /// The same, serving what `beside` says on a listener of its own as well:
    /// the application in plain text, a redirect to TLS, or the health routes
    /// alone. It is called once for each.
    #[must_use]
    pub fn beside(mut self, beside: Beside) -> Self {
        self.opening.beside(beside);
        self
    }

    /// The same, writing what it says of itself to `sink` rather than to
    /// the process's standard error, each a line as `lunarlight_moth`'s
    /// `host_line` writes one.
    #[must_use]
    pub fn notes(mut self, sink: impl Fn(&Line) + Send + Sync + 'static) -> Self {
        self.notes.sink = Arc::new(sink);
        self
    }

    /// The same, passing what it says of itself through `redactor`: the
    /// one the application's lines pass through, which knows the secrets it
    /// holds.
    #[must_use]
    pub fn redactor(mut self, redactor: Redactor) -> Self {
        self.notes.redactor = Some(redactor);
        self
    }

    /// Serves `app` on the configuration's address until the process is
    /// told to stop, by `SIGTERM` or ctrl-c, as [`Host::serve_on`] says.
    ///
    /// The signals are listened for before the address is, so a process
    /// that is listening is one a signal stops rather than ends.
    ///
    /// # Errors
    ///
    /// [`HostError::Signal`] where the signals cannot be listened for,
    /// [`HostError::Bind`] where the address cannot be, and as
    /// [`Host::serve_on`] says.
    pub async fn serve<C: Send + Sync + 'static, K: Hold>(
        self,
        app: App<C, K>,
    ) -> Result<(), HostError> {
        let (listener, signalled) = serve::bound(self.config.listen).await?;
        self.serve_on(app, listener, signalled).await
    }

    /// Serves `app` on the connections `listener` accepts until `stop` is
    /// done.
    ///
    /// First the application is given this process's source of random bytes
    /// for its requests' ids and started: its start steps run, then one that
    /// lays out `lunarlight-ledger`'s tables of the scheduled jobs and writes
    /// in each job of a schedule it does not know, where the application has
    /// any job, and the last lays the queues' table out where it consumes a
    /// queue or was handed one to send to. From then on each panic of the
    /// process is written where the host's lines are, through the
    /// application's redactor.
    ///
    /// Then each of its scheduled jobs is fired at the instants its schedule
    /// fires, by one of the processes that share its database, as the ledger
    /// claims each run. A job an answer or a job wakes is run at its instant:
    /// the wake is held in the ledger before the answer is sent, so one of
    /// those processes runs it, whichever lives until then. Its queues are polled and each message handed to its
    /// consumer, and each connection is served as the configuration's
    /// `connections` say, in plain text unless the host was given its TLS.
    /// Each request's body is read within the application's limit and the
    /// request handed to `App::answer`. A stream of events is written as
    /// its publishers hand it events, and a request upgraded to a
    /// WebSocket is served on over its connection in HTTP/1.1: a client
    /// in HTTP/2 opens one over a connection of HTTP/1.1, as a browser
    /// does where a server offers no WebSocket over HTTP/2.
    ///
    /// Once `stop` is done, no connection is accepted, no job or poll
    /// begins, and the requests, the jobs and the poll under way are given
    /// the configuration's grace to finish before they are cut. What the
    /// application keeps to do once it has answered is done after, for what
    /// is left of the grace and five seconds more. It answers once that is
    /// done or cut.
    ///
    /// # Errors
    ///
    /// [`HostError::Bind`] and [`HostError::Start`] where a listener
    /// [beside it](Self::beside) cannot be listened on, or its application does
    /// not start. [`HostError::Start`] where the application did not start, a step
    /// that laid the ledger's or the queues' table out among those it names,
    /// and workflows it keeps for a host that has some, as this one has none;
    /// nothing is served then.
    pub async fn serve_on<C: Send + Sync + 'static, K: Hold>(
        self,
        app: App<C, K>,
        listener: TcpListener,
        stop: impl Future<Output = ()>,
    ) -> Result<(), HostError> {
        let Self {
            config,
            store,
            queue,
            queued,
            opening,
            notes,
            ..
        } = self;
        let doors = opening
            .opened(listener, config.connections.protocols)
            .await?;
        let mut app = app.random(SystemRandom).clock(SystemClock);
        if let Some(proxies) = config.proxies {
            app = app.trusting(proxies);
        }
        let ledger = Ledger::new(store);
        let names: Vec<String> = app.jobs().map(|(name, _)| name.to_owned()).collect();
        if !names.is_empty() || app.moments().next().is_some() {
            let ledger = ledger.clone();
            app = app.starting("the table of the scheduled jobs", async move {
                ledger.lay_out().await?;
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                ledger.meet(&names, SystemClock.now()).await
            });
        }
        if app.queues().is_some() || queued.into_inner() {
            let table = Arc::clone(&queue);
            app = app.starting("the queues' table", async move { table.lay_out().await });
        }
        let runs = Runs::nothing()
            .jobs()
            .afterwards()
            .streams()
            .feature::<Consumers>();
        let mut app = app.start(runs).await.map_err(HostError::Start)?;
        notes.panics(&app);
        // The consumers are read once, as the host sets up: the
        // application answers no request with them.
        let queues = app.take_queues();
        let app = Arc::new(app);
        let (stopping, told) = watch::channel(false);
        let shared = Arc::new(Shared(ledger));
        let Jobs { mut tasks, wakes } = jobs::spawned_by(&app, &shared, &told, &notes);
        if let Some(queues) = queues {
            let (told, notes) = (told.clone(), notes.clone());
            let pause = config.polling.pause;
            tasks.spawn(async move {
                let queues = Arc::new(queues);
                polling::poll(queue, queues, &TokioTimer, pause, stopped(told), &notes).await;
            });
        }
        let background = Background {
            tasks,
            stopping,
            wakes,
        };
        let terms = Terms {
            connections: config.connections,
            grace: config.grace,
        };
        serve::listening(app, doors, stop, background, terms, &notes).await;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
