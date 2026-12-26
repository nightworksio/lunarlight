//! Statements an application wrote, run with their values over the port.

use std::fmt;
use std::future::Future;

use lunarlight_store::{Answer, Answers, Dialect, Sql, Statement, StoreError, Value, scan};

use crate::named::{self, Named};
use crate::value::{Field, Params, Row};

/// Why a statement was not run, or its rows not read.
///
/// No variant holds a value that was bound or read: what an application
/// binds is what it keeps out of its statements' text, a credential
/// among it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SqlError {
    /// The statement names a parameter that no value is given for: `$0`,
    /// or one past the values given.
    Unbound {
        /// The number it names.
        number: usize,
    },
    /// A value is given that the statement names no parameter for.
    /// Postgres refuses such a statement and SQLite does not, so it is
    /// refused here on both.
    Unused {
        /// The value's place, counted from 1.
        number: usize,
    },
    /// A row has another number of columns than its type reads.
    Width {
        /// How many its type reads.
        wanted: usize,
        /// How many it has.
        found: usize,
    },
    /// A column holds no value of the type it is read as.
    Unfit {
        /// The column, counted from 1.
        column: usize,
        /// What it was read as.
        wanted: &'static str,
    },
    /// The database named no column of the rows it answered, so none can
    /// be read by its name. Every database names them; an answer a test
    /// scripted does where it is made with `Answer::named`.
    Unnamed,
    /// A row has two columns of the name a field is read from, so it
    /// could be read from either: of a join, the `id` of both tables.
    /// The statement gives one of them another name with `AS`.
    Twice {
        /// The name they share.
        column: String,
    },
    /// A row has no column of the name a field is read from.
    Missing {
        /// The name the field asked for.
        column: String,
    },
    /// A column was read by two fields, and a value is handed to one.
    Taken {
        /// The column's name.
        column: String,
    },
    /// A column holds `NULL`, and is read as a type that holds a value.
    Null {
        /// The column's name.
        column: String,
    },
    /// A column read by its name holds no value of the type it is read as.
    Mistyped {
        /// The column's name.
        column: String,
        /// What it was read as.
        wanted: &'static str,
    },
    /// A statement asked for one row answered none.
    NoRow,
    /// A statement asked for one row, or none, answered more.
    Rows {
        /// How many it answered.
        found: usize,
    },
    /// The database could not be reached, or refused the statement.
    Store(StoreError),
}

impl SqlError {
    /// The kind of the error, in `snake_case`: the name a caller matches,
    /// whatever its message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unbound { .. } => "unbound",
            Self::Unused { .. } => "unused",
            Self::Width { .. } => "width",
            Self::Unfit { .. } => "unfit",
            Self::Unnamed => "unnamed",
            Self::Twice { .. } => "twice",
            Self::Missing { .. } => "missing",
            Self::Taken { .. } => "taken",
            Self::Null { .. } => "null",
            Self::Mistyped { .. } => "mistyped",
            Self::NoRow => "no_row",
            Self::Rows { .. } => "rows",
            Self::Store(_) => "store",
        }
    }
}

impl fmt::Display for SqlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unbound { number } => write!(
                f,
                "the statement names the parameter ${number}, and no value is given for it"
            ),
            Self::Unused { number } => write!(
                f,
                "value {number} is given, and the statement names no parameter ${number}"
            ),
            Self::Width { wanted, found } => {
                write!(f, "a row of {found} columns was read as one of {wanted}")
            }
            Self::Unfit { column, wanted } => {
                write!(f, "column {column} of a row holds no {wanted}")
            }
            Self::Unnamed => f.write_str("the database named no column of the rows it answered"),
            Self::Twice { column } => {
                write!(f, "a row has two columns `{column}`")
            }
            Self::Missing { column } => write!(f, "a row has no column `{column}`"),
            Self::Taken { column } => {
                write!(f, "the column `{column}` of a row was read twice")
            }
            Self::Null { column } => write!(
                f,
                "the column `{column}` of a row holds NULL, and is read as a value"
            ),
            Self::Mistyped { column, wanted } => {
                write!(f, "the column `{column}` of a row holds no {wanted}")
            }
            Self::NoRow => f.write_str("the statement answered no row, and one was asked for"),
            Self::Rows { found } => write!(
                f,
                "the statement answered {found} rows, and one at most was asked for"
            ),
            Self::Store(error) => write!(f, "the database did not run the statement: {error}"),
        }
    }
}

impl std::error::Error for SqlError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Store(error) => Some(error),
            _ => None,
        }
    }
}

impl From<StoreError> for SqlError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

/// A statement an application wrote, the values bound to it, and what it
/// answers with: one of a transaction that [`Database::together`] runs.
///
/// The text names its parameters `$1`, `$2` and on, in every dialect, and
/// is handed to a database that names them otherwise as that one does. A
/// value reaches the database beside the text and never in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bound {
    sql: String,
    params: Vec<Value>,
    answers: Answers,
    /// Whether the text names its parameters as the database does already.
    written: bool,
}

/// A statement another component wrote for the database it is run on, such
/// as the one that sends a message with the data it belongs to. It is
/// handed over as it is, its parameters named as that database names them.
impl From<Statement> for Bound {
    fn from(statement: Statement) -> Self {
        let Statement {
            sql,
            params,
            answers,
        } = statement;
        Self {
            sql,
            params,
            answers,
            written: true,
        }
    }
}

impl Bound {
    /// The statement `sql`, which returns rows, with `params` bound to it.
    #[must_use]
    pub fn rows(sql: impl Into<String>, params: impl Params) -> Self {
        Self {
            sql: sql.into(),
            params: params.values(),
            answers: Answers::Rows,
            written: false,
        }
    }

    /// The statement `sql`, which changes rows or tables and returns none,
    /// with `params` bound to it.
    #[must_use]
    pub fn change(sql: impl Into<String>, params: impl Params) -> Self {
        Self {
            sql: sql.into(),
            params: params.values(),
            answers: Answers::Changes,
            written: false,
        }
    }

    /// The statement as a database that speaks `dialect` is handed it.
    ///
    /// # Errors
    ///
    /// [`SqlError::Unbound`] where the text names a parameter no value is
    /// given for, and [`SqlError::Unused`] where a value is given that it
    /// names no parameter for. A statement that came written is read for
    /// neither.
    pub fn statement(&self, dialect: Dialect) -> Result<Statement, SqlError> {
        if self.written {
            return Ok(Statement {
                sql: self.sql.clone(),
                params: self.params.clone(),
                answers: self.answers,
            });
        }
        let (sql, named) = scan::numbered(&self.sql, dialect);
        let given = self.params.len();
        if let Some(&number) = named.iter().find(|&&number| number == 0 || number > given) {
            return Err(SqlError::Unbound { number });
        }
        if let Some(number) = (1..=given).find(|number| !named.contains(number)) {
            return Err(SqlError::Unused { number });
        }
        Ok(Statement {
            sql,
            params: self.params.clone(),
            answers: self.answers,
        })
    }
}

/// A database the application asks in SQL it wrote itself, over any
/// [`Sql`] the host has.
///
/// Nothing here builds a query. What it adds to the port is what each
/// call would otherwise repeat: one text for every dialect, the values
/// bound by their Rust types, and the rows read back as types of the
/// application's.
///
/// It clones where its port does, and each clone asks the one database.
#[derive(Clone)]
pub struct Database<S> {
    sql: S,
}

/// The database is not shown: it may hold the address it was reached at.
impl<S> fmt::Debug for Database<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Database").finish_non_exhaustive()
    }
}

impl<S: Sql> Database<S> {
    /// The database `sql`.
    #[must_use]
    pub const fn new(sql: S) -> Self {
        Self { sql }
    }

    /// The port it asks.
    #[must_use]
    pub const fn sql(&self) -> &S {
        &self.sql
    }

    /// The SQL it speaks.
    #[must_use]
    pub fn dialect(&self) -> Dialect {
        self.sql.dialect()
    }

    /// Runs `bound` alone, and answers what it answered.
    async fn alone(&self, bound: Result<Statement, SqlError>) -> Result<Answer, SqlError> {
        let answers = self.sql.transaction(vec![bound?]).await?;
        Ok(Answer::first(answers))
    }

    /// Runs `bound` alone, and answers the one row it answered, or `None`
    /// where it answered none.
    async fn single(
        &self,
        bound: Result<Statement, SqlError>,
    ) -> Result<Option<Vec<Value>>, SqlError> {
        Ok(self.single_named(bound).await?.1)
    }

    /// Runs `bound` alone, and answers the names of its columns and the
    /// one row it answered, or `None` where it answered none.
    async fn single_named(
        &self,
        bound: Result<Statement, SqlError>,
    ) -> Result<(Vec<String>, Option<Vec<Value>>), SqlError> {
        let Answer { names, rows, .. } = self.alone(bound).await?;
        let found = rows.len();
        let mut rows = rows.into_iter();
        match (rows.next(), rows.next()) {
            (None, _) => Ok((names, None)),
            (Some(row), None) => Ok((names, Some(row))),
            (Some(_), Some(_)) => Err(SqlError::Rows { found }),
        }
    }

    /// Every row `sql` answers with `params` bound to it, each read as an
    /// `R`.
    ///
    /// # Errors
    ///
    /// As [`SqlError`] says: where the values do not fit the parameters,
    /// where the database fails, and where a row is not an `R`.
    pub fn rows<R: Row>(
        &self,
        sql: &str,
        params: impl Params,
    ) -> impl Future<Output = Result<Vec<R>, SqlError>> + Send {
        let bound = Bound::rows(sql, params).statement(self.dialect());
        async move {
            let answer = self.alone(bound).await?;
            answer.rows.into_iter().map(R::row).collect()
        }
    }

    /// The row `sql` answers with `params` bound to it, or `None` where it
    /// answers none.
    ///
    /// # Errors
    ///
    /// As [`rows`](Self::rows), and [`SqlError::Rows`] where it answers
    /// more than one.
    pub fn optional<R: Row>(
        &self,
        sql: &str,
        params: impl Params,
    ) -> impl Future<Output = Result<Option<R>, SqlError>> + Send {
        let bound = Bound::rows(sql, params).statement(self.dialect());
        async move { self.single(bound).await?.map(R::row).transpose() }
    }

    /// The one row `sql` answers with `params` bound to it.
    ///
    /// # Errors
    ///
    /// As [`optional`](Self::optional), and [`SqlError::NoRow`] where it
    /// answers none.
    pub fn one<R: Row>(
        &self,
        sql: &str,
        params: impl Params,
    ) -> impl Future<Output = Result<R, SqlError>> + Send {
        let row = self.optional(sql, params);
        async move { row.await?.ok_or(SqlError::NoRow) }
    }

    /// The one value `sql` answers with `params` bound to it: a count, a
    /// sum, or the one column of the one row asked for.
    ///
    /// # Errors
    ///
    /// As [`one`](Self::one), read as a row of the one column.
    pub fn scalar<F: Field>(
        &self,
        sql: &str,
        params: impl Params,
    ) -> impl Future<Output = Result<F, SqlError>> + Send {
        let row = self.one::<(F,)>(sql, params);
        async move { row.await.map(|(value,)| value) }
    }

    /// Every row `sql` answers with `params` bound to it, each read as an
    /// `R` by the names of its columns, which are those the database
    /// reports: the name a column is written as, the one `AS` gives it,
    /// and each column of a `*` by its own.
    ///
    /// # Errors
    ///
    /// As [`rows`](Self::rows); then, of a row, [`SqlError::Unnamed`]
    /// where the answer names no column, [`SqlError::Width`] where the
    /// row has another number of values than the answer has names, and
    /// what [`Columns::get`](crate::Columns::get) refuses.
    pub fn rows_named<R: Named>(
        &self,
        sql: &str,
        params: impl Params,
    ) -> impl Future<Output = Result<Vec<R>, SqlError>> + Send {
        let bound = Bound::rows(sql, params).statement(self.dialect());
        async move {
            let Answer { names, rows, .. } = self.alone(bound).await?;
            let rows = rows.into_iter();
            rows.map(|row| named::read(&names, row)).collect()
        }
    }

    /// The row `sql` answers with `params` bound to it, read as an `R` by
    /// the names of its columns, or `None` where it answers none.
    ///
    /// # Errors
    ///
    /// As [`rows_named`](Self::rows_named), and [`SqlError::Rows`] where
    /// it answers more than one.
    pub fn optional_named<R: Named>(
        &self,
        sql: &str,
        params: impl Params,
    ) -> impl Future<Output = Result<Option<R>, SqlError>> + Send {
        let bound = Bound::rows(sql, params).statement(self.dialect());
        async move {
            let (names, row) = self.single_named(bound).await?;
            row.map(|row| named::read(&names, row)).transpose()
        }
    }

    /// The one row `sql` answers with `params` bound to it, read as an `R`
    /// by the names of its columns.
    ///
    /// # Errors
    ///
    /// As [`optional_named`](Self::optional_named), and
    /// [`SqlError::NoRow`] where it answers none.
    pub fn one_named<R: Named>(
        &self,
        sql: &str,
        params: impl Params,
    ) -> impl Future<Output = Result<R, SqlError>> + Send {
        let row = self.optional_named(sql, params);
        async move { row.await?.ok_or(SqlError::NoRow) }
    }

    /// Runs `sql` with `params` bound to it, and answers how many rows it
    /// changed itself.
    ///
    /// # Errors
    ///
    /// As [`SqlError`] says: where the values do not fit the parameters,
    /// and where the database fails.
    pub fn change(
        &self,
        sql: &str,
        params: impl Params,
    ) -> impl Future<Output = Result<u64, SqlError>> + Send {
        let bound = Bound::change(sql, params).statement(self.dialect());
        async move { Ok(self.alone(bound).await?.changed) }
    }

    /// Runs each of `statements` in one transaction, all or none, and
    /// answers each. One that depends on what an earlier one found says so
    /// in its `WHERE`, as the port says.
    ///
    /// # Errors
    ///
    /// As [`change`](Self::change), for any of them. Nothing was kept where
    /// the database refused one.
    ///
    /// The statements are bound before it returns, so what it answers
    /// borrows the database alone, and a list made in place may be dropped
    /// while it runs.
    pub fn together<'d>(
        &'d self,
        statements: &[Bound],
    ) -> impl Future<Output = Result<Vec<Answer>, SqlError>> + Send + use<'d, S> {
        let dialect = self.dialect();
        let statements: Result<Vec<Statement>, SqlError> = statements
            .iter()
            .map(|bound| bound.statement(dialect))
            .collect();
        async move { Ok(self.sql.transaction(statements?).await?) }
    }
}

#[cfg(test)]
mod tests;
