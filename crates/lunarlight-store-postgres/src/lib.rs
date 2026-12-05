//! Layer 3, edges, runtime adapter: the SQL port over Postgres, for native hosts.
//!
//! [`Postgres`] is a [`Sql`] over one connection. This is where a runtime is
//! allowed: the connection is read on a task of tokio's. TLS is rustls, never
//! OpenSSL, so a static musl build keeps working.

#![forbid(unsafe_code)]

mod connection;
mod error;
mod tls;
mod value;

use std::fmt;
use std::time::Duration;

use lunarlight_secret::Secret;
use lunarlight_store::{Answer, Answers, Dialect, Sql, Statement, StoreError};
use tokio::sync::Mutex;
use tokio_postgres::config::SslMode;
use tokio_postgres::types::ToSql;
use tokio_postgres::{Config, Transaction};

use crate::connection::{Connection, within};
use crate::error::{unconnected, unread, unrun};
use crate::tls::Tls;
use crate::value::{Bound, values};

/// How a database is reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// How long making a connection may take. Ten seconds unless it is set.
    pub connect: Duration,
    /// How long one statement may run before the database cancels it. Thirty
    /// seconds unless it is set.
    ///
    /// Any answer of the database is waited for this long and `connect` more.
    /// A database that has not answered by then has gone, or the network
    /// between lost what it said, and the connection is made again.
    pub statement: Duration,
    /// Certificate authorities in PEM that are trusted beside Mozilla's, for a
    /// database whose certificate its own company signed.
    pub roots: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(10),
            statement: Duration::from_secs(30),
            roots: None,
        }
    }
}

/// A Postgres database.
///
/// The connection is TLS, to a server whose certificate is checked, unless its
/// address says `sslmode=disable`. Postgres's own default, `prefer`, speaks plain
/// text to anyone who answers that they know no TLS, so here it is `require`.
///
/// Transactions run on the one connection, one after the other. An application
/// that needs more of them at once has more of these. A connection that closed, or
/// whose database stopped answering, is made again before the next transaction.
pub struct Postgres {
    config: Config,
    tls: Tls,
    /// How long making a connection, and asking whether it is open, may take.
    connect: Duration,
    /// How long an answer of the database is waited for.
    answer: Duration,
    connection: Mutex<Connection>,
}

impl Postgres {
    /// The database that `address` names, as a URL or as `key=value` pairs.
    ///
    /// # Errors
    ///
    /// When the address or the certificate authorities cannot be read, or the
    /// database cannot be reached.
    pub async fn connect(address: &Secret<String>, options: &Options) -> Result<Self, StoreError> {
        // Why an address cannot be read quotes a part of it.
        let mut config: Config = address.expose().parse().map_err(|_| {
            StoreError::refused(format_args!("{address} is not the address of a database"))
        })?;
        if config.get_ssl_mode() == SslMode::Prefer {
            config.ssl_mode(SslMode::Require);
        }
        config.connect_timeout(options.connect);
        let limit = format!("-c statement_timeout={}", options.statement.as_millis());
        let set = config.get_options().unwrap_or_default();
        config.options(format!("{set} {limit}"));
        let tls = Tls::trusting(options.roots.as_deref())?;
        let connection = Connection::made(&config, &tls, options.connect).await?;
        Ok(Self {
            config,
            tls,
            connect: options.connect,
            answer: options.statement.saturating_add(options.connect),
            connection: Mutex::new(connection),
        })
    }
}

/// Nothing of it: the configuration is the address, login and all.
impl fmt::Debug for Postgres {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Postgres").finish_non_exhaustive()
    }
}

impl Sql for Postgres {
    fn dialect(&self) -> Dialect {
        Dialect::Postgres
    }

    async fn transaction(&self, statements: Vec<Statement>) -> Result<Vec<Answer>, StoreError> {
        let mut connection = self.connection.lock().await;
        if !connection.answers(self.connect).await {
            *connection = Connection::made(&self.config, &self.tls, self.connect).await?;
        }
        let begun = within(self.answer, connection.client.transaction()).await?;
        let transaction = begun.map_err(|error| unconnected(&error))?;
        let mut answers = Vec::with_capacity(statements.len());
        for (place, statement) in (1..).zip(&statements) {
            answers.push(answered(&transaction, statement, place, self.answer).await?);
        }
        let committed = within(self.answer, transaction.commit()).await?;
        committed.map_err(|error| unconnected(&error))?;
        Ok(answers)
    }
}

/// What `statement`, the one at `place`, answers.
async fn answered(
    transaction: &Transaction<'_>,
    statement: &Statement,
    place: usize,
    limit: Duration,
) -> Result<Answer, StoreError> {
    let prepared = within(limit, transaction.prepare(&statement.sql)).await?;
    let prepared = prepared.map_err(|error| unread(place, &error))?;
    let (expected, given) = (prepared.params().len(), statement.params.len());
    if expected != given {
        return Err(StoreError::refused(format_args!(
            "statement {place}: it has {expected} parameters and was given {given} values"
        )));
    }
    let bound: Vec<Bound<'_>> = statement.params.iter().map(Bound).collect();
    let bound: Vec<&(dyn ToSql + Sync)> = bound.iter().map(|value| value as _).collect();
    let failed = |error| unrun(place, &error);
    match statement.answers {
        Answers::Changes => {
            let changed = within(limit, transaction.execute(&prepared, &bound)).await?;
            changed.map(Answer::changed).map_err(failed)
        }
        Answers::Rows => {
            let rows = within(limit, transaction.query(&prepared, &bound)).await?;
            let rows = rows.map_err(failed)?;
            let rows = rows.iter().map(|row| values(row, place));
            rows.collect::<Result<_, _>>().map(Answer::rows)
        }
    }
}
