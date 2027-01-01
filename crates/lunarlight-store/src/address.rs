//! The database an address names, as a host is told which one it keeps its
//! state in.
//!
//! A host that runs one build over either of several databases is told
//! which by an address, most often in its environment's [`DATABASE_URL`],
//! chosen where it is deployed and not where it is built. Every host reads
//! one alike: `postgres://` or `postgresql://` names a Postgres server,
//! `sqlite::memory:` a SQLite database in memory, and `sqlite:` or
//! `sqlite://` and a path or a label a SQLite database. What the host opens
//! for each is its own to say.
//!
//! An address may hold a password, so it is read from a `Secret` and never
//! quoted: a host's error names the secret, and says why by an
//! [`Unaddressed`].
//!
//! ```
//! use lunarlight_secret::Secret;
//! use lunarlight_store::address::{Address, DATABASE_URL, Unaddressed};
//!
//! let postgres = Secret::named(DATABASE_URL, "postgres://app:hunter2@db/app".to_owned());
//! assert_eq!(Address::read(&postgres), Ok(Address::Postgres));
//! let file = Secret::named(DATABASE_URL, "sqlite:data/app.db".to_owned());
//! assert_eq!(Address::read(&file), Ok(Address::Sqlite("data/app.db")));
//! let unknown = Secret::named(DATABASE_URL, "mysql://root@db".to_owned());
//! assert_eq!(Address::read(&unknown), Err(Unaddressed::Unknown));
//! ```

use std::time::Duration;

use lunarlight_said::Message;
use lunarlight_secret::Secret;

use crate::messages;

/// The variable a database's address is read from, as most hosts of a
/// process name it.
pub const DATABASE_URL: &str = "DATABASE_URL";

/// How long a transaction waits for another process to let go of a SQLite
/// database, where a host is told of it by its address alone: every host's, so
/// that one address is waited for alike wherever it is read.
pub const BUSY: Duration = Duration::from_secs(5);

/// The beginnings of a Postgres server's address.
const POSTGRES: [&str; 2] = ["postgres://", "postgresql://"];

/// The beginning of a SQLite database's address, before its path or its
/// label.
const SQLITE: &str = "sqlite:";

/// The address of a SQLite database in memory.
const MEMORY: &str = "sqlite::memory:";

/// The database an address names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Address<'a> {
    /// A Postgres server, which the address names whole, as a URL that may
    /// hold a password: a host hands its driver the secret it read.
    Postgres,
    /// A SQLite database, by what follows `sqlite:` or `sqlite://`: a
    /// file's path, as `sqlite:data/app.db` or `sqlite:///var/lib/app.db`,
    /// or the label a host names one of its own by, as `sqlite:default`.
    Sqlite(&'a str),
    /// A SQLite database in memory, `sqlite::memory:`, gone when the
    /// process ends.
    Memory,
}

impl<'a> Address<'a> {
    /// The database `address` names.
    ///
    /// # Errors
    ///
    /// [`Unaddressed::Unknown`] where it begins as none of these,
    /// [`Unaddressed::NoPath`] where `sqlite:` is followed by nothing, and
    /// [`Unaddressed::Options`] where a SQLite database is named with
    /// options after a `?`, which are not read: a database opened
    /// otherwise than its address says would be a surprise found later.
    pub fn read(address: &'a Secret<String>) -> Result<Self, Unaddressed> {
        let text = address.expose().as_str();
        if POSTGRES.iter().any(|scheme| text.starts_with(scheme)) {
            return Ok(Self::Postgres);
        }
        if text == MEMORY {
            return Ok(Self::Memory);
        }
        let Some(path) = text.strip_prefix(SQLITE) else {
            return Err(Unaddressed::Unknown);
        };
        let path = path.strip_prefix("//").unwrap_or(path);
        if path.is_empty() {
            return Err(Unaddressed::NoPath);
        }
        if path.contains('?') {
            return Err(Unaddressed::Options);
        }
        Ok(Self::Sqlite(path))
    }
}

/// Why an address names no database a host opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Unaddressed {
    /// It begins as no address a host opens.
    Unknown,
    /// It is `sqlite:` and no path or label.
    NoPath,
    /// It names a SQLite database with options after a `?`, which are not
    /// read.
    Options,
    /// It names a database in memory, which the host keeps none of: a host
    /// whose databases are all its platform's answers this to
    /// [`Address::Memory`].
    Memory,
}

impl Unaddressed {
    /// Why, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::NoPath => "no_path",
            Self::Options => "options",
            Self::Memory => "memory",
        }
    }
}

impl Unaddressed {
    /// Why, as the end of a sentence whose beginning names the secret.
    const fn message(self) -> Message<'static> {
        match self {
            Self::Unknown => messages::address_unknown(),
            Self::NoPath => messages::address_no_path(),
            Self::Options => messages::address_options(),
            Self::Memory => messages::address_memory(),
        }
    }
}

lunarlight_said::says!(Unaddressed);

#[cfg(test)]
mod tests {
    use super::*;

    /// The address `text`, kept as a secret.
    fn named(text: &str) -> Secret<String> {
        Secret::named(DATABASE_URL, text.to_owned())
    }

    #[test]
    fn a_postgres_address_names_a_server_whole() {
        for text in ["postgres://app:hunter2@db/app", "postgresql://app@db/app"] {
            assert_eq!(Address::read(&named(text)), Ok(Address::Postgres), "{text}");
        }
    }

    #[test]
    fn a_sqlite_address_names_its_path_or_its_label() {
        for (text, path) in [
            ("sqlite:app.db", "app.db"),
            ("sqlite:data/app.db", "data/app.db"),
            ("sqlite://data/app.db", "data/app.db"),
            ("sqlite:///var/lib/app.db", "/var/lib/app.db"),
            ("sqlite:default", "default"),
        ] {
            let secret = named(text);
            assert_eq!(Address::read(&secret), Ok(Address::Sqlite(path)), "{text}");
        }
        assert_eq!(
            Address::read(&named("sqlite::memory:")),
            Ok(Address::Memory)
        );
    }

    #[test]
    fn a_sqlite_database_is_waited_for_five_seconds() {
        assert_eq!(BUSY.as_millis(), 5_000);
    }

    #[test]
    fn an_address_of_no_database_says_why_by_its_name() {
        for (text, why, name) in [
            (
                "mysql://root:hunter2@db/app",
                Unaddressed::Unknown,
                "unknown",
            ),
            ("postgres:db", Unaddressed::Unknown, "unknown"),
            ("", Unaddressed::Unknown, "unknown"),
            ("sqlite:", Unaddressed::NoPath, "no_path"),
            ("sqlite://", Unaddressed::NoPath, "no_path"),
            (
                "sqlite:app.db?mode=ro&password=hunter2",
                Unaddressed::Options,
                "options",
            ),
        ] {
            assert_eq!(Address::read(&named(text)), Err(why), "{text}");
            assert_eq!(why.name(), name);
            assert!(!why.to_string().contains("hunter2"));
        }
        assert_eq!(Unaddressed::Memory.name(), "memory");
        assert_eq!(
            Unaddressed::Unknown.to_string(),
            "names no database this host opens: it begins postgres://, postgresql:// or sqlite:"
        );
        assert_eq!(
            Unaddressed::NoPath.to_string(),
            "names no SQLite database: sqlite: is followed by its path or its label"
        );
        assert_eq!(
            Unaddressed::Options.to_string(),
            "names a SQLite database with options after a `?`, which are not read"
        );
        assert_eq!(
            Unaddressed::Memory.to_string(),
            "names a database in memory, which this host keeps none of"
        );
        for why in [
            Unaddressed::Unknown,
            Unaddressed::NoPath,
            Unaddressed::Options,
            Unaddressed::Memory,
        ] {
            assert_eq!(
                lunarlight_said::Says::said(&why).id(),
                format!("store.address.{}", why.name())
            );
        }
    }
}
