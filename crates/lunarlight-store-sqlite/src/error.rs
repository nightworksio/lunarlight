//! What SQLite says went wrong, without any value it says it about.

use lunarlight_store::{StoreError, sqlite};
use rusqlite::{Error, ffi};

/// The database could not be opened, or a transaction could not begin or end.
pub(crate) fn unopened(error: &Error) -> StoreError {
    told(error, &named(error))
}

/// The statement at `place` could not be read. What SQLite says of it is about
/// the statement's own text: no value is bound yet.
pub(crate) fn unread(place: usize, error: &Error) -> StoreError {
    let said = match error {
        Error::SqlInputError { msg, .. } => msg.clone(),
        error => error.to_string(),
    };
    told(error, &format!("statement {place}: {said}"))
}

/// The statement at `place` failed as it ran.
pub(crate) fn unrun(place: usize, error: &Error) -> StoreError {
    told(error, &format!("statement {place}: {}", named(error)))
}

/// The name of `error`, and not its message: once a statement runs, SQLite may
/// quote a value in that, such as a path that is not a JSON path. What it says of
/// these constraints is about the table alone. A trigger says what it likes, and
/// is not among them.
fn named(error: &Error) -> String {
    match error {
        Error::SqliteFailure(failure, Some(message))
            if sqlite::of_the_table(failure.extended_code) =>
        {
            message.clone()
        }
        Error::SqliteFailure(failure, _) => ffi::code_to_str(failure.extended_code).to_owned(),
        error => error.to_string(),
    }
}

/// `error` as a store's, for `reason`. What another process or the disk was in
/// the way of may work the next time, and the rest will not.
fn told(error: &Error, reason: &str) -> StoreError {
    let code = error.sqlite_error().map(|failure| failure.extended_code);
    if code.is_some_and(sqlite::may_work_later) {
        StoreError::unavailable(reason)
    } else {
        StoreError::refused(reason)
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
            assert_eq!(unopened(&failure(code)).failed(), failed, "{code}");
            assert_eq!(unrun(1, &failure(code)).failed(), failed, "{code}");
        }
        assert_eq!(unrun(1, &Error::InvalidQuery).failed(), FailedKind::Refused);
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
            assert_eq!(code.number, number, "{}", code.name);
            assert_eq!(ffi::Error::new(number).code, kind, "{}", code.name);
        }
        let table = [
            ffi::SQLITE_CONSTRAINT_CHECK,
            ffi::SQLITE_CONSTRAINT_FOREIGNKEY,
            ffi::SQLITE_CONSTRAINT_UNIQUE,
            ffi::SQLITE_CONSTRAINT_PRIMARYKEY,
            ffi::SQLITE_CONSTRAINT_NOTNULL,
        ];
        for (code, number) in sqlite::OF_THE_TABLE.iter().zip(table) {
            assert_eq!(code.number, number, "{}", code.name);
        }
        let extended = Error::SqliteFailure(ffi::Error::new(ffi::SQLITE_IOERR_READ), None);
        assert_eq!(unrun(1, &extended).failed(), FailedKind::Unavailable);
    }

    #[test]
    fn a_statement_that_ran_is_told_by_the_name_of_its_error() {
        assert_eq!(
            unrun(3, &failure(ffi::SQLITE_ERROR)).reason(),
            "statement 3: SQL logic error"
        );
        assert_eq!(
            unopened(&failure(ffi::SQLITE_FULL)).reason(),
            "database or disk is full"
        );
        assert_eq!(
            unrun(1, &Error::InvalidParameterCount(2, 1)).reason(),
            "statement 1: Wrong number of parameters passed to query. Got 2, needed 1"
        );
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
            let told = unrun(1, &failure(code));
            assert_eq!(told.reason(), "statement 1: 'a value' is wrong");
        }
        let trigger = unrun(1, &failure(ffi::SQLITE_CONSTRAINT_TRIGGER));
        assert_eq!(trigger.reason(), "statement 1: constraint failed");
    }
}
