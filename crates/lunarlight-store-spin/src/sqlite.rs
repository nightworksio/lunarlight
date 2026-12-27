//! The calls to the host's SQLite. This file compiles only for a component.

use std::fmt;

use lunarlight_store::{Current, Value};

use crate::database::{Answered, Database, Stored, Unanswered};

/// The host's SQLite interface, as `wit/` describes it.
mod host {
    wit_bindgen::generate!({ world: "database", path: "wit", generate_all });
}

use host::spin::sqlite::sqlite::{Connection, Error, Value as Kept};

/// A SQLite database that the component is given.
pub struct SpinSqlite {
    label: String,
}

impl SpinSqlite {
    /// The database that the component has as `label`. Spin's own is `default`.
    ///
    /// Nothing is asked of the host until a transaction opens a connection, so
    /// a database the host has not, or does not give the component, is refused
    /// then.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
        }
    }
}

/// Of the SQLite files Spin keeps itself: each connection opens the file anew, so
/// it sees all that was committed before. The databases Spin has over libSQL
/// are none this is for, as the crate says.
impl Current for SpinSqlite {}

impl Database for SpinSqlite {
    type Connection = Connection;

    fn open(&self) -> Result<Connection, Unanswered> {
        Connection::open(&self.label).map_err(unanswered)
    }

    fn execute(
        &self,
        connection: &Connection,
        sql: &str,
        params: &[Value],
    ) -> Result<Answered, Unanswered> {
        let params: Vec<Kept> = params.iter().map(kept).collect();
        let answered = connection.execute(sql, &params).map_err(unanswered)?;
        let rows = answered.rows.into_iter().map(|row| {
            let values = row.values.into_iter();
            values.map(stored).collect()
        });
        Ok(Answered {
            columns: answered.columns,
            rows: rows.collect(),
        })
    }
}

/// `value` as the host binds it.
fn kept(value: &Value) -> Kept {
    match value {
        Value::Null => Kept::Null,
        Value::Integer(integer) => Kept::Integer(*integer),
        Value::Text(text) => Kept::Text(text.clone()),
        Value::Bytes(bytes) => Kept::Blob(bytes.clone()),
    }
}

/// `kept` as the host answered it.
fn stored(kept: Kept) -> Stored {
    match kept {
        Kept::Null => Stored::Null,
        Kept::Integer(integer) => Stored::Integer(integer),
        Kept::Real(fraction) => Stored::Real(fraction),
        Kept::Text(text) => Stored::Text(text),
        Kept::Blob(bytes) => Stored::Blob(bytes),
    }
}

/// Why the host did not do what it was asked, as this crate's.
fn unanswered(error: Error) -> Unanswered {
    match error {
        Error::NoSuchDatabase => Unanswered::NoSuchDatabase,
        Error::AccessDenied => Unanswered::AccessDenied,
        Error::InvalidConnection => Unanswered::InvalidConnection,
        Error::DatabaseFull => Unanswered::DatabaseFull,
        Error::Io(message) => Unanswered::Io(message),
    }
}

/// The label names the application's database, so nothing of it is shown.
impl fmt::Debug for SpinSqlite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpinSqlite").finish_non_exhaustive()
    }
}
