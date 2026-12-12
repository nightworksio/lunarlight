//! Layer 3, edges, runtime adapter: what every SQLite behind a JavaScript
//! binding has in common.
//!
//! Such a database takes and gives JavaScript's values, runs every statement of
//! a text it was given, and says what went wrong in a sentence. The backends that
//! reach one through its binding are written with what is here, so that they
//! answer as the native ones do, and a change to it is no change to the ports of
//! `lunarlight-store`.
//!
//! [`checked`] holds each statement to being one, [`at`] says which statement
//! an error is of, [`failed`] words what the database said without a value it
//! said it about, and [`number`] and [`integer`] carry an integer exactly or
//! not at all, the second naming the column it would not read. On
//! `wasm32-unknown-unknown`, `bound`, `read` and `message` convert values and
//! what was thrown, and `member` reads a member of what a binding answers.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod error;
mod text;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod value;

pub use error::failed;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use value::{bound, member, message, read};

use lunarlight_store::{Column, EXACT_INTEGER, Said, Statement, StoreError, Unreadable};

/// Whether each of `statements` is one statement, which a binding does not ask.
///
/// It runs every statement of a text it was given, and binds the values to the
/// last of them. A second one is how a value that was spliced into the first does
/// its harm.
///
/// # Errors
///
/// When a text holds no statement, or more than one.
pub fn checked(statements: &[Statement]) -> Result<(), StoreError> {
    (1..)
        .zip(statements)
        .try_for_each(|(place, statement)| at(place, text::one_statement(&statement.sql)))
}

/// `answered`, whose error says which statement it is of, counted from 1,
/// and keeps all that was said of it.
///
/// # Errors
///
/// Where `answered` is one.
pub fn at<T>(place: usize, answered: Result<T, StoreError>) -> Result<T, StoreError> {
    answered.map_err(|error| {
        let reason = format!("statement {place}: {}", error.reason());
        error.with_reason(reason)
    })
}

/// `integer` as the one number JavaScript has.
///
/// # Errors
///
/// When it is past [`EXACT_INTEGER`], where JavaScript would keep another.
pub fn number(integer: i64) -> Result<f64, StoreError> {
    let exact = integer.unsigned_abs() <= EXACT_INTEGER.unsigned_abs();
    let number = exact.then(|| integer.to_string().parse().ok());
    number.flatten().ok_or_else(rounded)
}

/// The integer that `number` is, which the column at `index` of a row,
/// called `name`, holds.
///
/// # Errors
///
/// When it is a fraction, or past [`EXACT_INTEGER`], where it may have been
/// another integer in the database. The reason names no column; the error's
/// [`Said`] names it and what it held, for a caller that words it.
pub fn integer(number: f64, index: usize, name: &str) -> Result<i64, StoreError> {
    let (held, why) = if number.fract() == 0.0 {
        // A whole number is written without a point, however large it is.
        let integer = number.to_string().parse::<i64>().ok();
        if let Some(exact) =
            integer.filter(|integer| integer.unsigned_abs() <= EXACT_INTEGER.unsigned_abs())
        {
            return Ok(exact);
        }
        (
            Unreadable::Rounded,
            "a column holds an integer past 2^53 - 1, which JavaScript rounds; cast it to text in the statement",
        )
    } else {
        (
            Unreadable::Fraction,
            "a column holds a fraction; cast it to text in the statement",
        )
    };
    let column = Column {
        index,
        name: name.to_owned(),
        held,
    };
    Err(StoreError::refused(why).with_said(Said::new(why).with_column(column)))
}

fn rounded() -> StoreError {
    StoreError::refused(
        "an integer is past 2^53 - 1, which JavaScript rounds; cast it to text in the statement",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_of_two_statements_is_told_by_its_place() {
        let one = Statement::query("SELECT 1", vec![]);
        let two = Statement::query("SELECT 1; SELECT 2", vec![]);
        assert_eq!(checked(&[one.clone(), one.clone()]), Ok(()));
        let reason = "statement 2: the text holds more than one statement";
        assert_eq!(checked(&[one, two]), Err(StoreError::refused(reason)));
        let busy = at::<()>(3, Err(StoreError::unavailable("busy")));
        assert_eq!(busy, Err(StoreError::unavailable("statement 3: busy")));
    }

    #[test]
    fn what_was_said_of_an_error_is_kept_as_its_place_is_told() {
        let said = Said::new("a column holds a fraction");
        let refused = StoreError::refused("a fraction").with_said(said.clone());
        let told = at::<()>(2, Err(refused)).unwrap_err();
        assert_eq!(told.reason(), "statement 2: a fraction");
        assert_eq!(told.said(), Some(&said));
    }

    #[test]
    fn an_integer_is_carried_exactly_or_not_at_all() {
        for (whole, float) in [
            (0, 0.0),
            (-7, -7.0),
            (EXACT_INTEGER, 9_007_199_254_740_991.0),
            (-EXACT_INTEGER, -9_007_199_254_740_991.0),
        ] {
            assert_eq!(number(whole), Ok(float));
            assert_eq!(integer(float, 0, "n"), Ok(whole));
        }
        assert_eq!(integer(-0.0, 0, "n"), Ok(0));
        for past in [EXACT_INTEGER + 1, -EXACT_INTEGER - 1, i64::MAX, i64::MIN] {
            assert_eq!(number(past), Err(rounded()));
        }
    }

    /// What the column at 2, called `n`, holding `number`, is refused with:
    /// its reason, and the kind its Said names it by.
    fn unread(number: f64) -> (String, Option<Column>) {
        let error = integer(number, 2, "n").unwrap_err();
        assert_eq!(error.failed(), lunarlight_store::FailedKind::Refused);
        let said = error.said().unwrap();
        assert_eq!(said.message().expose(), error.reason());
        (error.reason().to_owned(), said.column().cloned())
    }

    #[test]
    fn a_column_past_an_exact_integer_is_refused_and_named() {
        for past in [9_007_199_254_740_992.0, -9_007_199_254_740_992.0, 1e300] {
            let (reason, column) = unread(past);
            assert!(reason.contains("past 2^53 - 1"), "{reason}");
            let rounded = Column {
                index: 2,
                name: "n".to_owned(),
                held: Unreadable::Rounded,
            };
            assert_eq!(column, Some(rounded));
        }
    }

    #[test]
    fn a_column_of_a_fraction_is_refused_and_named() {
        for fraction in [1.5, -0.1, f64::NAN, f64::INFINITY] {
            let (reason, column) = unread(fraction);
            assert_eq!(
                reason,
                "a column holds a fraction; cast it to text in the statement"
            );
            let fraction = Column {
                index: 2,
                name: "n".to_owned(),
                held: Unreadable::Fraction,
            };
            assert_eq!(column, Some(fraction));
        }
    }
}
