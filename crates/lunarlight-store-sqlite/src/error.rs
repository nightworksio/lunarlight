//! What SQLite says went wrong, without any value it says it about.
//!
//! The reason of each error is printed anywhere, so it leaves out what SQLite
//! said once a statement runs. All that SQLite said is kept beside it, in the
//! error's [`Said`], and its source is what SQLite's words came from: its
//! result code, or the error of rusqlite's own.

use lunarlight_store::{Said, StoreError};
use lunarlight_store_sqlite_dialect as sqlite;
use rusqlite::{Error, ffi};

/// The database could not be opened, or a transaction could not begin or end.
pub(crate) fn unopened(error: Error) -> StoreError {
    let reason = named(&error);
    told(error, &reason)
}

/// The statement at `place` could not be read. What SQLite says of it is about
/// the statement's own text: no value is bound yet.
pub(crate) fn unread(place: usize, error: Error) -> StoreError {
    let said = match &error {
        Error::SqlInputError { msg, .. } => msg.clone(),
        error => error.to_string(),
    };
    told(error, &said).at_statement(place)
}

/// The statement at `place` failed as it ran.
pub(crate) fn unrun(place: usize, error: Error) -> StoreError {
    let reason = named(&error);
    told(error, &reason).at_statement(place)
}

/// The name of `error`, and not its message: once a statement runs, SQLite may
/// quote a value in that, such as a path that is not a JSON path. What it says of
/// these constraints is about the table alone. A trigger says what it likes, and
/// is not among them.
fn named(error: &Error) -> String {
    match error {
        Error::SqliteFailure(failure, Some(message))
            if sqlite::of_the_table(failure.extended_code.get()) =>
        {
            message.clone()
        }
        Error::SqliteFailure(failure, _) => {
            ffi::code_to_str(failure.extended_code.get()).to_owned()
        }
        error => error.to_string(),
    }
}

/// `error` as a store's, for `reason`, with all that SQLite said kept. What
/// another process or the disk was in the way of may work the next time, and
/// the rest will not.
fn told(error: Error, reason: &str) -> StoreError {
    let code = error
        .sqlite_error()
        .map(|failure| failure.extended_code.get());
    let told = if code.is_some_and(sqlite::may_work_later) {
        StoreError::unavailable(reason)
    } else {
        StoreError::refused(reason)
    };
    let told = told.with_said(said(&error));
    match error {
        // SQLite's message may quote a value: the chain goes on from what it
        // came from, the result code, whose words are SQLite's own.
        Error::SqliteFailure(failure, _) => told.with_source(failure),
        // Any other is rusqlite's own, whose words the reason already has, or
        // a statement that could not be read, quoted with its own text, which
        // holds no value: values are bound beside it.
        error => told.with_source(error),
    }
}

/// All that SQLite, or rusqlite, said of `error`.
fn said(error: &Error) -> Said {
    match error {
        Error::SqliteFailure(failure, message) => {
            let message = message.clone();
            Said::new(message.unwrap_or_else(|| failure.to_string()))
                .with_sqlite_code(failure.extended_code.get())
        }
        Error::SqlInputError {
            error,
            msg,
            sql,
            offset,
        } => Said::new(msg.as_str())
            .with_sqlite_code(error.extended_code.get())
            .with_statement(sql.as_str(), usize::try_from(*offset).ok()),
        error => Said::new(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_store::FailedKind;
    use rusqlite::ErrorCode;

    use super::*;

    fn failure(code: i32) -> Error {
        Error::SqliteFailure(ffi::Error::new(code), Some("'a value' is wrong".to_owned()))
    }

    #[test]
    fn what_may_work_the_next_time_is_told_from_what_will_not() {
        for (code, failed) in [
            (ffi::SQLITE_BUSY, FailedKind::Unavailable),
            (ffi::SQLITE_LOCKED, FailedKind::Unavailable),
            (ffi::SQLITE_IOERR, FailedKind::Unavailable),
            (ffi::SQLITE_FULL, FailedKind::Unavailable),
            (ffi::SQLITE_CANTOPEN, FailedKind::Unavailable),
            (ffi::SQLITE_PROTOCOL, FailedKind::Unavailable),
            (ffi::SQLITE_ERROR, FailedKind::Refused),
            (ffi::SQLITE_CONSTRAINT, FailedKind::Refused),
            (ffi::SQLITE_NOTADB, FailedKind::Refused),
        ] {
            assert_eq!(unopened(failure(code)).failed(), failed, "{code}");
            assert_eq!(unrun(1, failure(code)).failed(), failed, "{code}");
        }
        assert_eq!(unrun(1, Error::InvalidQuery).failed(), FailedKind::Refused);
    }

    #[test]
    fn the_shared_table_numbers_each_code_as_sqlite_does() {
        let later = [
            (ffi::SQLITE_BUSY, ErrorCode::DatabaseBusy),
            (ffi::SQLITE_LOCKED, ErrorCode::DatabaseLocked),
            (ffi::SQLITE_IOERR, ErrorCode::SystemIoFailure),
            (ffi::SQLITE_FULL, ErrorCode::DiskFull),
            (ffi::SQLITE_CANTOPEN, ErrorCode::CannotOpen),
            (ffi::SQLITE_PROTOCOL, ErrorCode::FileLockingProtocolFailed),
        ];
        for (code, (number, kind)) in sqlite::MAY_WORK_LATER.iter().zip(later) {
            assert_eq!(code.number(), number, "{}", code.name());
            assert_eq!(ffi::Error::new(number).code, kind, "{}", code.name());
        }
        let table = [
            ffi::SQLITE_CONSTRAINT_CHECK,
            ffi::SQLITE_CONSTRAINT_FOREIGNKEY,
            ffi::SQLITE_CONSTRAINT_UNIQUE,
            ffi::SQLITE_CONSTRAINT_PRIMARYKEY,
            ffi::SQLITE_CONSTRAINT_NOTNULL,
        ];
        for (code, number) in sqlite::OF_THE_TABLE.iter().zip(table) {
            assert_eq!(code.number(), number, "{}", code.name());
        }
        let extended = Error::SqliteFailure(ffi::Error::new(ffi::SQLITE_IOERR_READ), None);
        assert_eq!(unrun(1, extended).failed(), FailedKind::Unavailable);
    }

    #[test]
    fn a_statement_that_ran_is_told_by_the_name_of_its_error() {
        assert_eq!(
            unrun(3, failure(ffi::SQLITE_ERROR)).reason(),
            "statement 3: SQL logic error"
        );
        assert_eq!(
            unopened(failure(ffi::SQLITE_FULL)).reason(),
            "database or disk is full"
        );
        assert_eq!(
            unrun(1, Error::InvalidParameterCount(2, 1)).reason(),
            "statement 1: Wrong number of parameters passed to query. Got 2, needed 1"
        );
    }

    #[test]
    fn all_that_was_said_is_kept_and_the_chain_quotes_no_value() {
        let quoted = unrun(1, failure(ffi::SQLITE_CONSTRAINT_TRIGGER));
        let said = quoted.said().unwrap();
        assert_eq!(said.message().expose(), "'a value' is wrong");
        assert_eq!(said.sqlite_code(), Some(ffi::SQLITE_CONSTRAINT_TRIGGER));
        let source = std::error::Error::source(&quoted).map(ToString::to_string);
        assert_eq!(
            source.as_deref(),
            Some("Error code 1811: constraint failed")
        );

        let unsaid = Error::SqliteFailure(ffi::Error::new(ffi::SQLITE_BUSY), None);
        let busy = unopened(unsaid);
        let said = busy.said().unwrap();
        assert_eq!(said.message().expose(), "Error code 5: database is locked");
        assert_eq!(said.sqlite_code(), Some(ffi::SQLITE_BUSY));

        let own = unrun(1, Error::InvalidParameterCount(2, 1));
        let words = "Wrong number of parameters passed to query. Got 2, needed 1";
        assert_eq!(own.said().unwrap().message().expose(), words);
        assert_eq!(own.said().unwrap().sqlite_code(), None);
        let source = std::error::Error::source(&own).map(ToString::to_string);
        assert_eq!(source.as_deref(), Some(words));
    }

    #[test]
    fn a_constraint_of_the_table_says_which() {
        for code in [
            ffi::SQLITE_CONSTRAINT_CHECK,
            ffi::SQLITE_CONSTRAINT_FOREIGNKEY,
            ffi::SQLITE_CONSTRAINT_UNIQUE,
            ffi::SQLITE_CONSTRAINT_PRIMARYKEY,
            ffi::SQLITE_CONSTRAINT_NOTNULL,
        ] {
            let told = unrun(1, failure(code));
            assert_eq!(told.reason(), "statement 1: 'a value' is wrong");
        }
        let trigger = unrun(1, failure(ffi::SQLITE_CONSTRAINT_TRIGGER));
        assert_eq!(trigger.reason(), "statement 1: constraint failed");
    }
}
