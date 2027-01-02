//! A database that runs statements in one transaction.

use std::fmt;

use lunarlight_secret::REDACTED;

use crate::error::StoreError;
use crate::scan;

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

impl Answers {
    /// Its name, as the vectors and anything a statement crosses name it:
    /// the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rows => "rows",
            Self::Changes => "changes",
        }
    }

    /// What a statement answers with of the name `name`, or `None` where
    /// it names neither.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        [Self::Rows, Self::Changes]
            .into_iter()
            .find(|answers| answers.name() == name)
    }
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
    /// second statement is refused, and so is one that begins or ends a
    /// transaction: the store begins and ends each itself.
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

    /// Refuses it, the statement at `place`, where it begins or ends a
    /// transaction, as `dialect` reads its first words.
    ///
    /// A store runs the statements of a transaction between a begin and an
    /// end of its own. A `COMMIT` among them would keep what came before it
    /// however the rest went, and leave what follows it in no transaction,
    /// so a store holds to all or none only where no statement ends its
    /// transaction for it. Every backend holds each statement to it before
    /// any is run.
    ///
    /// # Errors
    ///
    /// Where it does; the reason says which statement it is, counted from
    /// 1.
    pub fn uncontrolled(&self, place: usize, dialect: Dialect) -> Result<(), StoreError> {
        if scan::controls(&self.sql, dialect) {
            let why = concat!(
                "the statement begins or ends a transaction, ",
                "which the store begins and ends itself"
            );
            return Err(StoreError::refused(why).at_statement(place));
        }
        Ok(())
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
///
/// The rows come with the names of their columns, as the database reports
/// them: what the statement called a column, with `AS` or without. So a
/// caller reads a row by name whatever order the statement lists its
/// columns in, a `*` among them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Answer {
    /// The name of each column of the rows, in the order of a row's
    /// values, as the database reports it: `id` of `SELECT notes.id`, the
    /// name `AS` gave, and for an expression with none whatever the
    /// database calls it, which differs between them.
    ///
    /// Two columns of one name are named twice, as the database gives
    /// them. A database that hands a row over by its names and not by its
    /// places, as D1 does, names none for a statement that returned no
    /// row, and hands over one column of each name. A statement asked
    /// what it changed names none.
    pub names: Vec<String>,
    /// The rows it returned.
    pub rows: Vec<Vec<Value>>,
    /// How many rows it changed itself. Those a trigger or a foreign key
    /// changed after it are not counted.
    pub changed: u64,
}

impl Answer {
    /// The answer of a statement that returned `rows`, with no names: for
    /// a test that scripts an answer its reader takes by the order of its
    /// columns.
    #[must_use]
    pub const fn rows(rows: Vec<Vec<Value>>) -> Self {
        Self {
            names: Vec::new(),
            rows,
            changed: 0,
        }
    }

    /// The answer of a statement that returned `rows`, whose columns the
    /// database reports as `names`, in the order of a row's values.
    #[must_use]
    pub fn named<N: Into<String>>(
        names: impl IntoIterator<Item = N>,
        rows: Vec<Vec<Value>>,
    ) -> Self {
        Self {
            names: names.into_iter().map(Into::into).collect(),
            rows,
            changed: 0,
        }
    }

    /// The answer of a statement that changed `changed` rows.
    #[must_use]
    pub const fn changed(changed: u64) -> Self {
        Self {
            names: Vec::new(),
            rows: Vec::new(),
            changed,
        }
    }

    /// The first of `answers`, or an answer of no rows that changed none
    /// where there is none: what a transaction of one statement answered,
    /// its rows or the count of what it changed, read as every caller of
    /// one statement reads it.
    #[must_use]
    pub fn first(answers: Vec<Self>) -> Self {
        answers.into_iter().next().unwrap_or_default()
    }
}

lunarlight_port::port! {
    /// A database that runs statements in one transaction.
    ///
    /// The statements of a transaction are given all at once, because that is what
    /// a database behind a binding or an HTTP call can do. One that depends on what
    /// an earlier one found says so in its `WHERE`, and the count of what it changed
    /// tells whether it did: that is a compare-and-set.
    ///
    /// The statements of one transaction may see what another transaction kept
    /// between them, as Postgres at its default level does; a SQLite database,
    /// which takes its write lock first, sees nothing of the kind. So the floor
    /// every database holds is this: a read that a write depends on belongs in
    /// the write's own statement, in its `WHERE` or its `SET`, where the database
    /// reads it again under the row's lock. A value read by one statement and
    /// written back by the next may have been changed by another between them.
    ///
    /// A reference to a database, a `Box` of one and an `Arc` of one are each a
    /// database, and so is a `dyn DynSql`, so code generic over `Sql` takes any
    /// of them with no wrapper type between.
    pub trait Sql: Sync {
        /// The SQL it speaks.
        fn dialect(&self) -> Dialect => dialect_boxed;

        /// The most bytes one row it keeps holds, its texts and bytes
        /// together: the database's own number, as its documentation says.
        /// A database that names none below what a program holds answers
        /// `usize::MAX`, and refuses in its own words what it cannot keep.
        fn most_bytes(&self) -> usize => most_bytes_erased {
            usize::MAX
        }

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
        ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send => transaction_boxed;
    }

    /// [`Sql`] as a trait object: every `Sql` is one.
    ///
    /// `Sql` itself cannot be made into an object, because its method returns a
    /// future of a type of its own. This is the same port with the future boxed, for
    /// the caller that chooses a database at run time.
    pub trait DynSql;
}

#[cfg(test)]
mod tests;
