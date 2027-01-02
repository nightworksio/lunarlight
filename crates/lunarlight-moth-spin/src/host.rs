//! What the host hands an application to build itself over: its
//! configuration, its database, its outbound HTTP, its key-value stores,
//! its files in a bucket, its clock and its randomness.
//! This file compiles only for a component.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use lunarlight_clock::SystemClock;
use lunarlight_egress::{Egress, HostedError, NoResolver, Policy};
use lunarlight_egress_wasi::WasiHttp;
use lunarlight_files::ObjectsError;
use lunarlight_files_s3::{Bucket, Credentials, S3Files};
use lunarlight_http::Http;
use lunarlight_log::{Log, LogForm, LogLines};
use lunarlight_moth::App;
use lunarlight_queue::{KvQueue, NoVisibility, SqlQueue};
use lunarlight_rand::SystemRandom;
use lunarlight_store::{CurrentSql, StoreError};
use lunarlight_store_spin::{Spin, SpinKv, SpinPostgres, SpinPostgresSql, SpinSql, SpinSqlite};

use crate::config::{Backend, Config};
use crate::start::{Handed, laid_out};

/// The database a component keeps its state in, whichever its
/// configuration names: Spin's SQLite or a Postgres server. Neither answers
/// what was there before the last write, so a key-value store over it signs
/// people in and runs workflows.
pub type HostSql = CurrentSql;

/// The queue a component sends its messages to: a table of its database.
pub type HostQueue = SqlQueue<HostSql, SystemClock>;

/// A queue a component keeps in a key-value store of Spin's.
pub type HostKvQueue = KvQueue<SpinKv<Spin, SystemRandom>, SystemClock>;

/// What a component's host hands its application, once for each request
/// and each tick: Spin makes a new instance of the component for each.
pub struct Host {
    config: Config,
    sql: HostSql,
    /// The queues the application was handed, which a tick polls.
    handed: Mutex<Handed>,
}

/// Its configuration, which shows no address.
impl fmt::Debug for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Host")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl Host {
    /// The host of a component that `config` describes, which the
    /// application made: nothing of the environment is read here.
    pub(crate) fn open(config: Config) -> Self {
        let sql = match &config.backend {
            Backend::Sqlite { label, busy } => {
                CurrentSql::new(SpinSql::new(SpinSqlite::new(label), *busy))
            }
            Backend::Postgres { address, roots } => {
                let server = SpinPostgres::new(address);
                let server = match roots {
                    Some(roots) => server.trusting(roots.clone()),
                    None => server,
                };
                CurrentSql::new(SpinPostgresSql::new(server))
            }
        };
        Self {
            config,
            sql,
            handed: Mutex::new(Handed::default()),
        }
    }

    /// How the component is run.
    #[must_use]
    pub const fn config(&self) -> &Config {
        &self.config
    }

    /// The database the component keeps its state in: the application's
    /// own tables beside its queues' and its jobs'.
    #[must_use]
    pub fn sql(&self) -> HostSql {
        self.sql.clone()
    }

    /// A client of outbound HTTP that sends what `policy` allows, through
    /// Spin, which sends only to what the component's manifest names under
    /// `allowed_outbound_hosts`. A component that sends to URLs anybody else
    /// may choose names no host there that is internal, and not Spin's own
    /// `*.spin.internal`.
    ///
    /// # Errors
    ///
    /// When `policy` asks what Spin cannot keep, as [`HostedError`] says.
    pub fn egress(&self, policy: Policy) -> Result<Egress<WasiHttp, NoResolver>, HostedError> {
        lunarlight_egress_wasi::client(policy)
    }

    /// The key-value store of Spin's labelled `label`, which the
    /// component's manifest names under `key_value_stores`: `default` is
    /// Spin's own.
    ///
    /// # Errors
    ///
    /// When Spin has no such store, or does not give it to the component.
    pub fn kv(&self, label: &str) -> Result<SpinKv<Spin, SystemRandom>, StoreError> {
        Ok(SpinKv::new(Spin::open(label)?, SystemRandom))
    }

    /// The files kept in `bucket`, a bucket of S3's or of a service that
    /// speaks its API, behind the kit's files port, signed with
    /// `credentials` and sent through `http`: Spin has no store of files a
    /// component keeps, and reaches one only over outbound HTTP.
    ///
    /// `http` is a client of [`egress`](Self::egress), and the bucket's host
    /// one the manifest names under `allowed_outbound_hosts`. The
    /// credentials are the component's to read, as from its environment.
    ///
    /// # Errors
    ///
    /// [`ObjectsError`] where the bucket's region is not the name of one,
    /// its endpoint is no base URL of a host, or its name is not one S3
    /// gives a bucket.
    pub fn files<H: Http>(
        &self,
        bucket: &Bucket,
        credentials: Credentials,
        http: H,
    ) -> Result<S3Files<H, SystemClock>, ObjectsError> {
        lunarlight_files_s3::files(bucket, credentials, http, SystemClock)
    }

    /// The queue the component sends to: the table `lunarlight_queue` of
    /// its database, which its consumers are handed from at each tick of
    /// Spin's cron trigger. The application's start makes the table where
    /// it is not made.
    ///
    /// # Errors
    ///
    /// Where the configuration's polling claims a message for no while, as
    /// [`NoVisibility`] says.
    pub fn queue(&self) -> Result<HostQueue, NoVisibility> {
        let claims = self.config.polling.claims;
        let queue = SqlQueue::new(self.sql(), SystemClock, claims.visibility)?;
        self.handing(|handed| handed.table = true);
        Ok(queue.batch(claims.batch).remembering(claims.remembered))
    }

    /// The queue the component keeps in the key-value store of Spin's labelled
    /// `label`, for one with no database of its own: a tick of Spin's cron
    /// trigger hands its messages to their consumers, and leaves the table
    /// alone unless [`queue`](Self::queue) was asked for as well. It is asked
    /// for once for each store, as each it hands out is polled.
    ///
    /// Spin answers the names of a store's keys all at once, so each poll reads
    /// every name the store holds in one call. Of the values it reads those of
    /// the messages it claims and a batch it looks over, as `lunarlight_queue`'s
    /// `KvQueue` says.
    ///
    /// # Errors
    ///
    /// Where Spin has no such store or does not give it to the component, and
    /// where the configuration's polling claims a message for no while.
    pub fn kv_queue(&self, label: &str) -> Result<Arc<HostKvQueue>, StoreError> {
        let claims = self.config.polling.claims;
        let queue = KvQueue::new(self.kv(label)?, SystemClock, claims.visibility);
        let queue = queue.map_err(StoreError::refused)?.batch(claims.batch);
        let queue = Arc::new(queue.remembering(claims.remembered));
        let other = Arc::clone(&queue);
        self.handing(|handed| handed.others.push(other));
        Ok(queue)
    }

    /// What `with` makes of the queues the application was handed. Nothing
    /// panics while it holds the lock.
    pub(crate) fn handing<T>(&self, with: impl FnOnce(&mut Handed) -> T) -> T {
        with(&mut self.handed.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The clock of the machine the component runs on.
    #[must_use]
    pub const fn clock(&self) -> SystemClock {
        SystemClock
    }

    /// Randomness from the machine the component runs on, through WASI.
    #[must_use]
    pub const fn random(&self) -> SystemRandom {
        SystemRandom
    }

    /// A sink for the application's lines that writes each to the
    /// component's standard error, which Spin keeps in its log, as an object
    /// of JSON on a line of its own, for whatever gathers that log to read
    /// its fields. Each has passed through the application's redactor by
    /// then.
    ///
    /// An application read by a person takes
    /// `LogLines::stderr(LogForm::Text)` in its place.
    #[must_use]
    pub fn log(&self) -> impl Log + 'static {
        LogLines::stderr(LogForm::Json)
    }

    /// `app`, with what every host of components adds before it starts, its
    /// randomness for request ids and its clock for the log, and with the
    /// making of the queues' table where it consumes a queue or was handed
    /// one to send to.
    pub(crate) fn readied<C: Send + Sync + 'static>(&self, app: App<C>) -> App<C> {
        let visibility = self.config.polling.claims.visibility;
        let app = lunarlight_moth_wasi_http::readied(app);
        self.handing(|handed| laid_out(app, handed, self.sql(), visibility))
    }
}
