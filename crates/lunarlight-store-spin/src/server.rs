//! What is asked of a Postgres server that a component's host reaches.

use std::fmt;

use lunarlight_secret::REDACTED;
use lunarlight_store::Value;
use lunarlight_store_postgres_dialect::Reported;

/// A Postgres server that a component's host reaches. A port of its own, so
/// that all but the calls to the host runs, and is tested, anywhere.
pub trait Server: Sync {
    /// A connection to the server, which is one of the server's for as long
    /// as it is open. [`SpinPostgresSql`](crate::SpinPostgresSql) opens one
    /// for each transaction, and drops it as the transaction ends.
    type Connection;

    /// Opens a connection.
    ///
    /// # Errors
    ///
    /// What the host answered instead.
    fn open(&self) -> Result<Self::Connection, Unserved>;

    /// Runs `sql`, which is one statement, over `connection`, with `params`
    /// bound to its parameters in order, and answers its columns and its
    /// rows.
    ///
    /// # Errors
    ///
    /// What the host answered instead.
    fn query(
        &self,
        connection: &Self::Connection,
        sql: &str,
        params: &[Value],
    ) -> Result<Returned, Unserved>;

    /// Runs `sql`, which is one statement, over `connection`, with `params`
    /// bound to its parameters in order, and answers how many rows it
    /// changed.
    ///
    /// # Errors
    ///
    /// What the host answered instead.
    fn execute(
        &self,
        connection: &Self::Connection,
        sql: &str,
        params: &[Value],
    ) -> Result<u64, Unserved>;
}

/// What a statement returned: its columns and its rows, each row a value for
/// each column.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Returned {
    /// The columns, in order.
    pub columns: Vec<Field>,
    /// The rows.
    pub rows: Vec<Vec<Held>>,
}

/// A column of what a statement returned.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Field {
    /// Its name.
    pub name: String,
    /// Its type, as Postgres names it, such as `int8`, `text` or `numeric`.
    pub kind: String,
}

/// A value as the host hands it over.
#[derive(Clone, PartialEq, Eq)]
pub enum Held {
    /// `NULL`.
    Null,
    /// An integer, of two, four or eight bytes.
    Integer(i64),
    /// Text.
    Text(String),
    /// Bytes.
    Bytes(Vec<u8>),
    /// A value of a type the host has no kind of its own for, as the server
    /// sends it. Of a `name`, that is its text.
    Raw(Vec<u8>),
    /// A value of any other kind the host has, which no [`Value`] holds.
    Other,
}

/// The kind of the value, and not the value: what a database keeps is its
/// application's, a credential among it.
impl fmt::Debug for Held {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self {
            Self::Null => return f.write_str("Null"),
            Self::Other => return f.write_str("Other"),
            Self::Integer(_) => "Integer",
            Self::Text(_) => "Text",
            Self::Bytes(_) => "Bytes",
            Self::Raw(_) => "Raw",
        };
        write!(f, "{kind}({REDACTED})")
    }
}

/// Why the host did not do what it was asked, as it says it.
#[derive(Clone, PartialEq, Eq)]
pub enum Unserved {
    /// No connection was made: to an address the component is not given, to
    /// a server that cannot be reached or that refused the login, or past
    /// as many connections as the host lets a component hold. In the host's
    /// words, which may quote the address.
    Unconnected(String),
    /// A value could not be bound or read, in the host's words.
    Unconverted(String),
    /// The server refused the statement, as it said it. Boxed, as it is
    /// far larger than the host's words of any other answer.
    Server(Box<Reported>),
    /// The host or its driver could not run the statement, in its words.
    Unrun(String),
    /// Anything else, in the host's words.
    Other(String),
}

/// What the host said may quote a value or the address, so it is not shown.
impl fmt::Debug for Unserved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self {
            Self::Server(server) => return f.debug_tuple("Server").field(server).finish(),
            Self::Unconnected(_) => "Unconnected",
            Self::Unconverted(_) => "Unconverted",
            Self::Unrun(_) => "Unrun",
            Self::Other(_) => "Other",
        };
        write!(f, "{kind}({REDACTED})")
    }
}
