//! What Postgres says went wrong, without any value or address it says it about.
//!
//! The reason of each error is printed anywhere, so it leaves out what the
//! server said once a statement runs. All that the server said is kept beside
//! it, in the error's [`Said`]. An error that is not the server's is the
//! driver's, whose words quote nothing, and is the source of the store's; one
//! that is the server's has none, because the driver's error prints the
//! server's detail.
//!
//! Which of the server's errors may work the next time, and the words each
//! is told by, are `lunarlight-store`'s, which every backend over Postgres
//! reads alike.

use lunarlight_store::postgres::{self, ServerError};
use lunarlight_store::{Said, StoreError};
use tokio_postgres::Error;
use tokio_postgres::error::DbError;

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
    told(error, &said).at_statement(place)
}

/// The statement at `place` failed as it ran.
pub(crate) fn unrun(place: usize, error: Error) -> StoreError {
    let reason = named(&error);
    told(error, &reason).at_statement(place)
}

/// The code of `error` and its constraint, and not its message, as
/// [`postgres::named`] words them.
///
/// An error that is not the database's says what could not be done, and leaves the
/// address it could not be done at to its cause, which is not told.
pub(crate) fn named(error: &Error) -> String {
    let Some(database) = error.as_db_error() else {
        return error.to_string();
    };
    postgres::named(database.code().code(), database.constraint())
}

/// `error` as a store's, for `reason`, with all that was said of it kept. An
/// error that is not the database's is of the way there.
fn told(error: Error, reason: &str) -> StoreError {
    if let Some(database) = error.as_db_error() {
        // The driver's error prints the server's detail, so the chain stops
        // here.
        return server(database).told(reason);
    }
    let told = StoreError::unavailable(reason).with_said(said(&error));
    told.with_source(error)
}

/// All that was said of `error`: by the server, where it is the server's, and
/// otherwise the driver's words, which go on to their cause.
pub(crate) fn said(error: &Error) -> Said {
    error.as_db_error().map_or_else(
        || Said::new(error.to_string()),
        |database| server(database).said(),
    )
}

/// What the server said, in the fields every backend over Postgres reads.
fn server(database: &DbError) -> ServerError {
    ServerError {
        severity: database.severity().to_owned(),
        sqlstate: database.code().code().to_owned(),
        message: database.message().to_owned(),
        detail: database.detail().map(str::to_owned),
        hint: database.hint().map(str::to_owned),
        constraint: database.constraint().map(str::to_owned),
    }
}
