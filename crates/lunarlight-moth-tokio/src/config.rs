//! What a native process is told: where it listens, which database it
//! keeps its state in, where it may reach out to, which proxies stand in
//! front of it, and how long it gives its work to finish when it is told to
//! stop.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use lunarlight_egress::Policy;
use lunarlight_moth::TrustedProxies;
use lunarlight_secret::{Secret, Secrets};
use lunarlight_settings::{Error, Fault, Reader, Setting};
use lunarlight_store::address::Address;
pub use lunarlight_store::address::{DATABASE_URL, Unaddressed};
use lunarlight_store_postgres::Options;

use crate::connections::{Connections, GRACE};
use crate::listen::{LOCAL, listen_address};
use crate::proxies::trusted_proxies;

/// How long a SQLite file is waited for while another process writes to
/// it, unless the configuration says otherwise.
const BUSY: Duration = Duration::from_secs(5);

/// How a native process is run.
///
/// Made with [`Config::new`], [`Config::from_secrets`] or, beside an
/// application's own settings, [`Config::read`], and each field set after.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Config {
    /// Where it listens: `127.0.0.1:8080` unless it is set, this machine
    /// alone.
    pub listen: SocketAddr,
    /// The database it keeps its state in.
    pub backend: Backend,
    /// Where the egress it hands the application may lead:
    /// `lunarlight_egress`'s default policy, which keeps every request out
    /// of internal addresses, unless it is set.
    pub egress: Policy,
    /// How long the requests in flight, a scheduled job that is running and
    /// a poll of the queues are given to finish once the process is told to
    /// stop, before they are cut: twenty seconds unless it is set. What the
    /// application keeps to do once it has answered is done after, for what
    /// is left of this and five seconds more, so the twenty and the five are
    /// inside the thirty a container's orchestrator usually waits before it
    /// kills the process.
    pub grace: Duration,
    /// How the queues kept in the database are polled.
    pub polling: Polling,
    /// How the connections of its clients are held.
    pub connections: Connections,
    /// The proxies in front of the process, whose word on a request's client
    /// the application takes, in place of any it named itself with
    /// `App::trusting`. None unless it is set, and the application is then
    /// left as it is.
    pub proxies: Option<TrustedProxies>,
}

impl Config {
    /// A process that keeps its state in `backend` and listens on
    /// `127.0.0.1:8080`, with every other field as its own documentation
    /// says.
    #[must_use]
    pub fn new(backend: Backend) -> Self {
        Self {
            listen: LOCAL,
            backend,
            egress: Policy::default(),
            grace: GRACE,
            polling: Polling::new(),
            connections: Connections::new(),
            proxies: None,
        }
    }

    /// A process configured by its settings, each asked of `from`, the
    /// reader that asks for the application's own beside them, so that every
    /// one of either that is missing or wrong is told in one error:
    ///
    /// - [`DATABASE_URL`]: the database's address, as
    ///   [`Backend::from_address`] reads it, kept as the secret it is.
    /// - `LISTEN` or else `PORT`: where it listens, as [`listen_address`]
    ///   reads them.
    /// - `TRUSTED_PROXIES` and `FORWARDED_HEADER`: the proxies in front of
    ///   it, as [`trusted_proxies`] reads them.
    ///
    /// ```
    /// use lunarlight_moth_tokio::Config;
    /// use lunarlight_secret::{EnvSecrets, Secret, Secrets};
    /// use lunarlight_settings::{Error, Reader};
    /// use lunarlight_testkit::answered;
    ///
    /// /// What the program is told, its host's settings among them.
    /// struct Settings {
    ///     host: Config,
    ///     key: Secret<String>,
    /// }
    ///
    /// impl Settings {
    ///     async fn read(secrets: &impl Secrets) -> Result<Self, Error> {
    ///         let mut from = Reader::new(secrets);
    ///         let host = Config::read(&mut from).await;
    ///         let key = from.needed("API_KEY").await;
    ///         from.finish(|| Ok(Self { host: host?, key: key? }))
    ///     }
    /// }
    ///
    /// let set = [("DATABASE_URL", "sqlite::memory:"), ("PORT", "eighty")];
    /// let set = set.map(|(name, value)| (name.to_owned(), value.to_owned()));
    /// let refused = answered(Settings::read(&EnvSecrets::from_vars(set)))?;
    /// assert_eq!(
    ///     refused.err().map(|error| error.to_string()).as_deref(),
    ///     Some(
    ///         "2 settings cannot be used: \
    ///          PORT is not a whole number from 0 to 65535; \
    ///          API_KEY is missing"
    ///     )
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// The first [`Fault`] there is; the reader keeps every one.
    pub async fn read<S: Secrets + ?Sized>(from: &mut Reader<'_, S>) -> Result<Self, Fault> {
        let backend = from.needed(DATABASE_URL).await;
        let listen = listen_address(from).await;
        let proxies = trusted_proxies(from).await;
        let mut config = Self::new(backend?);
        config.listen = listen?;
        config.proxies = proxies?;
        Ok(config)
    }

    /// The same, where the application has no settings of its own: each read
    /// from `secrets`, a process's environment among them, as
    /// `lunarlight_secret`'s `EnvSecrets::from_env` reads it.
    ///
    /// # Errors
    ///
    /// [`Error`], with every setting that is missing or wrong.
    pub async fn from_secrets(secrets: &impl Secrets) -> Result<Self, Error> {
        Reader::whole(secrets, Self::read).await
    }
}

/// The database a native process keeps its state in: its SQL statements,
/// its key-value store and its queues.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Backend {
    /// A Postgres server, at an address that may hold a password.
    Postgres {
        /// The server's address, as a URL or as `key=value` pairs.
        address: Secret<String>,
        /// How it is reached and waited for.
        options: Options,
    },
    /// A SQLite file, made where there is none.
    Sqlite {
        /// Where the file is.
        path: PathBuf,
        /// How long a transaction waits for another process to let go of
        /// the file.
        busy: Duration,
    },
    /// A SQLite database in memory, gone when the process ends: for a test,
    /// or a process that keeps nothing.
    Memory,
}

impl Backend {
    /// The database `address` names, as `lunarlight_store`'s `Address`
    /// reads it:
    ///
    /// - `postgres://…` or `postgresql://…`, a Postgres server, reached with
    ///   `lunarlight_store_postgres`'s default options;
    /// - `sqlite::memory:`, a SQLite database in memory;
    /// - `sqlite:` and a path, or `sqlite://` and a path, a SQLite file
    ///   there, as `sqlite:data/app.db` or `sqlite:///var/lib/app.db`,
    ///   waited for five seconds while another process writes to it.
    ///
    /// # Errors
    ///
    /// [`Unaddressed`] where `address` names none of these, or a SQLite file
    /// with options after a `?`, which are not read: a file opened otherwise
    /// than it says would be a surprise found later. The error never quotes
    /// the address.
    pub fn from_address(address: Secret<String>) -> Result<Self, Unaddressed> {
        let opened = match Address::read(&address) {
            Ok(Address::Postgres) => None,
            Ok(Address::Memory) => Some(Self::Memory),
            Ok(Address::Sqlite(path)) => Some(Self::Sqlite {
                path: PathBuf::from(path),
                busy: BUSY,
            }),
            // An address of a kind this host has no driver for is unknown
            // to it.
            other => return Err(other.err().unwrap_or(Unaddressed::Unknown)),
        };
        match opened {
            Some(backend) => Ok(backend),
            None => Ok(Self::Postgres {
                address,
                options: Options::default(),
            }),
        }
    }
}

/// A database is a setting, read from its address.
impl Setting for Backend {
    const EXPECTS: &str = "a database's address, such as postgres://app@db/app, sqlite:data/app.db or sqlite::memory:, with no options after a SQLite one";

    fn read(text: Secret<String>) -> Option<Self> {
        Self::from_address(text).ok()
    }
}

/// How the queues kept in a table of the database are polled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Polling {
    /// How long a poll that found fewer messages than a batch holds waits
    /// before the next: a second unless it is set. A poll that found a
    /// whole batch polls again at once.
    pub pause: Duration,
    /// How long a message is claimed for: five minutes unless it is set,
    /// well beyond a handler's longest run and the difference between two
    /// machines' clocks. A message whose consumer stopped is due again once
    /// it is over.
    pub visibility: Duration,
    /// How long the id of a message that is done is remembered, so that one
    /// sent again under it is not done again: a day unless it is set. The
    /// queue lets go of older ones as it is polled.
    pub remembered: Duration,
    /// How many messages of a queue one poll claims at most: ten unless it
    /// is set.
    pub batch: u32,
}

impl Polling {
    /// The polling a native process has unless it is told otherwise.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pause: Duration::from_secs(1),
            visibility: Duration::from_secs(300),
            remembered: Duration::from_hours(24),
            batch: 10,
        }
    }
}

impl Default for Polling {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
