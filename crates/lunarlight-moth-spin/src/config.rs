//! What a Spin component is told: which database it keeps its state in,
//! and how the queues kept there are polled.

use std::fmt;
use std::time::Duration;

use lunarlight_secret::{Secret, SecretError, Secrets};
use lunarlight_store::address::Address;
pub use lunarlight_store::address::{DATABASE_URL, Unaddressed};

/// The database a component has unless it is told another: Spin's own
/// SQLite, which every component that names it under `sqlite_databases`
/// is given.
const DEFAULT: &str = "default";

/// How long a transaction waits for another component to let go of a
/// SQLite database, unless the configuration says otherwise.
const BUSY: Duration = Duration::from_secs(5);

/// How a Spin component is run.
///
/// Made with [`Config::new`] or [`Config::from_secrets`], and each field
/// set after.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Config {
    /// The database it keeps its state in: the application's SQL, its
    /// queues' table and the table of its scheduled jobs.
    pub backend: Backend,
    /// How the queues kept in the database are polled at each tick.
    pub polling: Polling,
}

impl Config {
    /// A component that keeps its state in `backend`, its queues polled as
    /// [`Polling::new`] says.
    #[must_use]
    pub const fn new(backend: Backend) -> Self {
        Self {
            backend,
            polling: Polling::new(),
        }
    }

    /// A component configured by the secrets it is given, a Spin
    /// component's environment among them: [`DATABASE_URL`] is the
    /// database's address, as [`Backend::from_address`] reads it, and
    /// where it is not set, the database is Spin's own SQLite, `default`.
    ///
    /// # Errors
    ///
    /// [`ConfigError::Unread`] where the address could not be read, as the
    /// secret's error says, and [`ConfigError::Unaddressed`] as
    /// [`Backend::from_address`] says.
    pub async fn from_secrets(secrets: &impl Secrets) -> Result<Self, ConfigError> {
        let backend = match secrets.get(DATABASE_URL).await {
            Ok(address) => Backend::from_address(address)?,
            Err(SecretError::Missing { .. }) => Backend::sqlite(DEFAULT),
            Err(unread) => return Err(ConfigError::Unread(unread)),
        };
        Ok(Self::new(backend))
    }
}

/// The database a Spin component keeps its state in.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Backend {
    /// A SQLite database of Spin's, by the label a component's manifest
    /// names it by under `sqlite_databases`: `default` is Spin's own.
    Sqlite {
        /// Its label.
        label: String,
        /// How long a transaction waits for another component to let go
        /// of it.
        busy: Duration,
    },
    /// A Postgres server Spin reaches, at an address that may hold a
    /// password, which a component's manifest lets it reach under
    /// `allowed_outbound_hosts`.
    Postgres {
        /// The server's address, as a URL or as `key=value` pairs.
        address: Secret<String>,
        /// The certificate authority, in PEM, trusted beside the host's own
        /// for a server whose certificate its own company signed, where
        /// there is one.
        roots: Option<String>,
    },
}

impl Backend {
    /// The SQLite database of Spin's labelled `label`, waited for five
    /// seconds while another component writes to it.
    #[must_use]
    pub fn sqlite(label: impl Into<String>) -> Self {
        Self::Sqlite {
            label: label.into(),
            busy: BUSY,
        }
    }

    /// The database `address` names, as `lunarlight_store`'s `Address`
    /// reads it:
    ///
    /// - `postgres://…` or `postgresql://…`, a Postgres server;
    /// - `sqlite:` and a label, or `sqlite://` and a label, a SQLite
    ///   database of Spin's, as `sqlite:default`, waited for five seconds
    ///   while another component writes to it.
    ///
    /// # Errors
    ///
    /// [`ConfigError::Unaddressed`] where `address` names neither, names
    /// no label after `sqlite:`, names one with options after a `?`, or
    /// names a database in memory, which Spin keeps none of. The error
    /// names the secret, and never quotes it.
    pub fn from_address(address: Secret<String>) -> Result<Self, ConfigError> {
        let unaddressed = |why| ConfigError::Unaddressed {
            address: address.redacted(),
            why,
        };
        let label = match Address::read(&address) {
            Ok(Address::Postgres) => None,
            Ok(Address::Sqlite(label)) => Some(label.to_owned()),
            Ok(Address::Memory) => return Err(unaddressed(Unaddressed::Memory)),
            // An address of a kind this host has no driver for is unknown
            // to it.
            other => return Err(unaddressed(other.err().unwrap_or(Unaddressed::Unknown))),
        };
        match label {
            Some(label) => Ok(Self::sqlite(label)),
            None => Ok(Self::Postgres {
                address,
                roots: None,
            }),
        }
    }
}

/// How the queues kept in a table of the database are polled at each
/// tick of Spin's cron trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Polling {
    /// How long a message is claimed for: five minutes unless it is set,
    /// well beyond a handler's longest run and the difference between two
    /// machines' clocks. A message whose consumer stopped is due again once
    /// it is over.
    pub visibility: Duration,
    /// How many messages of a queue one poll claims at most: ten unless it
    /// is set.
    pub batch: u32,
    /// How many times a tick polls while a queue had a whole batch due,
    /// one at least: five unless it is set, so that a tick ends while Spin
    /// still lets it run, and the next takes up what is left.
    pub rounds: u32,
}

impl Polling {
    /// The polling a Spin component has unless it is told otherwise.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            visibility: Duration::from_secs(300),
            batch: 10,
            rounds: 5,
        }
    }
}

impl Default for Polling {
    fn default() -> Self {
        Self::new()
    }
}

/// Why a configuration could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ConfigError {
    /// A secret the configuration reads could not be read.
    Unread(SecretError),
    /// A database's address names no database this host opens.
    Unaddressed {
        /// The address as a secret is shown, by its name alone.
        address: String,
        /// Why.
        why: Unaddressed,
    },
}

impl ConfigError {
    /// The error's kind, in `snake_case`: `unread` or `unaddressed`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unread(_) => "unread",
            Self::Unaddressed { .. } => "unaddressed",
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unread(unread) => fmt::Display::fmt(unread, f),
            Self::Unaddressed { address, why } => write!(f, "{address} {why}"),
        }
    }
}

impl std::error::Error for ConfigError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unread(unread) => Some(unread),
            Self::Unaddressed { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests;
