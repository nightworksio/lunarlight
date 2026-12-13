//! What is asked of a SQLite database of a component's host.

use std::fmt;

use lunarlight_secret::REDACTED;
use lunarlight_store::Value;

/// A SQLite database of a component's host. A port of its own, so that all but
/// the calls to the host runs, and is tested, anywhere.
pub trait Database: Sync {
    /// A connection to the database. [`SpinSql`](crate::SpinSql) opens one for
    /// each transaction, and drops it as the transaction ends.
    type Connection;

    /// Opens a connection.
    ///
    /// # Errors
    ///
    /// What the host answered instead.
    fn open(&self) -> Result<Self::Connection, Unanswered>;

    /// Runs `sql`, which is one statement, over `connection`, with `params`
    /// bound to its parameters in order, and answers its columns and its rows.
    ///
    /// # Errors
    ///
    /// What the host answered instead.
    fn execute(
        &self,
        connection: &Self::Connection,
        sql: &str,
        params: &[Value],
    ) -> Result<Answered, Unanswered>;
}

/// What a statement answered: the names of its columns and its rows, each row
/// a value for each column.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Answered {
    /// The names of the columns, in order.
    pub columns: Vec<String>,
    /// The rows.
    pub rows: Vec<Vec<Stored>>,
}

/// A value as SQLite keeps it: one of its five kinds.
#[derive(Clone, PartialEq)]
pub enum Stored {
    /// `NULL`.
    Null,
    /// An integer.
    Integer(i64),
    /// A fraction, which no [`Value`] holds.
    Real(f64),
    /// Text.
    Text(String),
    /// Bytes.
    Blob(Vec<u8>),
}

/// The kind of the value, and not the value: what a database keeps is its
/// application's, a credential among it.
impl fmt::Debug for Stored {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self {
            Self::Null => return f.write_str("Null"),
            Self::Integer(_) => "Integer",
            Self::Real(_) => "Real",
            Self::Text(_) => "Text",
            Self::Blob(_) => "Blob",
        };
        write!(f, "{kind}({REDACTED})")
    }
}

/// Why the host did not do what it was asked, as it says it.
#[derive(Clone, PartialEq, Eq)]
pub enum Unanswered {
    /// It has no database of that name.
    NoSuchDatabase,
    /// The component is not given the database.
    AccessDenied,
    /// It does not know the connection.
    InvalidConnection,
    /// The database is full.
    DatabaseFull,
    /// Anything else, in the words of the host or of SQLite, which may quote
    /// a value.
    Io(String),
}

/// What the host said may quote a value, so it is not shown.
impl fmt::Debug for Unanswered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchDatabase => f.write_str("NoSuchDatabase"),
            Self::AccessDenied => f.write_str("AccessDenied"),
            Self::InvalidConnection => f.write_str("InvalidConnection"),
            Self::DatabaseFull => f.write_str("DatabaseFull"),
            Self::Io(_) => write!(f, "Io({REDACTED})"),
        }
    }
}
