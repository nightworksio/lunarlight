//! The SQL port, over a Postgres server that a component's host reaches.

use std::fmt;
use std::future::{Future, poll_fn};
use std::task::Poll;

use lunarlight_store::{
    Answer, Answers, Column, Current, Dialect, Said, Sql, Statement, StoreError, Unreadable, Value,
};
use lunarlight_store_postgres_dialect::{self as postgres, Quoting};

use crate::server::{Field, Held, Returned, Server, Unserved};

/// The types of a column that are read: those a [`Value`] holds whole, as
/// `lunarlight-store-postgres` reads them.
const READ: [&str; 8] = [
    "int2", "int4", "int8", "text", "varchar", "bpchar", "name", "bytea",
];

/// What the host writes of an address that the component is not given, or
/// that it cannot reach from a component: no later attempt reaches it
/// either.
const NOT_GIVEN: [&str; 2] = [" is not permitted", "Unix sockets are not supported"];

/// What the host's driver writes of an address it cannot read.
const UNREAD_ADDRESS: &str = "invalid connection string";

/// What the host writes of an answer too large for it to hand over, which
/// quotes no value.
const TOO_LARGE: &str = "query result exceeds limit of";

/// What the host's driver writes of a value it could not bind as the type
/// Postgres reads its parameter as, in its account of the error.
const OF_ANOTHER_TYPE: &str = "kind: ToSql(";

/// What the host's driver writes before the SQLSTATE of a server's error,
/// in its account of the error where the host hands it over in words and
/// not as a server's: `code: SqlState(E23505)`.
const SQLSTATE: &str = "code: SqlState(E";

/// A [`Sql`] over a Postgres server that Spin reaches for a component. The
/// [crate's documentation](crate) says how.
pub struct SpinPostgresSql<S> {
    server: S,
    quoting: Quoting,
}

impl<S: Server> SpinPostgresSql<S> {
    /// The SQL port over `server`, which tells the server's errors by their
    /// code alone, [`Quoting::Codes`].
    #[must_use]
    pub const fn new(server: S) -> Self {
        Self {
            server,
            quoting: Quoting::Codes,
        }
    }

    /// The same, telling the server's errors as `quoting` words them:
    /// [`Quoting::Messages`] writes the server's message before the code
    /// where it names no row's data. All that the server said is kept in
    /// the error's [`said`](StoreError::said) either way.
    #[must_use]
    pub fn quoting(self, quoting: Quoting) -> Self {
        Self { quoting, ..self }
    }

    /// Runs `statements` in one transaction, on a connection of its own.
    ///
    /// The host answers each call at once, so there is nothing to wait for.
    fn run(&self, statements: &[Statement]) -> Result<Vec<Answer>, StoreError> {
        postgres::checked(statements)?;
        let connection = self
            .server
            .open()
            .map_err(|unserved| told(unserved, None, self.quoting))?;
        let simple = |sql: &str| {
            let ran = self.server.execute(&connection, sql, &[]);
            ran.map(drop)
                .map_err(|unserved| told(unserved, None, self.quoting))
        };
        // The host keeps its connections in a pool, and one may come back to
        // it from a component that stopped inside a transaction. So whatever
        // this connection was left in is rolled back before this transaction
        // begins, and not committed with it. Where there is none, Postgres
        // answers with a warning alone.
        simple("ROLLBACK")?;
        // Before the transaction, whose first statement may be one that Postgres
        // takes first alone, such as the choice of an isolation level.
        let asked = self.server.query(&connection, postgres::IN_RECOVERY, &[]);
        let answered = asked.map_err(|unserved| told(unserved, None, self.quoting))?;
        if answered.rows != [[Held::Integer(0)]] {
            return Err(postgres::standby());
        }
        simple("BEGIN")?;
        let ran = (1..)
            .zip(statements)
            .map(|(place, statement)| self.answered(&connection, statement, place))
            .collect::<Result<Vec<_>, _>>()
            // A constraint put off to the end of the transaction is held as
            // it is committed, which is refused then.
            .and_then(|answers| simple("COMMIT").map(|()| answers));
        if ran.is_err() {
            // A transaction that failed is ended, so the connection goes back
            // to the host's pool with none open. Where that fails too, the
            // error is the one that came first, and the next transaction on
            // the connection rolls back what is left.
            drop(simple("ROLLBACK"));
        }
        ran
    }

    /// What `statement`, the one at `place`, answers.
    fn answered(
        &self,
        connection: &S::Connection,
        statement: &Statement,
        place: usize,
    ) -> Result<Answer, StoreError> {
        let (sql, params) = (statement.sql.as_str(), statement.params.as_slice());
        let failed = |unserved| told(unserved, Some(place), self.quoting);
        match statement.answers {
            Answers::Changes => self
                .server
                .execute(connection, sql, params)
                .map(Answer::changed)
                .map_err(failed),
            Answers::Rows => {
                let returned = self.server.query(connection, sql, params).map_err(failed)?;
                rows(returned).map_err(|error| error.at_statement(place))
            }
        }
    }
}

/// The rows a statement returned, each value read by the type of its
/// column, as `lunarlight-store-postgres` reads them.
///
/// A column of a type no [`Value`] holds is refused as a row of it is read,
/// so a statement that returned none is not, as there. The reason names no
/// column; the error's [`Said`] names it and its type, for a caller that
/// words it.
///
/// The answer names each column as the host does, so a statement that
/// returned no row names its columns too.
fn rows(returned: Returned) -> Result<Answer, StoreError> {
    let Returned { columns, rows } = returned;
    let rows = rows.into_iter().map(|row| {
        let values = row.into_iter().enumerate();
        values
            .map(|(index, held)| match columns.get(index) {
                Some(field) => value(index, field, held),
                None => Err(unlike()),
            })
            .collect()
    });
    let rows = rows.collect::<Result<_, StoreError>>()?;
    Ok(Answer::named(
        columns.into_iter().map(|field| field.name),
        rows,
    ))
}

/// The value `held` of the column at `index`, which is `field`.
fn value(index: usize, field: &Field, held: Held) -> Result<Value, StoreError> {
    let kind = field.kind.as_str();
    if !READ.contains(&kind) {
        return Err(postgres::typed(index, &field.name, kind));
    }
    match (kind, held) {
        (_, Held::Null) => Ok(Value::Null),
        ("int2" | "int4" | "int8", Held::Integer(integer)) => Ok(Value::Integer(integer)),
        ("text" | "varchar" | "bpchar", Held::Text(text)) => Ok(Value::Text(text)),
        ("name", Held::Raw(raw)) => String::from_utf8(raw)
            .map(Value::Text)
            .map_err(|_| not_utf8(index, &field.name)),
        ("bytea", Held::Bytes(bytes)) => Ok(Value::Bytes(bytes)),
        _ => Err(unlike()),
    }
}

/// What a row whose values the host answered unlike its columns is: a host
/// that answers so is not the one this was written for, and no value is
/// read of it.
fn unlike() -> StoreError {
    StoreError::unavailable("the host answered a value unlike its column")
}

/// What reading the column at `index`, called `name`, is refused with where
/// it holds text that is not UTF-8.
fn not_utf8(index: usize, name: &str) -> StoreError {
    let why = "a column holds text that is not UTF-8";
    let column = Column {
        index,
        name: name.to_owned(),
        held: Unreadable::TextNotUtf8,
    };
    StoreError::refused(why).with_said(Said::new(why).with_column(column))
}

/// What the host answered, as a store's error, of the statement at `place`
/// where it was one of the transaction's.
///
/// The server's errors are told by their SQLSTATE, as every backend over
/// Postgres tells them, with the message before it where `quoting` asks for
/// it and it names no row's data. The host's own words may quote the
/// address or a value, so they are told only where they quote neither, and
/// are kept in the error's [`Said`].
fn told(unserved: Unserved, place: Option<usize>, quoting: Quoting) -> StoreError {
    let told = match unserved {
        Unserved::Server(server) => server.told(server.worded(quoting)),
        Unserved::Unconnected(words) => unconnected(&words).with_said(Said::new(words)),
        Unserved::Unconverted(words) => {
            let refused = StoreError::refused("the host could not bind or read a value");
            refused.with_said(Said::new(words))
        }
        Unserved::Unrun(words) if words.starts_with(TOO_LARGE) => {
            let own = words.lines().next().unwrap_or(TOO_LARGE);
            StoreError::refused(own).with_said(Said::new(words))
        }
        Unserved::Unrun(words) if words.contains(OF_ANOTHER_TYPE) => {
            let why = "a value is not of its parameter's type; cast the parameter in the statement";
            StoreError::refused(why).with_said(Said::new(words))
        }
        Unserved::Unrun(words) if sqlstate(&words).is_some() => {
            let code = sqlstate(&words).unwrap_or_default();
            postgres::told(code, postgres::named(code, None)).with_said(Said::new(words))
        }
        Unserved::Unrun(words) => {
            let unavailable = StoreError::unavailable("the host could not run the statement");
            unavailable.with_said(Said::new(words))
        }
        Unserved::Other(words) => {
            let unavailable = StoreError::unavailable("the host failed");
            unavailable.with_said(Said::new(words))
        }
    };
    match place {
        Some(place) => told.at_statement(place),
        None => told,
    }
}

/// The SQLSTATE of the server's error the host's `words` give an account
/// of, where they name one: its five characters after [`SQLSTATE`], each a
/// digit or an upper-case letter, as Postgres writes every code.
fn sqlstate(words: &str) -> Option<&str> {
    let (_, after) = words.split_once(SQLSTATE)?;
    let code = after.get(..5)?;
    let closed = after.get(5..6) == Some(")");
    let written = code
        .bytes()
        .all(|byte| byte.is_ascii_digit() || byte.is_ascii_uppercase());
    (closed && written).then_some(code)
}

/// Why no connection was made, of the host's `words`: an address the
/// component is not given is refused, and one that cannot be read is no
/// address, as no later attempt changes either. Anything else, the server
/// or the network or the host's own limit, may work the next time.
fn unconnected(words: &str) -> StoreError {
    if NOT_GIVEN.iter().any(|given| words.contains(given)) {
        StoreError::refused("the component is not given the server's address")
    } else if words.starts_with(UNREAD_ADDRESS) {
        StoreError::unaddressed("the server's address cannot be read")
    } else {
        StoreError::unavailable("the host could not connect to the server")
    }
}

/// The server is the application's, so nothing of it is shown.
impl<S> fmt::Debug for SpinPostgresSql<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpinPostgresSql").finish_non_exhaustive()
    }
}

/// Each transaction asks first whether its server is a standby and refuses one,
/// and each statement of it sees all that was committed before.
impl<S> Current for SpinPostgresSql<S> {}

impl<S: Server> Sql for SpinPostgresSql<S> {
    fn dialect(&self) -> Dialect {
        Dialect::Postgres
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
