//! The SQL port, over a database of a component's host.

use std::fmt;
use std::future::{Future, poll_fn};
use std::task::Poll;
use std::time::Duration;

use lunarlight_store::{
    Answer, Answers, Column, Dialect, Said, Sql, Statement, StoreError, Unreadable, Value, sqlite,
};

use crate::database::{Answered, Database, Stored, Unanswered};

/// How many rows were changed since the connection was opened.
const TOTAL: &str = "SELECT total_changes()";

/// The same, and how many the last statement that changes any changed.
const COUNTS: &str = "SELECT total_changes(), changes()";

/// What the host or its driver writes in its own words, which quote no value:
/// a statement given too few or too many values, and an answer too large for
/// the host to hand over.
const OF_THE_HOST: [&str; 2] = [
    "Wrong number of parameters passed to query",
    "query result exceeds limit of",
];

/// Why a statement was refused where what SQLite said of it may quote a value.
const UNTOLD: &str =
    "the database refused it, in words that may quote a value, which the error's said keeps";

/// A [`Sql`] over a SQLite database Spin gives a component. The
/// [crate's documentation](crate) says which of Spin's databases it is for.
pub struct SpinSql<D> {
    database: D,
    busy: Duration,
}

impl<D: Database> SpinSql<D> {
    /// The SQL port over `database`. A transaction waits up to `busy` for
    /// another connection to let go of the database: each takes its write
    /// lock as it begins, so that two components that run at once run their
    /// transactions one after the other.
    ///
    /// SQLite counts the wait in whole milliseconds, up to 2^31 - 1 of them,
    /// so `busy` is rounded up to one and held to the most. With no time, a
    /// transaction that finds the database held is refused at once, as
    /// unavailable.
    #[must_use]
    pub const fn new(database: D, busy: Duration) -> Self {
        Self { database, busy }
    }

    /// Runs `statements` in one transaction, on a connection of its own.
    ///
    /// The host answers each call at once, so there is nothing to wait for.
    fn run(&self, statements: &[Statement]) -> Result<Vec<Answer>, StoreError> {
        sqlite::checked(statements)?;
        let connection = self
            .database
            .open()
            .map_err(|unanswered| told(unanswered, &[]))?;
        let simple = |sql: &str| {
            let ran = self.database.execute(&connection, sql, &[]);
            ran.map(drop).map_err(|unanswered| told(unanswered, &[]))
        };
        // A connection's wait and its foreign keys are its own, and are set
        // outside a transaction: SQLite keeps no foreign key it is told of in
        // one.
        simple(&format!(
            "PRAGMA busy_timeout = {}",
            milliseconds(self.busy)
        ))?;
        simple("PRAGMA foreign_keys = ON")?;
        simple("BEGIN IMMEDIATE")?;
        let ran = (1..)
            .zip(statements)
            .map(|(place, statement)| self.answered(&connection, statement, place))
            .collect::<Result<Vec<_>, _>>()
            // A foreign key put off to the end of the transaction is held as it
            // is committed, and SQLite leaves a transaction it would not commit
            // open.
            .and_then(|answers| simple("COMMIT").map(|()| answers));
        if ran.is_err() {
            // The connection is closed as this returns, and SQLite rolls back
            // what a closed connection left open, so a rollback that fails
            // keeps nothing either: the error is the one that came first.
            drop(simple("ROLLBACK"));
        }
        ran
    }

    /// What `statement`, the one at `place`, answers.
    fn answered(
        &self,
        connection: &D::Connection,
        statement: &Statement,
        place: usize,
    ) -> Result<Answer, StoreError> {
        let at = |error: StoreError| {
            let reason = format!("statement {place}: {}", error.reason());
            error.with_reason(reason)
        };
        let execute = |sql: &str, params: &[Value]| {
            let ran = self.database.execute(connection, sql, params);
            ran.map_err(|unanswered| at(told(unanswered, std::slice::from_ref(statement))))
        };
        match statement.answers {
            Answers::Rows => {
                let answered = execute(&statement.sql, &statement.params)?;
                rows(answered, place).map(Answer::rows)
            }
            Answers::Changes => {
                let before = execute(TOTAL, &[])?;
                execute(&statement.sql, &statement.params)?;
                let after = execute(COUNTS, &[])?;
                changed(&before, &after).map(Answer::changed).map_err(at)
            }
        }
    }
}

/// `busy` in whole milliseconds, rounded up, and at most the most SQLite
/// waits: its wait is an `int`.
fn milliseconds(busy: Duration) -> u128 {
    let most = u128::from(i32::MAX.unsigned_abs());
    busy.as_nanos().div_ceil(1_000_000).min(most)
}

/// How many rows a statement changed itself, of the counts before and after
/// it. SQLite keeps the count of the last statement that had one, so it is
/// this one's only where the total moved.
///
/// # Errors
///
/// Where the host answered the counts with other than integers, so no count
/// can be told: the statement ran, and is rolled back with the rest.
fn changed(before: &Answered, after: &Answered) -> Result<u64, StoreError> {
    match (first(before), first(after)) {
        (
            Some([Stored::Integer(was)]),
            Some([Stored::Integer(total), Stored::Integer(changed)]),
        ) => Ok(if was == total {
            0
        } else {
            changed.unsigned_abs()
        }),
        _ => Err(StoreError::unavailable(
            "the host did not answer how many rows were changed",
        )),
    }
}

/// The first row of `answered`, where it has one.
fn first(answered: &Answered) -> Option<&[Stored]> {
    answered.rows.first().map(Vec::as_slice)
}

/// The rows the statement at `place` answered.
///
/// A fraction is refused. The reason names no column; the error's [`Said`]
/// names it and what it held, for a caller that words it.
fn rows(answered: Answered, place: usize) -> Result<Vec<Vec<Value>>, StoreError> {
    let Answered { columns, rows } = answered;
    let read = |index: usize, stored: Stored| match stored {
        Stored::Null => Ok(Value::Null),
        Stored::Integer(integer) => Ok(Value::Integer(integer)),
        Stored::Text(text) => Ok(Value::Text(text)),
        Stored::Blob(bytes) => Ok(Value::Bytes(bytes)),
        Stored::Real(_) => {
            let why = "a column holds a fraction; cast it to text in the statement";
            let column = Column {
                index,
                name: columns.get(index).cloned().unwrap_or_default(),
                held: Unreadable::Fraction,
            };
            let said = Said::new(why).with_column(column);
            Err(StoreError::refused(format_args!("statement {place}: {why}")).with_said(said))
        }
    };
    rows.into_iter()
        .map(|row| {
            let row = row.into_iter().enumerate();
            row.map(|(index, stored)| read(index, stored)).collect()
        })
        .collect()
}

/// What the host answered, as a store's error.
///
/// What the host says in its own words is told. What SQLite says once a
/// statement runs may quote a value, such as a path that is not a JSON path,
/// and the host hands it over without SQLite's code. So of SQLite's words, it
/// tells those of a failure that may work the next time, those that begin a
/// constraint of the table, without what follows them, and those that quote
/// the text of `statements` and nothing else. All that was said is kept in
/// the error's [`Said`].
fn told(unanswered: Unanswered, statements: &[Statement]) -> StoreError {
    let message = match unanswered {
        Unanswered::NoSuchDatabase => return StoreError::refused("the host has no such database"),
        Unanswered::AccessDenied => {
            return StoreError::refused("the component is not given this database");
        }
        Unanswered::InvalidConnection => {
            return StoreError::unavailable("the host does not know the connection");
        }
        Unanswered::DatabaseFull => return StoreError::unavailable("the database is full"),
        Unanswered::Io(message) => message,
    };
    let told = if let Some(code) = sqlite::may_work_later_said(&message) {
        StoreError::unavailable(code.said)
    } else if let Some(code) = sqlite::of_the_table_said(&message) {
        StoreError::refused(code.said)
    } else if sqlite::quotes_the_text(&message, statements)
        || OF_THE_HOST.iter().any(|own| message.starts_with(own))
    {
        StoreError::refused(&message)
    } else {
        StoreError::refused(UNTOLD)
    };
    told.with_said(Said::new(message))
}

/// The database is the application's, so nothing of it is shown.
impl<D> fmt::Debug for SpinSql<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpinSql")
            .field("busy", &self.busy)
            .finish_non_exhaustive()
    }
}

impl<D: Database> Sql for SpinSql<D> {
    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        poll_fn(move |_| Poll::Ready(self.run(&statements)))
    }
}

#[cfg(test)]
mod tests;
