//! A database that runs statements in one transaction.

use std::fmt;
use std::future::Future;
use std::sync::Arc;

use lunarlight_secret::{Boxed, REDACTED};

use crate::error::StoreError;

/// The largest integer every host carries exactly, JavaScript's included:
/// 2^53 - 1. A database behind a JavaScript binding rounds a larger one.
pub const EXACT_INTEGER: i64 = 9_007_199_254_740_991;

/// A value bound to, or read from, a statement.
///
/// There is no fraction among them. A database behind a JavaScript binding
/// cannot tell `1.0` from `1`, so the answer would depend on the host: bind and
/// read a fraction as text, and cast it in the statement.
#[derive(Clone, PartialEq, Eq)]
pub enum Value {
    /// `NULL`.
    Null,
    /// An integer.
    Integer(i64),
    /// Text.
    Text(String),
    /// Bytes: a `BLOB`, or a `BYTEA` in Postgres.
    Bytes(Vec<u8>),
}

/// The kind of the value, and not the value: what is bound to a statement is
/// what an application keeps out of the statement's text, a credential among it.
impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self {
            Self::Null => return f.write_str("Null"),
            Self::Integer(_) => "Integer",
            Self::Text(_) => "Text",
            Self::Bytes(_) => "Bytes",
        };
        write!(f, "{kind}({REDACTED})")
    }
}

impl From<i64> for Value {
    fn from(integer: i64) -> Self {
        Self::Integer(integer)
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<Vec<u8>> for Value {
    fn from(bytes: Vec<u8>) -> Self {
        Self::Bytes(bytes)
    }
}

/// Nothing is `NULL`.
impl<V: Into<Value>> From<Option<V>> for Value {
    fn from(value: Option<V>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

/// What a statement answers with.
///
/// A database says which of the two it was asked for, because some have a call
/// for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answers {
    /// The rows it returns.
    Rows,
    /// How many rows it changed.
    Changes,
}

/// One statement, the values bound to its parameters in order, and what it
/// answers with.
///
/// A value reaches the database beside the text and never in it, so nothing a
/// value holds can be read as SQL. Build the text from what the program itself
/// knows, such as [`Dialect::at`], and hand over everything else as a parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    /// The SQL of one statement, with numbered parameters. Text that holds a
    /// second statement is refused.
    pub sql: String,
    /// The values bound to them.
    pub params: Vec<Value>,
    /// What it answers with.
    pub answers: Answers,
}

impl Statement {
    /// A statement that returns rows.
    ///
    /// Give each column a name of its own that is no number. A database behind a
    /// JavaScript binding may give a row as an object, which has one value for a
    /// name, and has the names that are numbers first.
    #[must_use]
    pub fn query(sql: impl Into<String>, params: Vec<Value>) -> Self {
        Self {
            sql: sql.into(),
            params,
            answers: Answers::Rows,
        }
    }

    /// A statement that changes rows or tables and returns none.
    #[must_use]
    pub fn change(sql: impl Into<String>, params: Vec<Value>) -> Self {
        Self {
            sql: sql.into(),
            params,
            answers: Answers::Changes,
        }
    }
}

/// The SQL a database speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dialect {
    /// SQLite's, which Cloudflare D1 and Durable Objects speak as well.
    Sqlite,
    /// Postgres's.
    Postgres,
}

impl Dialect {
    /// How a statement names its parameter at `place`, counted from 1.
    #[must_use]
    pub fn at(self, place: usize) -> String {
        match self {
            Self::Sqlite => format!("?{place}"),
            Self::Postgres => format!("${place}"),
        }
    }
}

/// What one statement of a transaction answered.
///
/// A statement that was asked for rows has those and no count, and one that was
/// asked what it changed has the count and no rows. The other half is empty
/// whatever the database says, so no caller comes to lean on one that says more.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Answer {
    /// The rows it returned.
    pub rows: Vec<Vec<Value>>,
    /// How many rows it changed itself. Those a trigger or a foreign key
    /// changed after it are not counted.
    pub changed: u64,
}

impl Answer {
    /// The answer of a statement that returned `rows`.
    #[must_use]
    pub const fn rows(rows: Vec<Vec<Value>>) -> Self {
        Self { rows, changed: 0 }
    }

    /// The answer of a statement that changed `changed` rows.
    #[must_use]
    pub const fn changed(changed: u64) -> Self {
        Self {
            rows: Vec::new(),
            changed,
        }
    }
}

/// A database that runs statements in one transaction.
///
/// The statements of a transaction are given all at once, because that is what
/// a database behind a binding or an HTTP call can do. One that depends on what
/// an earlier one found says so in its `WHERE`, and the count of what it changed
/// tells whether it did: that is a compare-and-set.
pub trait Sql: Sync {
    /// The SQL it speaks.
    fn dialect(&self) -> Dialect;

    /// Runs `statements` in one transaction, all or none, and answers each.
    ///
    /// # Errors
    ///
    /// When the database could not be reached or refused one of them. Nothing
    /// was kept where it refused. One that became unreachable may have kept
    /// them all the same.
    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send;
}

/// [`Sql`] as a trait object: every `Sql` is one.
///
/// `Sql` itself cannot be made into an object, because its method returns a
/// future of a type of its own. This is the same port with the future boxed, for
/// the caller that chooses a database at run time.
pub trait DynSql: Sync {
    /// The SQL it speaks.
    fn dialect_boxed(&self) -> Dialect;

    /// Runs `statements` in one transaction, as [`Sql::transaction`] does.
    ///
    /// # Errors
    ///
    /// As [`Sql::transaction`] says.
    fn transaction_boxed(
        &self,
        statements: Vec<Statement>,
    ) -> Boxed<'_, Result<Vec<Answer>, StoreError>>;
}

impl<S: Sql> DynSql for S {
    fn dialect_boxed(&self) -> Dialect {
        self.dialect()
    }

    fn transaction_boxed(
        &self,
        statements: Vec<Statement>,
    ) -> Boxed<'_, Result<Vec<Answer>, StoreError>> {
        Box::pin(self.transaction(statements))
    }
}

/// `Sql` for a type that stands for another database: each method asks the one
/// it stands for. The five impls below differ in that and in nothing else.
macro_rules! stands_for {
    ($(#[$why:meta])* [$($generics:tt)*] $type:ty: $dialect:ident $transaction:ident, $this:ident => $database:expr) => {
        $(#[$why])*
        impl<$($generics)*> Sql for $type {
            fn dialect(&self) -> Dialect {
                let $this = self;
                $database.$dialect()
            }

            async fn transaction(
                &self,
                statements: Vec<Statement>,
            ) -> Result<Vec<Answer>, StoreError> {
                let $this = self;
                $database.$transaction(statements).await
            }
        }
    };
}

stands_for! {
    /// A trait object answers as the database it erases, so code generic over
    /// [`Sql`] takes a `&dyn DynSql` or a `Box<dyn DynSql>` as it takes any
    /// other database, through the impls for references and boxes below.
    [] dyn DynSql + '_: dialect_boxed transaction_boxed, this => this
}
stands_for! {
    /// The same for an object that may also be sent to another thread, which is
    /// a type of its own.
    [] dyn DynSql + Send + '_: dialect_boxed transaction_boxed, this => this
}
stands_for! {
    /// A borrowed database is a database.
    [S: Sql + ?Sized] &S: dialect transaction, this => (**this)
}
stands_for! {
    /// An owned database is a database: `Box<dyn DynSql>` is how a host hands
    /// over the one it chose.
    [S: Sql + ?Sized] Box<S>: dialect transaction, this => (**this)
}
stands_for! {
    /// A shared database is a database. It asks `Send` of what it shares because
    /// an `Arc` is `Sync`, as a port must be, only where its content is both.
    [S: Sql + Send + ?Sized] Arc<S>: dialect transaction, this => (**this)
}

#[cfg(test)]
mod tests;
