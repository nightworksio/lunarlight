//! What a Spin component is told: which database it keeps its state in,
//! and how the queues kept there are polled.

use std::time::Duration;

use lunarlight_secret::{Secret, Secrets};
use lunarlight_settings::{Error, Fault, Reader, Setting};
use lunarlight_store::address::Address;
pub use lunarlight_store::address::{DATABASE_URL, Unaddressed};

/// How long a transaction waits for another component to let go of a
/// SQLite database, unless the configuration says otherwise.
const BUSY: Duration = Duration::from_secs(5);

/// How a Spin component is run.
///
/// Made with [`Config::new`], [`Config::from_secrets`] or, beside an
/// application's own settings, [`Config::read`], and each field set after.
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

    /// A component configured by its settings, each asked of `from`, the
    /// reader that asks for the application's own beside them, so that every
    /// one of either that is missing or wrong is told in one error:
    /// [`DATABASE_URL`] is the database's address, as
    /// [`Backend::from_address`] reads it.
    ///
    /// No database is taken for granted. Spin's own SQLite is
    /// `sqlite:default`, or `Config::new(Backend::sqlite("default"))` in an
    /// application that names it itself.
    ///
    /// # Errors
    ///
    /// The [`Fault`] where the address is not set, could not be read or
    /// names no database this host opens. The reader keeps it.
    pub async fn read<S: Secrets + ?Sized>(from: &mut Reader<'_, S>) -> Result<Self, Fault> {
        from.needed(DATABASE_URL).await.map(Self::new)
    }

    /// The same, where the application has no settings of its own: each read
    /// from `secrets`, a Spin component's environment among them, as
    /// `lunarlight_secret`'s `EnvSecrets::from_env` reads it.
    ///
    /// # Errors
    ///
    /// [`Error`], with every setting that is missing or wrong.
    pub async fn from_secrets(secrets: &impl Secrets) -> Result<Self, Error> {
        Reader::whole(secrets, Self::read).await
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
    /// [`Unaddressed`] where `address` names neither, names no label after
    /// `sqlite:`, names one with options after a `?`, or names a database in
    /// memory, which Spin keeps none of. The error never quotes the address.
    pub fn from_address(address: Secret<String>) -> Result<Self, Unaddressed> {
        let label = match Address::read(&address) {
            Ok(Address::Postgres) => None,
            Ok(Address::Sqlite(label)) => Some(label.to_owned()),
            Ok(Address::Memory) => return Err(Unaddressed::Memory),
            // An address of a kind this host has no driver for is unknown
            // to it.
            other => return Err(other.err().unwrap_or(Unaddressed::Unknown)),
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

/// A database is a setting, read from its address.
impl Setting for Backend {
    const EXPECTS: &str = "a database's address, such as postgres://app@db/app or sqlite:default, with no options after a SQLite one";

    fn read(text: Secret<String>) -> Option<Self> {
        Self::from_address(text).ok()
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
    /// How long the id of a message that is done is remembered, so that one
    /// sent again under it is not done again: a day unless it is set. The
    /// queue lets go of older ones as it is polled.
    pub remembered: Duration,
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
            remembered: Duration::from_hours(24),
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

#[cfg(test)]
mod tests;
