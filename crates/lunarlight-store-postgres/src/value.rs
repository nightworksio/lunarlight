//! Values as Postgres has them.

use std::error::Error;

use bytes::BytesMut;
use lunarlight_store::{Column, Said, StoreError, Unreadable, Value};
use tokio_postgres::Row;
use tokio_postgres::types::{Format, FromSql, IsNull, ToSql, Type, to_sql_checked};

use crate::error::unrun;

/// A value bound to a parameter.
///
/// Postgres decides the type of a parameter from the statement. Numbers and text
/// are sent as text, which it reads as whatever that type is: a small integer, a
/// date, a UUID. So a statement needs no cast for what it needs none for in
/// SQLite.
#[derive(Debug)]
pub(crate) struct Bound<'a>(pub(crate) &'a Value);

impl ToSql for Bound<'_> {
    fn to_sql(&self, _: &Type, out: &mut BytesMut) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
        match self.0 {
            Value::Null => return Ok(IsNull::Yes),
            Value::Integer(integer) => out.extend_from_slice(integer.to_string().as_bytes()),
            Value::Text(text) => out.extend_from_slice(text.as_bytes()),
            Value::Bytes(bytes) => out.extend_from_slice(bytes),
        }
        Ok(IsNull::No)
    }

    fn accepts(_: &Type) -> bool {
        true
    }

    fn encode_format(&self, _: &Type) -> Format {
        match self.0 {
            Value::Bytes(_) => Format::Binary,
            Value::Null | Value::Integer(_) | Value::Text(_) => Format::Text,
        }
    }

    to_sql_checked!();
}

/// The values of `row`, which the statement at `place` returned.
pub(crate) fn values(row: &Row, place: usize) -> Result<Vec<Value>, StoreError> {
    let columns = row.columns().iter().enumerate();
    columns
        .map(|(index, column)| match *column.type_() {
            Type::INT2 => held(row, index, place, |integer: i16| i64::from(integer).into()),
            Type::INT4 => held(row, index, place, |integer: i32| i64::from(integer).into()),
            Type::INT8 => held(row, index, place, Value::Integer),
            Type::TEXT | Type::VARCHAR | Type::BPCHAR | Type::NAME => {
                held(row, index, place, Value::Text)
            }
            Type::BYTEA => held(row, index, place, Value::Bytes),
            ref other => Err(typed(index, column.name(), other, place)),
        })
        .collect()
}

/// Why the column at `index`, called `name`, is not read: it is of the type
/// `other`, which no [`Value`] holds.
///
/// The reason names no column; the error's [`Said`] names it and its type,
/// for a caller that words it.
fn typed(index: usize, name: &str, other: &Type, place: usize) -> StoreError {
    let why = format!("a column is of the type {other}; cast it to text in the statement");
    let column = Column {
        index,
        name: name.to_owned(),
        held: Unreadable::Type(other.to_string()),
    };
    StoreError::refused(format_args!("statement {place}: {why}"))
        .with_said(Said::new(why).with_column(column))
}

/// The value at `index` of `row`.
fn held<'a, T: FromSql<'a>>(
    row: &'a Row,
    index: usize,
    place: usize,
    value: impl Fn(T) -> Value,
) -> Result<Value, StoreError> {
    let held: Option<T> = row.try_get(index).map_err(|error| unrun(place, error))?;
    Ok(held.map_or(Value::Null, value))
}
