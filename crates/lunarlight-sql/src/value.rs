//! The types an application binds to its statements and reads from their
//! rows.
//!
//! What every database behind the port carries is four kinds of value:
//! `NULL`, an integer, text and bytes. A Rust type is bound as one of them
//! and read back from one, and a value that does not fit the type asked
//! for is refused by its column's number, never by what it holds.

use lunarlight_said::Message;
use lunarlight_store::Value;

use crate::database::SqlError;
use crate::messages;

/// A value an application binds to a parameter of its statement.
///
/// There is no `u64`, `usize` or float among them: an integer is kept as
/// an `i64`, and a fraction as text the statement casts, as
/// [`Value`] says. A `bool` is bound as `1` or `0`, for a column that holds
/// an integer, which is what SQLite has in place of a boolean.
pub trait Param {
    /// The value it is bound as.
    fn value(self) -> Value;
}

impl Param for Value {
    fn value(self) -> Value {
        self
    }
}

impl Param for i64 {
    fn value(self) -> Value {
        Value::Integer(self)
    }
}

/// Integers that every `i64` holds, bound as one.
macro_rules! widened {
    ($($integer:ty),+) => {$(
        impl Param for $integer {
            fn value(self) -> Value {
                Value::Integer(i64::from(self))
            }
        }
    )+};
}

widened!(i8, i16, i32, u8, u16, u32);

impl Param for bool {
    fn value(self) -> Value {
        Value::Integer(i64::from(self))
    }
}

impl Param for String {
    fn value(self) -> Value {
        Value::Text(self)
    }
}

impl Param for &str {
    fn value(self) -> Value {
        Value::Text(self.to_owned())
    }
}

impl Param for &String {
    fn value(self) -> Value {
        Value::Text(self.clone())
    }
}

impl Param for Vec<u8> {
    fn value(self) -> Value {
        Value::Bytes(self)
    }
}

impl Param for &[u8] {
    fn value(self) -> Value {
        Value::Bytes(self.to_vec())
    }
}

/// Nothing is `NULL`.
impl<P: Param> Param for Option<P> {
    fn value(self) -> Value {
        self.map_or(Value::Null, Param::value)
    }
}

/// The values bound to a statement's parameters, `$1` first.
///
/// A tuple of [`Param`]s is one, `()` is none, and a `Vec<Value>` is the
/// values it holds, for a statement whose parameters are counted as the
/// program runs.
pub trait Params {
    /// The values, in order.
    fn values(self) -> Vec<Value>;
}

impl Params for () {
    fn values(self) -> Vec<Value> {
        vec![]
    }
}

impl Params for Vec<Value> {
    fn values(self) -> Vec<Value> {
        self
    }
}

/// A tuple of params, as many as each list names.
macro_rules! params {
    ($(($($param:ident $bound:ident),+))+) => {$(
        impl<$($param: Param),+> Params for ($($param,)+) {
            fn values(self) -> Vec<Value> {
                let ($($bound,)+) = self;
                vec![$($bound.value()),+]
            }
        }
    )+};
}

params! {
    (A a)
    (A a, B b)
    (A a, B b, C c)
    (A a, B b, C c, D d)
    (A a, B b, C c, D d, E e)
    (A a, B b, C c, D d, E e, F f)
    (A a, B b, C c, D d, E e, F f, G g)
    (A a, B b, C c, D d, E e, F f, G g, H h)
    (A a, B b, C c, D d, E e, F f, G g, H h, I i)
    (A a, B b, C c, D d, E e, F f, G g, H h, I i, J j)
    (A a, B b, C c, D d, E e, F f, G g, H h, I i, J j, K k)
    (A a, B b, C c, D d, E e, F f, G g, H h, I i, J j, K k, L l)
}

/// A type a column of a row is read as.
pub trait Field: Sized {
    /// What it is, as the end of the message by which an error says that a
    /// column "holds no" such thing.
    fn wanted() -> Message<'static>;

    /// It, from `value`, or `None` where `value` holds no such thing.
    fn field(value: Value) -> Option<Self>;
}

impl Field for Value {
    fn wanted() -> Message<'static> {
        messages::wanted_value()
    }

    fn field(value: Value) -> Option<Self> {
        Some(value)
    }
}

impl Field for i64 {
    fn wanted() -> Message<'static> {
        messages::wanted_integer()
    }

    fn field(value: Value) -> Option<Self> {
        match value {
            Value::Integer(integer) => Some(integer),
            _ => None,
        }
    }
}

/// Integers read from an `i64` they fit in, and refused where it does not.
macro_rules! narrowed {
    ($($integer:ty => $wanted:expr),+) => {$(
        impl Field for $integer {
            fn wanted() -> Message<'static> {
                $wanted
            }

            fn field(value: Value) -> Option<Self> {
                Self::try_from(i64::field(value)?).ok()
            }
        }
    )+};
}

narrowed! {
    i8 => messages::wanted_fits_an("i8"),
    i16 => messages::wanted_fits_an("i16"),
    i32 => messages::wanted_fits_an("i32"),
    u8 => messages::wanted_fits_a("u8"),
    u16 => messages::wanted_fits_a("u16"),
    u32 => messages::wanted_fits_a("u32"),
    u64 => messages::wanted_fits_a("u64")
}

impl Field for bool {
    fn wanted() -> Message<'static> {
        messages::wanted_truth()
    }

    fn field(value: Value) -> Option<Self> {
        match i64::field(value)? {
            1 => Some(true),
            0 => Some(false),
            _ => None,
        }
    }
}

impl Field for String {
    fn wanted() -> Message<'static> {
        messages::wanted_text()
    }

    fn field(value: Value) -> Option<Self> {
        match value {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }
}

impl Field for Vec<u8> {
    fn wanted() -> Message<'static> {
        messages::wanted_bytes()
    }

    fn field(value: Value) -> Option<Self> {
        match value {
            Value::Bytes(bytes) => Some(bytes),
            _ => None,
        }
    }
}

/// `NULL` is nothing.
impl<F: Field> Field for Option<F> {
    fn wanted() -> Message<'static> {
        F::wanted()
    }

    fn field(value: Value) -> Option<Self> {
        match value {
            Value::Null => Some(None),
            value => F::field(value).map(Some),
        }
    }
}

/// A type a row is read as.
///
/// A tuple of [`Field`]s is one, as wide as the row, and a `Vec<Value>` is
/// the row as it came, however wide.
pub trait Row: Sized {
    /// It, from the values of `row`, in order.
    ///
    /// # Errors
    ///
    /// [`SqlError::Width`] where the row has another number of columns,
    /// and [`SqlError::Unfit`] where a column holds no value of its
    /// field's type.
    fn row(row: Vec<Value>) -> Result<Self, SqlError>;
}

impl Row for Vec<Value> {
    fn row(row: Vec<Value>) -> Result<Self, SqlError> {
        Ok(row)
    }
}

/// The field of the column `column`, counted from 1, from `value`.
fn read<F: Field>(value: Value, column: usize) -> Result<F, SqlError> {
    F::field(value).ok_or_else(|| SqlError::Unfit {
        column,
        wanted: F::wanted(),
    })
}

/// A tuple of fields, as wide as each list names, each with its column.
macro_rules! rows {
    ($($width:literal => ($($field:ident $value:ident $column:literal),+))+) => {$(
        impl<$($field: Field),+> Row for ($($field,)+) {
            fn row(row: Vec<Value>) -> Result<Self, SqlError> {
                let [$($value),+] = <[Value; $width]>::try_from(row).map_err(|row| {
                    SqlError::Width {
                        wanted: $width,
                        found: row.len(),
                    }
                })?;
                Ok(($(read::<$field>($value, $column)?,)+))
            }
        }
    )+};
}

rows! {
    1 => (A a 1)
    2 => (A a 1, B b 2)
    3 => (A a 1, B b 2, C c 3)
    4 => (A a 1, B b 2, C c 3, D d 4)
    5 => (A a 1, B b 2, C c 3, D d 4, E e 5)
    6 => (A a 1, B b 2, C c 3, D d 4, E e 5, F f 6)
    7 => (A a 1, B b 2, C c 3, D d 4, E e 5, F f 6, G g 7)
    8 => (A a 1, B b 2, C c 3, D d 4, E e 5, F f 6, G g 7, H h 8)
    9 => (A a 1, B b 2, C c 3, D d 4, E e 5, F f 6, G g 7, H h 8, I i 9)
    10 => (A a 1, B b 2, C c 3, D d 4, E e 5, F f 6, G g 7, H h 8, I i 9, J j 10)
    11 => (A a 1, B b 2, C c 3, D d 4, E e 5, F f 6, G g 7, H h 8, I i 9, J j 10, K k 11)
    12 => (A a 1, B b 2, C c 3, D d 4, E e 5, F f 6, G g 7, H h 8, I i 9, J j 10, K k 11, L l 12)
}

#[cfg(test)]
mod tests;
