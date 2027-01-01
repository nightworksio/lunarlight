//! A statement's error, a list of migrations that cannot be made and a run
//! of them that failed, explained.
//!
//! Each error's own sentence is its problem's detail, which is kept for
//! the log and left out of the document a client is answered with, as
//! every problem's detail is. A fault of the database is explained as the
//! store explains it, so it reads the same whichever crate met it.

use lunarlight_problem::{Code, Explain, Problem};
use lunarlight_said::Says;

use crate::database::SqlError;
use crate::messages;
use crate::migration::SetError;
use crate::migrator::MigrationError;
use crate::page::CursorError;
use crate::seed::SeedError;

/// The problem of `code` that `fault` explains itself as, a fault of the
/// store or of a statement, its detail `error`'s own sentence, which holds
/// the fault's.
fn stored(code: Code, fault: &impl Explain, error: &impl Says) -> Problem {
    fault.explain(code).detailed(error)
}

/// A statement written against another layout than its database's, or a
/// database that did not run it, which the store explains.
impl Explain for SqlError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Store(fault) => return stored(code, fault, self),
            Self::Unbound { .. } | Self::Unused { .. } => (
                messages::explained_values_what(),
                messages::explained_values_todo(),
            ),
            Self::Width { .. }
            | Self::Unfit { .. }
            | Self::Missing { .. }
            | Self::Taken { .. }
            | Self::Null { .. }
            | Self::Mistyped { .. } => (
                messages::explained_row_what(),
                messages::explained_row_todo(),
            ),
            Self::Unnamed => (
                messages::explained_unnamed_what(),
                messages::explained_unnamed_todo(),
            ),
            Self::Twice { .. } => (
                messages::explained_twice_what(),
                messages::explained_twice_todo(),
            ),
            Self::NoRow | Self::Rows { .. } => (
                messages::explained_rows_what(),
                messages::explained_rows_todo(),
            ),
        };
        Problem::saying(code, &what, &messages::explained_unagreed(), &todo).detailed(self)
    }
}

/// A cursor a client sent back that no page is read by: the client's to
/// mend, by asking for the first page.
impl Explain for CursorError {
    fn explain(&self, code: Code) -> Problem {
        let what = match self {
            Self::Long | Self::Unreadable | Self::Forged => messages::explained_cursor_foreign(),
            Self::Unfit => messages::explained_cursor_unfit(),
        };
        let todo = messages::explained_cursor_todo();
        Problem::saying(code, &what, &messages::explained_unpaged(), &todo).detailed(self)
    }
}

/// A factory whose rows were not made, or were made and not kept, which
/// the statement's own error explains.
impl Explain for SeedError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Sql(fault) => return stored(code, fault, self),
            Self::Twice { .. } | Self::Unknown { .. } => (
                messages::explained_factory_what(),
                messages::explained_factory_todo(),
            ),
            Self::Random(_) => (
                messages::explained_random_what(),
                messages::explained_random_todo(),
            ),
        };
        Problem::saying(code, &what, &messages::explained_unseeded(), &todo).detailed(self)
    }
}

/// A list of migrations that cannot be made as the program gives it, or
/// that is not one of the application's.
impl Explain for SetError {
    fn explain(&self, code: Code) -> Problem {
        let unlisted = messages::explained_list_what();
        let (what, todo) = match self {
            Self::Version { .. } => (unlisted, messages::explained_list_version()),
            Self::Twice { .. } => (unlisted, messages::explained_list_twice()),
            Self::File { .. } => (unlisted, messages::explained_list_file()),
            Self::History { .. } => (
                messages::explained_history_what(),
                messages::explained_history_todo(),
            ),
        };
        Problem::saying(code, &what, &messages::explained_unmigrated(), &todo).detailed(self)
    }
}

/// A run of migrations that did not run them, or a repair that was not
/// made; a fault of the database or of its lease is explained as the
/// store explains it.
impl Explain for MigrationError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Layout(fault) => return stored(code, fault, self),
            Self::Unreached { error: fault, .. } => return stored(code, fault, self),
            Self::Busy { .. } => (
                messages::explained_busy_what(),
                messages::explained_busy_todo(),
            ),
            Self::LeaseForeign => (
                messages::explained_lease_foreign_what(),
                messages::explained_lease_foreign_todo(),
            ),
            Self::LeaseLost { .. } => (
                messages::explained_lease_lost_what(),
                messages::explained_lease_lost_todo(),
            ),
            Self::Failed { .. } => (
                messages::explained_failed_what(),
                messages::explained_failed_todo(),
            ),
            Self::Unfinished { .. } => (
                messages::explained_unfinished_what(),
                messages::explained_unfinished_todo(),
            ),
            Self::Moved { .. } => (
                messages::explained_moved_what(),
                messages::explained_moved_todo(),
            ),
            Self::Foreign { .. } => (
                messages::explained_foreign_what(),
                messages::explained_foreign_todo(),
            ),
            Self::Changed { .. } | Self::Unlisted { .. } | Self::OutOfOrder { .. } => (
                messages::explained_others_what(),
                messages::explained_others_todo(),
            ),
            Self::Control { .. } => (
                messages::explained_control_what(),
                messages::explained_control_todo(),
            ),
            Self::Missing { .. } => (
                messages::explained_missing_what(),
                messages::explained_missing_todo(),
            ),
        };
        Problem::saying(code, &what, &messages::explained_unmigrated(), &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use std::fmt;

    use lunarlight_store::{MigrateError, StoreError};

    use super::*;
    use crate::Field as _;
    use crate::migrator::Kept;

    const UNAGREED: &str = "Nothing was done: the application and its database do not agree.";
    const UNSEEDED: &str = "No row was made, and none was kept.";
    const UNPAGED: &str = "No page was read.";
    const UNMIGRATED: &str = "The application does not start, so it serves nothing.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        FAILED = "ACME-1" { status: 500, title: "Failed", docs: "See the detail." }
    }

    /// Each error's problem: its code, words in each part, and its own
    /// sentence as the detail.
    fn assert_explained(error: &(impl Explain + fmt::Display)) -> Problem {
        let problem = error.explain(FAILED);
        assert_eq!(problem.code(), FAILED);
        for part in [problem.what(), problem.means(), problem.todo()] {
            assert!(!part.is_empty(), "{error}");
        }
        assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        problem
    }

    #[test]
    fn each_error_of_a_statement_explains_itself() {
        for error in [
            SqlError::Unbound { number: 2 },
            SqlError::Unused { number: 3 },
            SqlError::Width {
                wanted: 2,
                found: 3,
            },
            SqlError::Unfit {
                column: 1,
                wanted: i64::wanted(),
            },
            SqlError::Unnamed,
            SqlError::Twice {
                column: "id".to_owned(),
            },
            SqlError::Missing {
                column: "owner".to_owned(),
            },
            SqlError::Taken {
                column: "owner".to_owned(),
            },
            SqlError::Null {
                column: "rank".to_owned(),
            },
            SqlError::Mistyped {
                column: "rank".to_owned(),
                wanted: i64::wanted(),
            },
            SqlError::NoRow,
            SqlError::Rows { found: 2 },
        ] {
            assert_eq!(assert_explained(&error).means(), UNAGREED);
        }
    }

    #[test]
    fn each_cursor_that_is_refused_explains_itself() {
        let handed = assert_explained(&CursorError::Forged);
        for error in [CursorError::Long, CursorError::Unreadable] {
            let problem = assert_explained(&error);
            assert_eq!(problem.means(), UNPAGED);
            assert_eq!(problem.what(), handed.what());
        }
        let unfit = assert_explained(&CursorError::Unfit);
        assert_eq!(unfit.means(), UNPAGED);
        assert_ne!(unfit.what(), handed.what());
        assert_eq!(unfit.todo(), handed.todo());
    }

    #[test]
    fn each_factory_whose_rows_were_not_made_explains_itself() {
        let twice = assert_explained(&SeedError::Twice {
            column: "id".to_owned(),
        });
        let unknown = assert_explained(&SeedError::Unknown {
            column: "ownr".to_owned(),
        });
        assert_eq!(twice.means(), UNSEEDED);
        assert_eq!(unknown.what(), twice.what());
        let unavailable = lunarlight_rand::RandomError::unavailable("no source");
        let random = assert_explained(&SeedError::Random(unavailable));
        assert_eq!(random.means(), UNSEEDED);
        assert_ne!(random.what(), twice.what());
        // A statement's error is explained as the statement explains it.
        let unbound = SqlError::Unbound { number: 2 };
        let kept = assert_explained(&SeedError::Sql(unbound.clone()));
        assert_eq!(kept.what(), unbound.explain(FAILED).what());
        assert_eq!(kept.means(), UNAGREED);
    }

    #[test]
    fn a_fault_of_the_database_is_explained_as_the_store_explains_it() {
        let fault = StoreError::unavailable("no answer in 5s");
        let store = fault.explain(FAILED);
        for problem in [
            assert_explained(&SqlError::Store(fault.clone())),
            assert_explained(&MigrationError::Unreached {
                error: fault,
                ran: Box::default(),
            }),
        ] {
            assert_eq!(problem.what(), store.what());
            assert_eq!(problem.todo(), store.todo());
        }
        let layout = MigrateError::Foreign;
        let laid = assert_explained(&MigrationError::Layout(layout.clone()));
        assert_eq!(laid.what(), layout.explain(FAILED).what());
    }

    #[test]
    fn each_list_that_cannot_be_made_explains_itself() {
        for error in [
            SetError::Version { version: 0 },
            SetError::Twice { version: 1 },
            SetError::File {
                file: "notes.sql".to_owned(),
            },
            SetError::History {
                history: "app".to_owned(),
            },
        ] {
            assert_eq!(assert_explained(&error).means(), UNMIGRATED);
        }
    }

    #[test]
    fn each_run_that_failed_explains_itself() {
        let (version, name) = (1, "notes".to_owned());
        for error in [
            MigrationError::Foreign {
                ran: Box::default(),
            },
            MigrationError::Busy {
                holder: Some("web-2".to_owned()),
            },
            MigrationError::Busy { holder: None },
            MigrationError::LeaseForeign,
            MigrationError::LeaseLost {
                ran: Box::default(),
            },
            MigrationError::Changed {
                version,
                name: name.clone(),
                ran: Box::default(),
            },
            MigrationError::Unlisted {
                version,
                name: name.clone(),
            },
            MigrationError::OutOfOrder {
                version,
                name: name.clone(),
            },
            MigrationError::Unfinished {
                version,
                name: name.clone(),
                ran: Box::default(),
            },
            MigrationError::Moved {
                version,
                name: name.clone(),
                ran: Box::default(),
            },
            MigrationError::Control {
                version,
                name: name.clone(),
            },
            MigrationError::Failed {
                version,
                name,
                kept: Kept::Nothing,
                error: Box::new(StoreError::refused("no such table: nowhere")),
                ran: Box::default(),
            },
            MigrationError::Missing { version: 9 },
        ] {
            assert_eq!(assert_explained(&error).means(), UNMIGRATED);
        }
    }
}
