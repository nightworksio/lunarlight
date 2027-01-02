//! Layer 3, edges, runtime adapter: the SQL port over Postgres, for native hosts.
//!
//! [`PostgresSql`] is a [`Sql`] over one connection. This is where a runtime is
//! allowed: the connection is read on a task of tokio's. TLS is rustls, never
//! OpenSSL, so a static musl build keeps working, and which certificates it
//! accepts is `lunarlight-native`'s, which every native adapter shares.
//!
//! Every wait of the database is a [`Timeout`]: `lunarlight_clock`'s, held
//! to the longest statement timeout Postgres holds by a type of its own, so
//! [`Options`] cannot be given one the server refuses at every login.
//!
//! A standby is refused as each connection is made, as a
//! [`Standby`](lunarlight_store::FailedKind::Standby), so a read is never one of a server that lags
//! behind the one written to. A server from 14 on says by itself what it is,
//! and an older one is asked once. A server that takes writes becomes no
//! standby under an open connection.
//!
//! A database or a role whose transactions are read-only by default works as it
//! is set: its reads are not old, and its writes are refused by the server.
//!
//! What stands between is not held. A pooler or a proxy that sends the reads
//! of a transaction to a standby by itself answers old ones, and is set not to
//! for a store that signs people in. So may one that keeps this connection open
//! as the server behind it becomes another, as after a failover: a connection
//! is asked once.
//!
//! A standby that takes over has only the writes that reached it. Where
//! replication is asynchronous the last ones may be lost, a sign-out among
//! them, though they were answered.
//!
//! One of no time, or past that, is refused as `lunarlight_clock`'s
//! [`NoTimeout`], which `lunarlight-problem` explains with its `clock`
//! feature: this crate has no error of its own to explain, and a store's
//! are explained by `lunarlight-store`'s `problem`.
//!
//! # Filling the port
//!
//! A function that keeps something takes the port, and the application hands
//! it a `PostgresSql`. This one needs a server, so its doctest is built and not
//! run:
//!
//! ```no_run
//! use lunarlight_secret::Secret;
//! use lunarlight_store::{Sql, Statement, StoreError, Value};
//! use lunarlight_store_postgres::{Options, PostgresSql};
//!
//! /// Counts one more visit to `page`, and answers how many it has had.
//! async fn visit(sql: &impl Sql, page: &str) -> Result<Option<i64>, StoreError> {
//!     let at = sql.dialect().at(1);
//!     let count = format!(
//!         "INSERT INTO visits (page, seen) VALUES ({at}, 1) \
//!          ON CONFLICT (page) DO UPDATE SET seen = visits.seen + 1"
//!     );
//!     let read = format!("SELECT seen FROM visits WHERE page = {at}");
//!     let answers = sql
//!         .transaction(vec![
//!             Statement::change(count, vec![page.into()]),
//!             Statement::query(read, vec![page.into()]),
//!         ])
//!         .await?;
//!     let row = answers.last().and_then(|read| read.rows.first());
//!     Ok(match row.map(Vec::as_slice) {
//!         Some([Value::Integer(seen)]) => Some(*seen),
//!         _ => None,
//!     })
//! }
//! # #[tokio::main(flavor = "current_thread")]
//! # async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!
//! // The address holds a password, so it is a secret, and an error names it
//! // by its name alone.
//! let address = Secret::named("DATABASE_URL", std::env::var("DATABASE_URL")?);
//! let sql = PostgresSql::connect(&address, &Options::default()).await?;
//! let table = "CREATE TABLE IF NOT EXISTS visits (page TEXT PRIMARY KEY, seen BIGINT NOT NULL)";
//! sql.transaction(vec![Statement::change(table, vec![])]).await?;
//! println!("{:?} visits", visit(&sql, "/").await?);
//! # Ok(())
//! # }
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod connection;
mod error;
mod timeout;
mod tls;
mod value;

use std::fmt;
use std::time::Duration;

use lunarlight_secret::Secret;
use lunarlight_store::{Answer, Answers, Current, Dialect, Sql, Statement, StoreError};
use lunarlight_store_postgres_dialect as postgres;
use tokio::sync::Mutex;
use tokio_postgres::config::SslMode;
use tokio_postgres::types::ToSql;
use tokio_postgres::{Config, Transaction};

use crate::connection::{Answering, Closing, Connection};
use crate::error::{unconnected, unread, unrun};
use crate::tls::Tls;
use crate::value::{Bound, values};

pub use crate::timeout::Timeout;
pub use crate::value::Columns;

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_clock::NoTimeout;
pub use lunarlight_store_postgres_dialect::Quoting;

/// How a database is reached.
///
/// Every wait is a [`Timeout`], which is more than no time and no longer
/// than Postgres holds, so none of them can be set to wait without end, to
/// give up at once, or to fail at every login.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// How long making a connection may take. Ten seconds unless it is set.
    pub connect: Timeout,
    /// How long one statement may run before the database cancels it. Thirty
    /// seconds unless it is set. The database is told it in whole
    /// milliseconds, rounded up.
    ///
    /// Any answer of the database is waited for this long and `connect` more,
    /// unless `answer` says otherwise. A database that has not answered by
    /// then has gone, or the network between lost what it said, so the
    /// connection is closed, and made again before the next transaction.
    /// The error of the question that went unanswered has a
    /// [`closing`](StoreError::closing) that is
    /// [`Silent`](lunarlight_store::Closing::Silent) with that time. Where
    /// the connection cannot be made again, the error says that the one
    /// before closed with nothing said for so long, and its closing is the
    /// same: as it is for an idle connection whose check goes unanswered
    /// within `connect`.
    pub statement: Timeout,
    /// The answer bound: how long any answer of the database is waited for,
    /// where it is not `statement` and `connect` together. As long as the
    /// caller likes up to [`Timeout::MOST`], the ceiling every timeout here
    /// is held to, for one whose statements are waited on longer than the
    /// database lets one run, or that would rather give a silent connection
    /// up sooner. Past it the connection is given up as it is past the two
    /// timeouts, and its reason names this bound. The database still cancels
    /// a statement at `statement`, and a connection is still made and
    /// checked within `connect`. No answer is waited for without a bound,
    /// since one that never comes would be waited for until the operating
    /// system gives up on the socket, which takes hours.
    pub answer: Option<Timeout>,
    /// Which columns of an answer are read. [`Columns::Every`] unless it is
    /// set.
    pub columns: Columns,
    /// Certificate authorities in PEM that are trusted beside Mozilla's, for a
    /// database whose certificate its own company signed.
    pub roots: Option<String>,
    /// How the server's errors are worded in a reason: by their code alone,
    /// [`Quoting::Codes`], unless it is set to [`Quoting::Messages`], which
    /// writes the server's message before the code for an error whose
    /// message names no row's data. All that the server said is kept in the
    /// error's [`said`](StoreError::said) either way.
    pub quoting: Quoting,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            connect: timeout::CONNECT,
            statement: timeout::STATEMENT,
            answer: None,
            columns: Columns::Every,
            roots: None,
            quoting: Quoting::Codes,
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
pub struct PostgresSql {
    config: Config,
    tls: Tls,
    /// How long making a connection, and asking whether it is open, may take.
    connect: Duration,
    /// How long an answer of the database is waited for.
    answer: Answering,
    /// Which columns of an answer are read.
    columns: Columns,
    /// How the server's errors are worded.
    quoting: Quoting,
    connection: Mutex<Connection>,
}

impl PostgresSql {
    /// The database that `address` names, as a URL or as `key=value` pairs.
    ///
    /// # Errors
    ///
    /// [`Unaddressed`](lunarlight_store::FailedKind::Unaddressed) when the
    /// address cannot be read, which the error names by the secret's name
    /// alone; when the certificate authorities cannot be read; when the
    /// database cannot be reached; and
    /// [`Standby`](lunarlight_store::FailedKind::Standby) when the server is one.
    pub async fn connect(address: &Secret<String>, options: &Options) -> Result<Self, StoreError> {
        // Why an address cannot be read quotes a part of it.
        let mut config: Config = address.expose().parse().map_err(|_| {
            StoreError::unaddressed(format_args!("{address} is not the address of a database"))
        })?;
        if config.get_ssl_mode() == SslMode::Prefer {
            config.ssl_mode(SslMode::Require);
        }
        let connect = options.connect.get();
        config.connect_timeout(connect);
        let limit = format!("-c statement_timeout={}", options.statement.millis());
        let set = config.get_options().unwrap_or_default();
        config.options(format!("{set} {limit}"));
        let tls = Tls::trusting(options.roots.as_deref())?;
        let connection = Connection::made(&config, &tls, connect, options.quoting).await?;
        Ok(Self {
            config,
            tls,
            connect,
            answer: Answering::of(options),
            columns: options.columns,
            quoting: options.quoting,
            connection: Mutex::new(connection),
        })
    }
}

/// Nothing of it: the configuration is the address, login and all.
impl fmt::Debug for PostgresSql {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PostgresSql").finish_non_exhaustive()
    }
}

/// Each connection is one to a server that takes writes, as a standby is refused
/// as one is made, and each statement sees all that was committed before.
impl Current for PostgresSql {}

impl Sql for PostgresSql {
    fn dialect(&self) -> Dialect {
        Dialect::Postgres
    }

    async fn transaction(&self, statements: Vec<Statement>) -> Result<Vec<Answer>, StoreError> {
        // The server counts each statement's parameters itself, but takes a
        // statement that ends the transaction it runs in.
        postgres::uncontrolled(&statements)?;
        let mut held = self.connection.lock().await;
        if let Some(why) = held.gone(self.connect).await {
            let (config, tls) = (&self.config, &self.tls);
            let made = Connection::again(why, config, tls, self.connect, self.quoting).await?;
            *held = made;
        }
        // Its client and why it closes, borrowed apart.
        let connection = &mut *held;
        let closing = &mut connection.closing;
        let begun = closing
            .answered(self.answer, connection.client.transaction())
            .await?;
        let transaction =
            begun.map_err(|error| unconnected(closing.heard_from(error), closing.quoting))?;
        let mut answers = Vec::with_capacity(statements.len());
        for (place, statement) in (1..).zip(&statements) {
            let (limit, columns) = (self.answer, self.columns);
            let answer = answered(&transaction, statement, place, limit, columns, closing);
            let answer = answer.await?;
            answers.push(answer);
        }
        let committed = closing.answered(self.answer, transaction.commit()).await?;
        committed.map_err(|error| unconnected(closing.heard_from(error), closing.quoting))?;
        Ok(answers)
    }
}

/// What `statement` answers: the one at `place`, waited for as `limit` says,
/// with the columns `columns` reads. An error the database answers with is
/// heard by `closing`, for the one that ends the connection.
async fn answered(
    transaction: &Transaction<'_>,
    statement: &Statement,
    place: usize,
    limit: Answering,
    columns: Columns,
    closing: &mut Closing,
) -> Result<Answer, StoreError> {
    let prepared = closing
        .answered(limit, transaction.prepare(&statement.sql))
        .await?;
    let prepared = prepared.map_err(|error| unread(place, closing.heard_from(error)))?;
    postgres::bound(prepared.params().len(), statement.params.len())
        .map_err(|error| error.at_statement(place))?;
    let bound: Vec<Bound<'_>> = statement.params.iter().map(Bound).collect();
    let bound: Vec<&(dyn ToSql + Sync)> = bound.iter().map(|value| value as _).collect();
    match statement.answers {
        Answers::Changes => {
            let changed = closing.answered(limit, transaction.execute(&prepared, &bound));
            let changed = changed.await?;
            changed
                .map(Answer::changed)
                .map_err(|error| unrun(place, closing.heard_from(error), closing.quoting))
        }
        Answers::Rows => {
            let rows = closing.answered(limit, transaction.query(&prepared, &bound));
            let rows = rows.await?;
            let rows =
                rows.map_err(|error| unrun(place, closing.heard_from(error), closing.quoting))?;
            // As the statement's description says, so one that returned
            // no row names its columns too.
            let names = prepared.columns().iter().map(tokio_postgres::Column::name);
            let rows = rows.iter().map(|row| values(row, place, columns));
            let rows = rows.collect::<Result<_, _>>()?;
            Ok(Answer::named(names, rows))
        }
    }
}
