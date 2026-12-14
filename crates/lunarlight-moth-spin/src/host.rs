//! What the host hands an application to build itself over: its
//! configuration, its secrets, its database, its outbound HTTP, its
//! key-value stores, its files in a bucket, its clock and its randomness.
//! This file compiles only for a component.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_clock::SystemClock;
use lunarlight_egress::{Egress, NoResolver, Policy, Unkept};
use lunarlight_egress_spin::SpinHttp;
use lunarlight_files::ObjectsError;
use lunarlight_files_s3::{Bucket, Credentials, S3Files, S3Objects};
use lunarlight_http::Http;
use lunarlight_moth::{App, Log};
use lunarlight_moth_queue::{AppQueues, NoVisibility, SqlQueue};
use lunarlight_rand::SystemRandom;
use lunarlight_secret::EnvSecrets;
use lunarlight_store::{DynSql, StoreError};
use lunarlight_store_spin::{Spin, SpinKv, SpinPostgres, SpinPostgresSql, SpinSql, SpinSqlite};

use crate::config::{Backend, Config};
use crate::run::run;

/// The database a component keeps its state in, whichever its
/// configuration names: Spin's SQLite or a Postgres server.
pub type HostSql = Arc<dyn DynSql + Send>;

/// The queue a component sends its messages to: a table of its database.
pub type HostQueue = SqlQueue<HostSql, SystemClock>;

/// What a component's host hands its application, once for each request
/// and each tick: Spin makes a new instance of the component for each.
pub struct Host {
    config: Config,
    secrets: EnvSecrets,
    sql: HostSql,
    /// Whether the application was handed a queue, whose table its start
    /// then makes.
    queued: AtomicBool,
}

/// Its configuration, which shows no address, and nothing of its secrets.
impl fmt::Debug for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Host")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl Host {
    /// The host of a component configured by its environment, as
    /// [`Config::from_secrets`] says, then by `configure`.
    ///
    /// What could not be read is answered in words of its own, which name
    /// a secret and never quote it.
    pub(crate) fn open(configure: fn(Config) -> Config) -> Result<Self, String> {
        let secrets = EnvSecrets::from_env();
        // The environment is read before the call answers, so nothing
        // waits; a configuration that did is not read.
        let config = run(Config::from_secrets(&secrets))
            .map_err(|stalled| stalled.to_string())?
            .map_err(|fault| fault.to_string())?;
        let config = configure(config);
        let sql: HostSql = match &config.backend {
            Backend::Sqlite { label, busy } => {
                Arc::new(SpinSql::new(SpinSqlite::new(label), *busy))
            }
            Backend::Postgres { address, roots } => {
                let server = SpinPostgres::new(address);
                let server = match roots {
                    Some(roots) => server.trusting(roots.clone()),
                    None => server,
                };
                Arc::new(SpinPostgresSql::new(server))
            }
        };
        Ok(Self {
            config,
            secrets,
            sql,
            queued: AtomicBool::new(false),
        })
    }

    /// How the component is run.
    #[must_use]
    pub const fn config(&self) -> &Config {
        &self.config
    }

    /// The component's secrets: its environment, which its manifest gives
    /// under `environment` and `spin up --env` adds to.
    #[must_use]
    pub const fn secrets(&self) -> &EnvSecrets {
        &self.secrets
    }

    /// The database the component keeps its state in: the application's
    /// own tables beside its queues' and its jobs'.
    #[must_use]
    pub fn sql(&self) -> HostSql {
        Arc::clone(&self.sql)
    }

    /// A client of outbound HTTP that sends what `policy` allows, through
    /// Spin, which sends only to what the component's manifest names under
    /// `allowed_outbound_hosts`.
    ///
    /// # Errors
    ///
    /// When `policy` asks what Spin cannot keep, as [`Unkept`] says.
    pub fn egress(&self, policy: Policy) -> Result<Egress<SpinHttp, NoResolver>, Unkept> {
        lunarlight_egress_spin::client(policy)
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
    /// credentials are the component's to read, from its
    /// [`secrets`](Self::secrets).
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
        let objects = S3Objects::new(bucket, credentials, http, SystemClock)?;
        Ok(S3Files::new(objects))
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
        let queue = SqlQueue::new(self.sql(), SystemClock, self.config.polling.visibility)?;
        self.queued.store(true, Ordering::Relaxed);
        Ok(queue.batch(self.config.polling.batch))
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
    /// component's standard error, which Spin keeps in its log. Each has
    /// passed through the application's redactor by then.
    #[must_use]
    pub fn log(&self) -> impl Log + 'static {
        crate::notes::standard_error
    }

    /// `app`, with what the host adds before it starts: its randomness for
    /// request ids, and the making of the queues' table where it consumes
    /// a queue or was handed one to send to.
    pub(crate) fn readied<C: Send + Sync + 'static>(&self, app: App<C>) -> App<C> {
        let app = app.random(SystemRandom);
        if app.queues().is_none() && !self.queued.load(Ordering::Relaxed) {
            return app;
        }
        let visibility = self.config.polling.visibility;
        let Ok(queue) = SqlQueue::new(self.sql(), SystemClock, visibility) else {
            return app;
        };
        app.starting("the queues' table", async move { queue.lay_out().await })
    }
}
