//! Rows read by the names of their columns, into a type of the
//! application's.
//!
//! The port answers the rows of a statement with the names of their
//! columns, as the database reports them: the name a column is written
//! as, the one `AS` gives it, and each column of a `*` by its own. So a
//! row is read by those names, whatever order the statement lists its
//! columns in.
//!
//! What a database calls an expression given no name differs between
//! them, so one a field reads is given a name with `AS`.
//!
//! The names are the same for every row of an answer, so they are put in
//! order once an answer and each field is found among them by halving: an
//! answer of many rows asks no name of a row that it asked of the one
//! before.

use std::borrow::Cow;
use std::cmp::Ordering;

use lunarlight_store::Value;

use crate::database::SqlError;
use crate::value::Field;

/// A type a row is read as by the names of its columns: a struct of the
/// application's, each field read from the column it names.
///
/// It is written by hand, a line for each field: it asks [`Columns::get`]
/// for each column by its name, in any order, and reads no column it does
/// not name. Those lines are all a derive of it writes, and this crate
/// brings none.
///
/// ```
/// use lunarlight_sql::{Columns, Named, SqlError, Value};
///
/// #[derive(Debug, PartialEq)]
/// struct Note {
///     id: i64,
///     owner: String,
///     rank: Option<i32>,
/// }
///
/// impl Named for Note {
///     fn named(columns: &mut Columns<'_>) -> Result<Self, SqlError> {
///         Ok(Self {
///             id: columns.get("id")?,
///             owner: columns.get("owner")?,
///             rank: columns.get("rank")?,
///         })
///     }
/// }
///
/// let names = ["rank".to_owned(), "id".to_owned(), "owner".to_owned()];
/// let row = vec![Value::Null, Value::Integer(7), Value::Text("ada".to_owned())];
/// let note = Note::named(&mut Columns::new(&names, row)?)?;
/// assert_eq!(note, Note { id: 7, owner: "ada".to_owned(), rank: None });
///
/// let short = Note::named(&mut Columns::new(&names[..2], vec![Value::Null, Value::Integer(7)])?);
/// assert_eq!(short, Err(SqlError::Missing { column: "owner".to_owned() }));
/// # Ok::<(), SqlError>(())
/// ```
pub trait Named: Sized {
    /// It, from the columns of one row.
    ///
    /// # Errors
    ///
    /// As [`Columns::get`] says, for the first column that cannot be read.
    fn named(columns: &mut Columns<'_>) -> Result<Self, SqlError>;
}

/// A column's name, and the place of its value in a row.
type Placed<'n> = (&'n str, usize);

/// The order of `one` and `other`, whatever the case of their ASCII
/// letters.
fn compared(one: &str, other: &str) -> Ordering {
    let one = one.as_bytes().iter().map(u8::to_ascii_lowercase);
    one.cmp(other.as_bytes().iter().map(u8::to_ascii_lowercase))
}

/// Each of `names` with its place, in the order [`compared`] puts them in,
/// which has two columns of one name side by side.
fn placed(names: &[String]) -> Vec<Placed<'_>> {
    let mut placed: Vec<Placed<'_>> = names
        .iter()
        .enumerate()
        .map(|(place, name)| (name.as_str(), place))
        .collect();
    placed.sort_by(|(one, _), (other, _)| compared(one, other));
    placed
}

/// One row, each value beside the name of its column.
///
/// A value is handed over once, to the field that names its column, so a
/// text or bytes is moved and never copied.
#[derive(Debug)]
pub struct Columns<'n> {
    /// The names of its columns, as [`placed`] orders them: the row's own,
    /// or those every row of its answer shares.
    names: Cow<'n, [Placed<'n>]>,
    values: Vec<Option<Value>>,
}

impl<'n> Columns<'n> {
    /// The values of `row`, each under the name at its place in `names`,
    /// which are those the database reports for the answer the row is of.
    ///
    /// # Errors
    ///
    /// [`SqlError::Unnamed`] where the row has values and there is no
    /// name at all, and [`SqlError::Width`] where it has another number
    /// of values than there are names.
    pub fn new(names: &'n [String], row: Vec<Value>) -> Result<Self, SqlError> {
        Self::of(Cow::Owned(placed(names)), row)
    }

    /// The values of `row` under `names`, which [`placed`] put in order.
    fn of(names: Cow<'n, [Placed<'n>]>, row: Vec<Value>) -> Result<Self, SqlError> {
        if names.is_empty() && !row.is_empty() {
            return Err(SqlError::Unnamed);
        }
        if names.len() != row.len() {
            return Err(SqlError::Width {
                wanted: names.len(),
                found: row.len(),
            });
        }
        Ok(Self {
            names,
            values: row.into_iter().map(Some).collect(),
        })
    }

    /// The column `column`, read as an `F`.
    ///
    /// A name is compared whatever the case of its ASCII letters, as SQL
    /// compares one written without quotes: Postgres reports such a name
    /// in lower case and SQLite as it was written.
    ///
    /// # Errors
    ///
    /// [`SqlError::Missing`] where the row has no such column,
    /// [`SqlError::Twice`] where it has two of the name, so the field
    /// could be read from either,
    /// [`SqlError::Taken`] where it was read already,
    /// [`SqlError::Null`] where it holds `NULL` and `F` is no `Option`,
    /// and [`SqlError::Mistyped`] where it holds a value of another kind.
    /// Each names the column and never what it holds.
    pub fn get<F: Field>(&mut self, column: &str) -> Result<F, SqlError> {
        let named = || column.to_owned();
        let first = self
            .names
            .partition_point(|(name, _)| compared(name, column).is_lt());
        let mut held = self.names.iter().skip(first);
        let place = held
            .next()
            .filter(|(name, _)| name.eq_ignore_ascii_case(column))
            .map(|&(_, place)| place)
            .ok_or_else(|| SqlError::Missing { column: named() })?;
        if held
            .next()
            .is_some_and(|(name, _)| name.eq_ignore_ascii_case(column))
        {
            return Err(SqlError::Twice { column: named() });
        }
        let value = self
            .values
            .get_mut(place)
            .and_then(Option::take)
            .ok_or_else(|| SqlError::Taken { column: named() })?;
        let null = value == Value::Null;
        F::field(value).ok_or_else(|| {
            if null {
                SqlError::Null { column: named() }
            } else {
                SqlError::Mistyped {
                    column: named(),
                    wanted: F::wanted(),
                }
            }
        })
    }
}

/// The row `row` read as an `R`, its columns named `names`.
pub(crate) fn read<R: Named>(names: &[String], row: Vec<Value>) -> Result<R, SqlError> {
    R::named(&mut Columns::new(names, row)?)
}

/// Each of `rows` read as an `R`, their columns named `names`, which are
/// put in order once for all of them.
pub(crate) fn read_all<R: Named>(
    names: &[String],
    rows: Vec<Vec<Value>>,
) -> Result<Vec<R>, SqlError> {
    let placed = placed(names);
    rows.into_iter()
        .map(|row| R::named(&mut Columns::of(Cow::Borrowed(&placed), row)?))
        .collect()
}

#[cfg(test)]
mod tests;
