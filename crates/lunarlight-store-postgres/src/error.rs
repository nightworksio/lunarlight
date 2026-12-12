//! What Postgres says went wrong, without any value or address it says it about.
//!
//! The reason of each error is printed anywhere, so it leaves out what the
//! server said once a statement runs. All that the server said is kept beside
//! it, in the error's [`Said`]. An error that is not the server's is the
//! driver's, whose words quote nothing, and is the source of the store's; one
//! that is the server's has none, because the driver's error prints the
//! server's detail.

use lunarlight_store::{Said, StoreError};
use tokio_postgres::Error;

/// The database could not be reached, or a transaction could not begin or end.
pub(crate) fn unconnected(error: Error) -> StoreError {
    let reason = named(&error);
    told(error, &reason)
}

/// The statement at `place` could not be read. What Postgres says of it is about
/// the statement's own text: no value is bound yet.
pub(crate) fn unread(place: usize, error: Error) -> StoreError {
    let said = error
        .as_db_error()
        .map_or_else(|| named(&error), |database| database.message().to_owned());
    told(error, &format!("statement {place}: {said}"))
}

/// The statement at `place` failed as it ran.
pub(crate) fn unrun(place: usize, error: Error) -> StoreError {
    let reason = format!("statement {place}: {}", named(&error));
    told(error, &reason)
}

/// The code of `error`, and not its message. Once a statement runs, Postgres
/// quotes the value it could not read, and while a connection is made it quotes
/// the login. The name of a constraint is the table's own.
///
/// An error that is not the database's says what could not be done, and leaves the
/// address it could not be done at to its cause, which is not told.
pub(crate) fn named(error: &Error) -> String {
    let Some(database) = error.as_db_error() else {
        return error.to_string();
    };
    let code = database.code().code();
    match database.constraint() {
        Some(constraint) => format!("error {code} of the constraint {constraint}"),
        None => format!("error {code}"),
    }
}

/// The classes of error that are about the moment and not about the statement: a
/// connection, a conflict with another transaction, resources, a lock, an
/// operator or a timeout, and the machine.
const PASSING: [&str; 6] = ["08", "40", "53", "55", "57", "58"];

/// `error` as a store's, for `reason`, with all that was said of it kept. An
/// error that is not the database's is of the way there.
fn told(error: Error, reason: &str) -> StoreError {
    let told = match error.code() {
        Some(code) if !PASSING.iter().any(|class| code.code().starts_with(class)) => {
            StoreError::refused(reason)
        }
        _ => StoreError::unavailable(reason),
    };
    let told = told.with_said(said(&error));
    // The driver's error prints the server's detail, so the chain stops here.
    if error.as_db_error().is_some() {
        told
    } else {
        told.with_source(error)
    }
}

/// All that was said of `error`: by the server, where it is the server's, and
/// otherwise the driver's words, which go on to their cause.
pub(crate) fn said(error: &Error) -> Said {
    let Some(database) = error.as_db_error() else {
        return Said::new(error.to_string());
    };
    let mut said = Said::new(database.message())
        .with_severity(database.severity())
        .with_sqlstate(database.code().code());
    if let Some(detail) = database.detail() {
        said = said.with_detail(detail);
    }
    if let Some(hint) = database.hint() {
        said = said.with_hint(hint);
    }
    if let Some(constraint) = database.constraint() {
        said = said.with_constraint(constraint);
    }
    said
}
