//! What Postgres says went wrong, without any value or address it says it about.

use lunarlight_store::StoreError;
use tokio_postgres::Error;

/// The database could not be reached, or a transaction could not begin or end.
pub(crate) fn unconnected(error: &Error) -> StoreError {
    told(error, &named(error))
}

/// The statement at `place` could not be read. What Postgres says of it is about
/// the statement's own text: no value is bound yet.
pub(crate) fn unread(place: usize, error: &Error) -> StoreError {
    let said = error
        .as_db_error()
        .map_or_else(|| named(error), |database| database.message().to_owned());
    told(error, &format!("statement {place}: {said}"))
}

/// The statement at `place` failed as it ran.
pub(crate) fn unrun(place: usize, error: &Error) -> StoreError {
    told(error, &format!("statement {place}: {}", named(error)))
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

/// `error` as a store's, for `reason`. An error that is not the database's is of
/// the way there.
fn told(error: &Error, reason: &str) -> StoreError {
    match error.code() {
        Some(code) if !PASSING.iter().any(|class| code.code().starts_with(class)) => {
            StoreError::refused(reason)
        }
        _ => StoreError::unavailable(reason),
    }
}
