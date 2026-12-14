//! What a native process is told: where it listens, which database it
//! keeps its state in, where it may reach out to, and how long it gives
//! its work to finish when it is told to stop.

use std::fmt;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;

use lunarlight_egress::Policy;
use lunarlight_secret::Secret;
use lunarlight_store_postgres::Options;

/// The variable [`Config::from_environment`] reads a database's address
/// from, as most hosts of a process name it.
pub const DATABASE_URL: &str = "DATABASE_URL";

/// The variable [`Config::from_environment`] reads the whole address to
/// listen on from, such as `[::]:8080`.
pub const LISTEN: &str = "LISTEN";

/// The variable [`Config::from_environment`] reads a port from, as a
/// platform that runs a container tells it the one it routes to.
pub const PORT: &str = "PORT";

/// Where a native process listens unless it is told: this machine alone,
/// so that a process started by hand is reached by nobody else.
const LOCAL: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 8080);

/// How long a SQLite file is waited for while another process writes to
/// it, unless the configuration says otherwise.
const BUSY: Duration = Duration::from_secs(5);

/// The beginnings of a Postgres server's address.
const POSTGRES: [&str; 2] = ["postgres://", "postgresql://"];

/// The beginning of a SQLite file's address, and the address of a database
/// in memory.
const SQLITE: &str = "sqlite:";

/// The address of a SQLite database in memory.
const MEMORY: &str = "sqlite::memory:";

/// How a native process is run.
///
/// Made with [`Config::new`] or [`Config::from_environment`], and each
/// field set after.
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
    /// stop, before they are cut: twenty seconds unless it is set, inside
    /// the thirty a container's orchestrator usually waits before it kills
    /// the process.
    pub grace: Duration,
    /// How the queues kept in the database are polled.
    pub polling: Polling,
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
            grace: Duration::from_secs(20),
            polling: Polling::new(),
        }
    }

    /// A process configured by its environment, each variable read
    /// through `read`, which answers a variable's value where it is set:
    /// `|name| std::env::var(name).ok()`.
    ///
    /// - [`DATABASE_URL`]: the database's address, as
    ///   [`Backend::from_address`] reads it, kept as a secret of that name.
    /// - [`LISTEN`]: the whole address to listen on, where it is set.
    /// - [`PORT`]: otherwise, a port, listened on at every address of the
    ///   machine, as a platform that sets it routes to it from outside.
    ///
    /// Without either, it listens on `127.0.0.1:8080`.
    ///
    /// # Errors
    ///
    /// [`ConfigError::Missing`] where `DATABASE_URL` is not set,
    /// [`ConfigError::Unreadable`] where `LISTEN` is no socket's address or
    /// `PORT` no port, and [`ConfigError::Unaddressed`] as
    /// [`Backend::from_address`] says.
    pub fn from_environment(read: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let address = read(DATABASE_URL).ok_or(ConfigError::Missing(DATABASE_URL))?;
        let mut config = Self::new(Backend::from_address(Secret::named(DATABASE_URL, address))?);
        if let Some(listen) = read(LISTEN) {
            config.listen = listen
                .parse()
                .map_err(|_| ConfigError::Unreadable(LISTEN))?;
        } else if let Some(port) = read(PORT) {
            let port: u16 = port.parse().map_err(|_| ConfigError::Unreadable(PORT))?;
            config.listen = SocketAddr::new(Ipv4Addr::UNSPECIFIED.into(), port);
        }
        Ok(config)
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
    /// The database `address` names:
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
    /// [`ConfigError::Unaddressed`] where `address` names none of these, or
    /// a SQLite file with options after a `?`, which are not read: a file
    /// opened otherwise than it says would be a surprise found later. The
    /// error names the secret, and never quotes it.
    pub fn from_address(address: Secret<String>) -> Result<Self, ConfigError> {
        let text = address.expose();
        if POSTGRES.iter().any(|scheme| text.starts_with(scheme)) {
            return Ok(Self::Postgres {
                address,
                options: Options::default(),
            });
        }
        if text == MEMORY {
            return Ok(Self::Memory);
        }
        let unaddressed = |why| ConfigError::Unaddressed {
            address: address.redacted(),
            why,
        };
        let Some(path) = text.strip_prefix(SQLITE) else {
            return Err(unaddressed(Unaddressed::Unknown));
        };
        let path = path.strip_prefix("//").unwrap_or(path);
        if path.is_empty() {
            return Err(unaddressed(Unaddressed::NoFile));
        }
        if path.contains('?') {
            return Err(unaddressed(Unaddressed::Options));
        }
        Ok(Self::Sqlite {
            path: PathBuf::from(path),
            busy: BUSY,
        })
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
            batch: 10,
        }
    }
}

impl Default for Polling {
    fn default() -> Self {
        Self::new()
    }
}

/// Why an address names no database a native process opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Unaddressed {
    /// It begins as no address this host opens.
    Unknown,
    /// It is `sqlite:` and no path.
    NoFile,
    /// It names a SQLite file with options after a `?`, which are not read.
    Options,
}

impl Unaddressed {
    /// Why, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::NoFile => "no_file",
            Self::Options => "options",
        }
    }

    /// Why, as a sentence's end.
    const fn said(self) -> &'static str {
        match self {
            Self::Unknown => {
                "names no database this host opens: it begins postgres://, postgresql:// or sqlite:"
            }
            Self::NoFile => "names no SQLite file",
            Self::Options => {
                "names a SQLite file with options after a `?`, which are not read"
            }
        }
    }
}

/// Why a configuration could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ConfigError {
    /// A variable the configuration needs is not set.
    Missing(&'static str),
    /// A variable is set to what it cannot be read as. Its value is not
    /// quoted: it is the environment's, which may hold anything.
    Unreadable(&'static str),
    /// A database's address names no database this host opens.
    Unaddressed {
        /// The address as a secret is shown, by its name alone.
        address: String,
        /// Why.
        why: Unaddressed,
    },
}

impl ConfigError {
    /// The error's kind, in `snake_case`: `missing`, `unreadable` or
    /// `unaddressed`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Missing(_) => "missing",
            Self::Unreadable(_) => "unreadable",
            Self::Unaddressed { .. } => "unaddressed",
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(name) => write!(f, "{name} is not set"),
            Self::Unreadable(name) => write!(f, "{name} cannot be read"),
            Self::Unaddressed { address, why } => write!(f, "{address} {}", why.said()),
        }
    }
}

impl std::error::Error for ConfigError {}

#[cfg(test)]
mod tests;
