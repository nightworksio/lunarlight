//! Rows made for a test, or for a database's first day: a factory says
//! once what a row of a table is, and makes as many as are asked for.
//!
//! A factory writes no SQL. It is given the `INSERT` the application
//! wrote and a name for each of its parameters, in their order, with what
//! makes each one's value: a value every row has, or one made for each row
//! from the row's number and a source of random bytes. A test then asks
//! for rows and says only what matters to it, by a column's name.
//!
//! The bytes come through the `Random` port, so a test that hands in a
//! seeded source makes the same rows in every run, and the rows are made
//! before anything is sent: [`Factory::rows`] answers them with no
//! database at all.

use std::fmt;
use std::future::Future;
use std::sync::Arc;

use lunarlight_rand::{Random, RandomError};
use lunarlight_store::{Sql, Value};

use crate::database::{Bound, Database, SqlError};
use crate::value::Param;

/// What makes the value of one column, for the row a [`Draw`] is at.
type Make = Arc<dyn Fn(&mut Draw<'_>) -> Value + Send + Sync>;

/// What a column's value is made from: the number of the row being made,
/// and bytes drawn from the source the factory was handed.
///
/// What it draws is for a test's rows, and spread only as evenly as a
/// remainder spreads it: nothing made here is fit to be a secret.
///
/// A source that has no bytes to give fails the rows being made, as
/// [`SeedError::Random`], and what a draw answers after that is not used.
pub struct Draw<'r> {
    random: &'r dyn Random,
    row: i64,
    failed: Option<RandomError>,
}

/// The row's number alone: the source may be the host's own.
impl fmt::Debug for Draw<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Draw")
            .field("row", &self.row)
            .finish_non_exhaustive()
    }
}

impl Draw<'_> {
    /// The number of the row being made: 1 for the first, unless the
    /// factory counts from another ([`Factory::counting_from`]), and one
    /// more for each row after it.
    #[must_use]
    pub const fn row(&self) -> i64 {
        self.row
    }

    /// Fills `bytes` from the source, and keeps why where it gave none.
    fn fill(&mut self, bytes: &mut [u8]) {
        if let Err(error) = self.random.fill(bytes) {
            self.failed = self.failed.take().or(Some(error));
        }
    }

    /// Eight bytes drawn, as a number.
    fn number(&mut self) -> u64 {
        let mut bytes = [0; 8];
        self.fill(&mut bytes);
        u64::from_le_bytes(bytes)
    }

    /// `count` bytes drawn.
    pub fn bytes(&mut self, count: usize) -> Vec<u8> {
        let mut bytes = vec![0; count];
        self.fill(&mut bytes);
        bytes
    }

    /// An integer drawn from `low` to `high`, both among those it may be,
    /// in whichever order they are given.
    pub fn integer(&mut self, low: i64, high: i64) -> i64 {
        let (low, high) = (low.min(high), low.max(high));
        let drawn = self.number();
        let count = high.abs_diff(low).checked_add(1);
        let offset = count.and_then(|count| drawn.checked_rem(count));
        // Every integer there is: the number drawn is one of as many.
        low.saturating_add_unsigned(offset.unwrap_or(drawn))
    }

    /// `count` lower-case letters drawn, `a` to `z`.
    pub fn letters(&mut self, count: usize) -> String {
        let letter = |byte: u8| char::from(b'a'.saturating_add(byte % 26));
        self.bytes(count).into_iter().map(letter).collect()
    }

    /// One of `of` drawn, or `None` where there is none to draw.
    pub fn pick<'a, T>(&mut self, of: &'a [T]) -> Option<&'a T> {
        let count = u64::try_from(of.len()).unwrap_or(u64::MAX);
        let at = self.number().checked_rem(count)?;
        of.get(usize::try_from(at).unwrap_or(usize::MAX))
    }
}

/// Why a factory's rows were not made, or not kept.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SeedError {
    /// The factory was given two columns of one name.
    Twice {
        /// The name they share.
        column: String,
    },
    /// A value was set for a column the factory has none of.
    Unknown {
        /// The name the value was set for.
        column: String,
    },
    /// The source of random bytes gave none.
    Random(RandomError),
    /// The rows were made, and the database did not keep them: none of
    /// them, as they are sent in one transaction.
    Sql(SqlError),
}

impl SeedError {
    /// The kind of the error, in `snake_case`: the name a caller matches,
    /// whatever its message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Twice { .. } => "twice",
            Self::Unknown { .. } => "unknown",
            Self::Random(_) => "random",
            Self::Sql(_) => "sql",
        }
    }
}

impl fmt::Display for SeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Twice { column } => {
                write!(f, "the factory is given two columns `{column}`")
            }
            Self::Unknown { column } => write!(
                f,
                "a value is set for `{column}`, and the factory has no such column"
            ),
            Self::Random(error) => write!(f, "the rows were not made: {error}"),
            Self::Sql(error) => write!(f, "the rows were not kept: {error}"),
        }
    }
}

impl std::error::Error for SeedError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Random(error) => Some(error),
            Self::Sql(error) => Some(error),
            Self::Twice { .. } | Self::Unknown { .. } => None,
        }
    }
}

impl From<SqlError> for SeedError {
    fn from(error: SqlError) -> Self {
        Self::Sql(error)
    }
}

/// What a row of one table is, and as many of them as are asked for.
///
/// It holds the `INSERT` the application wrote, and for each parameter of
/// it, in their order, a name and what makes its value. The names are the
/// factory's own, for [`set`](Self::set) to say which value a test cares
/// about, and are most readable as the columns the statement lists.
///
/// A factory is a value: [`set`](Self::set) answers another, so one
/// description of a row serves every test, each with its own few values.
///
/// ```
/// use lunarlight_moth_sql::{Factory, Value};
/// use lunarlight_rand::Undrawn;
///
/// let notes = Factory::new("INSERT INTO notes (id, owner, pinned) VALUES ($1, $2, $3)")
///     .column("id", |draw| draw.row())
///     .fixed("owner", "ada")
///     .fixed("pinned", false);
///
/// // These columns draw nothing, so a source that has nothing serves.
/// let rows = notes.clone().set("owner", "bo").rows(2, &Undrawn)?;
/// assert_eq!(rows, [
///     vec![Value::Integer(1), Value::Text("bo".to_owned()), Value::Integer(0)],
///     vec![Value::Integer(2), Value::Text("bo".to_owned()), Value::Integer(0)],
/// ]);
/// # Ok::<(), lunarlight_moth_sql::SeedError>(())
/// ```
#[derive(Clone)]
pub struct Factory {
    sql: String,
    columns: Vec<(String, Make)>,
    first: i64,
    fault: Option<SeedError>,
}

/// The statement and the names of its columns, and no value: a column's
/// value may be one a test keeps out of its output.
impl fmt::Debug for Factory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.columns.iter().map(|(name, _)| name.as_str()).collect();
        f.debug_struct("Factory")
            .field("sql", &self.sql)
            .field("columns", &names)
            .finish_non_exhaustive()
    }
}

impl Factory {
    /// A factory of the rows `sql` inserts: one statement, which names a
    /// parameter for each column the factory is then given.
    #[must_use]
    pub fn new(sql: impl Into<String>) -> Self {
        Self {
            sql: sql.into(),
            columns: Vec::new(),
            first: 1,
            fault: None,
        }
    }

    /// The factory, with the first fault found in what it was given kept
    /// for when its rows are asked for.
    fn faulted(mut self, fault: SeedError) -> Self {
        self.fault = self.fault.take().or(Some(fault));
        self
    }

    /// The factory, whose next parameter is the column `name`, its value
    /// made by `make` for each row.
    ///
    /// A name given twice is refused as [`SeedError::Twice`] when rows
    /// are asked for.
    #[must_use]
    pub fn column<P: Param>(
        mut self,
        name: impl Into<String>,
        make: impl Fn(&mut Draw<'_>) -> P + Send + Sync + 'static,
    ) -> Self {
        let name = name.into();
        if self.columns.iter().any(|(held, _)| *held == name) {
            return self.faulted(SeedError::Twice { column: name });
        }
        let make: Make = Arc::new(move |draw: &mut Draw<'_>| make(draw).value());
        self.columns.push((name, make));
        self
    }

    /// The factory, whose next parameter is the column `name`, which is
    /// `value` in every row.
    #[must_use]
    pub fn fixed(self, name: impl Into<String>, value: impl Param) -> Self {
        let value = value.value();
        self.column(name, move |_: &mut Draw<'_>| value.clone())
    }

    /// The factory, whose column `name` is `value` in every row, whatever
    /// made it before.
    ///
    /// A name the factory has no column of is refused as
    /// [`SeedError::Unknown`] when rows are asked for, so that a
    /// misspelt name does not leave a test with the value it meant to
    /// change.
    #[must_use]
    pub fn set(mut self, name: &str, value: impl Param) -> Self {
        let value = value.value();
        let Some((_, make)) = self.columns.iter_mut().find(|(held, _)| held == name) else {
            let column = name.to_owned();
            return self.faulted(SeedError::Unknown { column });
        };
        *make = Arc::new(move |_: &mut Draw<'_>| value.clone());
        self
    }

    /// The factory, whose first row is numbered `first` and not 1, for
    /// rows made beside those of another batch.
    #[must_use]
    pub fn counting_from(mut self, first: i64) -> Self {
        self.first = first;
        self
    }

    /// The values of `count` rows, each row's in the order of the
    /// statement's parameters, drawn from `random`. Nothing is sent.
    ///
    /// # Errors
    ///
    /// [`SeedError::Twice`] and [`SeedError::Unknown`] where the factory
    /// was given a column twice or a value for one it has none of, and
    /// [`SeedError::Random`] where `random` had no bytes to give.
    pub fn rows<R: Random>(&self, count: usize, random: &R) -> Result<Vec<Vec<Value>>, SeedError> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        let mut draw = Draw {
            random,
            row: self.first,
            failed: None,
        };
        let mut rows = Vec::new();
        for _ in 0..count {
            let makes = self.columns.iter();
            rows.push(makes.map(|(_, make)| make(&mut draw)).collect());
            draw.row = draw.row.saturating_add(1);
        }
        match draw.failed {
            Some(error) => Err(SeedError::Random(error)),
            None => Ok(rows),
        }
    }

    /// Makes `count` rows from `random`, inserts them into `database` in
    /// one transaction, all or none, and answers their values, each row's
    /// in the order of the statement's parameters.
    ///
    /// The rows are made before it returns, so what it answers borrows
    /// the database alone. No rows asks the database nothing.
    ///
    /// # Errors
    ///
    /// As [`rows`](Self::rows), and [`SeedError::Sql`] where the
    /// statement does not name a parameter for each column, or the
    /// database did not keep the rows.
    pub fn insert<'d, S: Sql, R: Random>(
        &self,
        database: &'d Database<S>,
        count: usize,
        random: &R,
    ) -> impl Future<Output = Result<Vec<Vec<Value>>, SeedError>> + Send + use<'d, S, R> {
        let made = self.rows(count, random);
        let sql = self.sql.clone();
        async move {
            let rows = made?;
            if rows.is_empty() {
                return Ok(rows);
            }
            let inserts = rows.iter().cloned();
            let bound: Vec<Bound> = inserts
                .map(|row| Bound::change(sql.as_str(), row))
                .collect();
            database.together(&bound).await?;
            Ok(rows)
        }
    }
}

#[cfg(test)]
mod tests;
