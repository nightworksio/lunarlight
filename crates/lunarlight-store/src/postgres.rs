//! What the backends over Postgres read alike, written once for all of them:
//! a driver that speaks Postgres's protocol itself, and a host that hands
//! over what the server said in fields of its own.
//!
//! A [`StoreError`] says whether the same call may work the next time.
//! Postgres says so by the class of its SQLSTATE, the code's first two
//! characters: an error of a class of [`MAY_WORK_LATER`] is about the
//! moment, and any other about the statement. And once a statement runs,
//! what Postgres says quotes the value it could not read, and while a
//! connection is made it quotes the login. So a backend tells the code and
//! the constraint in its place, as [`named`] words them, and keeps what the
//! server said in the error's [`Said`]: a [`Reported`] is what it said,
//! and [`Reported::told`] is that as a store's error.
//!
//! A host that runs a statement without saying how many parameters it has
//! answers too few or too many values in its driver's words, which say
//! neither that the statement was refused nor which one it was. [`checked`]
//! counts them in each statement's text before any is run, and [`bound`]
//! words the refusal alike for a backend that asks the server instead.
//! A backend of either kind holds each statement to leaving the transaction
//! to the store through [`uncontrolled`], which [`checked`] calls, so that
//! none ends it early.
//!
//! The refusal of a column of a type no [`Value`](crate::Value) holds is
//! here too, which [`typed`] words alike for every backend.

use std::fmt;

use lunarlight_secret::REDACTED;

use crate::scan::{Lexeme, Tokens};
use crate::{Column, Dialect, Said, Statement, StoreError, Unreadable};

/// The classes of SQLSTATE whose errors are about the moment and not about
/// the statement: a connection, a conflict with another transaction,
/// resources, a lock or an object in use, an operator or a timeout, and the
/// machine.
pub const MAY_WORK_LATER: [&str; 6] = ["08", "40", "53", "55", "57", "58"];

/// Whether an error of `sqlstate` may work the next time: whether it is of
/// a class of [`MAY_WORK_LATER`].
#[must_use]
pub fn may_work_later(sqlstate: &str) -> bool {
    MAY_WORK_LATER
        .iter()
        .any(|class| sqlstate.starts_with(class))
}

/// An error of `sqlstate` as a store's, for `reason`: unavailable where it
/// may work the next time, and refused where it will not.
#[must_use]
pub fn told(sqlstate: &str, reason: impl fmt::Display) -> StoreError {
    if may_work_later(sqlstate) {
        StoreError::unavailable(reason)
    } else {
        StoreError::refused(reason)
    }
}

/// The words an error of `sqlstate` is told by, and not its message: once a
/// statement runs, Postgres quotes the value it could not read, and while a
/// connection is made it quotes the login. The name of a `constraint` is
/// the table's own, so it is told.
#[must_use]
pub fn named(sqlstate: &str, constraint: Option<&str>) -> String {
    match constraint {
        Some(constraint) => format!("error {sqlstate} of the constraint {constraint}"),
        None => format!("error {sqlstate}"),
    }
}

/// An error as the server reports it, in the fields that every driver and
/// host hands over. A backend reads what it was given into one, and tells
/// it by [`told`](Self::told).
///
/// It is what a backend is handed, written out field by field, and not an
/// error of the store's: the error a caller meets is the [`StoreError`] it
/// is told as.
///
/// It is what a backend is handed, written out field by field, and not an
/// error of the store's: the error a caller meets is the [`StoreError`] it
/// is told as.
#[derive(Clone, PartialEq, Eq)]
pub struct Reported {
    /// How grave it is, such as `ERROR` or `FATAL`.
    pub severity: String,
    /// Its SQLSTATE, such as `23505`.
    pub sqlstate: String,
    /// The message, which may quote a value.
    pub message: String,
    /// The detail, which may quote a value.
    pub detail: Option<String>,
    /// The hint, which may quote a value.
    pub hint: Option<String>,
    /// The constraint it is of, whose name is the table's own.
    pub constraint: Option<String>,
}

impl Reported {
    /// The words it is told by, as [`named`] words them.
    #[must_use]
    pub fn named(&self) -> String {
        named(&self.sqlstate, self.constraint.as_deref())
    }

    /// All that the server said, for a caller that words it.
    #[must_use]
    pub fn said(&self) -> Said {
        let mut said = Said::new(self.message.as_str())
            .with_severity(self.severity.as_str())
            .with_sqlstate(self.sqlstate.as_str());
        if let Some(detail) = &self.detail {
            said = said.with_detail(detail.as_str());
        }
        if let Some(hint) = &self.hint {
            said = said.with_hint(hint.as_str());
        }
        if let Some(constraint) = &self.constraint {
            said = said.with_constraint(constraint.as_str());
        }
        said
    }

    /// It as a store's error, for `reason`, as [`told`] tells its SQLSTATE,
    /// with all that the server said kept in the error's [`Said`].
    #[must_use]
    pub fn told(&self, reason: impl fmt::Display) -> StoreError {
        told(&self.sqlstate, reason).with_said(self.said())
    }
}

/// What may quote a value is not shown: the message, the detail and the
/// hint.
impl fmt::Debug for Reported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hidden = |held: &Option<String>| held.as_ref().map(|_| REDACTED);
        f.debug_struct("Reported")
            .field("severity", &self.severity)
            .field("sqlstate", &self.sqlstate)
            .field("message", &REDACTED)
            .field("detail", &hidden(&self.detail))
            .field("hint", &hidden(&self.hint))
            .field("constraint", &self.constraint)
            .finish()
    }
}

/// Whether a statement of `parameters` parameters is given a value for
/// each, and no more: `given`.
///
/// # Errors
///
/// Where it is not. The reason says how many of each, and a backend says
/// which statement it is before it.
pub fn bound(parameters: usize, given: usize) -> Result<(), StoreError> {
    if parameters == given {
        return Ok(());
    }
    let why = format!(
        "it has {parameters} {} and was given {given} {}",
        if parameters == 1 {
            "parameter"
        } else {
            "parameters"
        },
        if given == 1 { "value" } else { "values" }
    );
    Err(StoreError::refused(why))
}

/// Whether each of `statements` is given a value for each of its
/// parameters, and no more, as Postgres numbers them: as many as the
/// highest `$n` its text names outside strings, quoted names, comments and
/// the bodies between dollar quotes.
///
/// A text is read as Postgres reads it with `standard_conforming_strings`
/// on, its default, where a backslash escapes nothing but in an `E'…'`
/// string.
///
/// It holds each to [`uncontrolled`] as well.
///
/// # Errors
///
/// Where one is not, as [`bound`] words it, or where one begins or ends a
/// transaction; the reason says which statement it is, counted from 1.
pub fn checked(statements: &[Statement]) -> Result<(), StoreError> {
    uncontrolled(statements)?;
    (1..).zip(statements).try_for_each(|(place, statement)| {
        let count = parameters(&statement.sql);
        bound(count, statement.params.len()).map_err(|error| error.at_statement(place))
    })
}

/// Whether each of `statements` leaves the transaction it is run in to the
/// store, for a backend that asks the server how many parameters each has
/// and so needs no more of [`checked`].
///
/// A statement that begins or ends a transaction would end the store's
/// early: what came before it is kept however the rest goes, what follows
/// runs in none, and a `BEGIN` leaves the connection inside one of its own.
///
/// # Errors
///
/// Where one begins or ends a transaction, as its first words say; the
/// reason says which statement it is, counted from 1.
pub fn uncontrolled(statements: &[Statement]) -> Result<(), StoreError> {
    (1..)
        .zip(statements)
        .try_for_each(|(place, statement)| statement.uncontrolled(place, Dialect::Postgres))
}

/// How many parameters Postgres gives the statement `sql`, as [`scan`]
/// reads it: as many as the highest `$n` it names, or none. One below that
/// which it does not name is a parameter all the same, which Postgres
/// refuses, as nothing tells its type.
///
/// [`scan`]: crate::scan
fn parameters(sql: &str) -> usize {
    Tokens::new(sql, Dialect::Postgres)
        .filter_map(|token| match token.kind {
            Lexeme::Dollar(number) => Some(number),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

/// What reading the column at `index` of a row, called `name`, of `kind`,
/// as Postgres names the type, is refused with. No [`Value`](crate::Value)
/// holds one, so a statement casts it to text, which every backend reads.
///
/// The reason names no column and no statement, which a backend tells
/// before it; the error's [`Said`] names the column and its type, for a
/// caller that words it.
#[must_use]
pub fn typed(index: usize, name: &str, kind: &str) -> StoreError {
    let why = format!("a column is of the type {kind}; cast it to text in the statement");
    let column = Column {
        index,
        name: name.to_owned(),
        held: Unreadable::Type(kind.to_owned()),
    };
    StoreError::refused(&why).with_said(Said::new(why).with_column(column))
}

#[cfg(test)]
mod tests;
