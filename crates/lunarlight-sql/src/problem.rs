//! A statement's error, a list of migrations that cannot be made and a run
//! of them that failed, explained.
//!
//! Each error's own sentence is its problem's detail, which is kept for
//! the log and left out of the document a client is answered with, as
//! every problem's detail is. A fault of the database is explained as the
//! store explains it, so it reads the same whichever crate met it.

use std::fmt;

use lunarlight_problem::{Code, Explain, Problem};

use crate::database::SqlError;
use crate::migration::SetError;
use crate::migrator::MigrationError;
use crate::page::CursorError;
use crate::seed::SeedError;

/// What it means that the application's statements and its database do
/// not agree: nothing was done, and asking again changes nothing.
const UNAGREED: &str = "Nothing was done: the application and its database do not agree.";

/// What it means that a factory's rows were not made.
const UNSEEDED: &str = "No row was made, and none was kept.";

/// What it means that a cursor was refused.
const UNPAGED: &str = "No page was read.";

/// What it means that the migrations did not run.
const UNMIGRATED: &str = "The application does not start, so it serves nothing.";

/// The problem of `code` that `fault` explains itself as, a fault of the
/// store or of a statement, its detail `error`'s own sentence, which holds
/// the fault's.
fn stored(code: Code, fault: &impl Explain, error: &impl fmt::Display) -> Problem {
    let store = fault.explain(code);
    Problem::of(code, [store.what(), store.means(), store.todo()], error)
}

/// A statement written against another layout than its database's, or a
/// database that did not run it, which the store explains.
impl Explain for SqlError {
    fn explain(&self, code: Code) -> Problem {
        let said = match self {
            Self::Store(fault) => return stored(code, fault, self),
            Self::Unbound { .. } | Self::Unused { .. } => [
                "A statement and the values given for it do not agree.",
                UNAGREED,
                "Give one value for each parameter the statement names, in its order.",
            ],
            Self::Width { .. }
            | Self::Unfit { .. }
            | Self::Missing { .. }
            | Self::Taken { .. }
            | Self::Null { .. }
            | Self::Mistyped { .. } => [
                "A row is not what the application reads it as.",
                UNAGREED,
                "Read each row as the columns the statement selects, each as the type it holds.",
            ],
            Self::Unnamed => [
                "The database named no column of the rows it answered.",
                UNAGREED,
                "Read the rows by the order of their columns, or have the answer name them.",
            ],
            Self::Twice { .. } => [
                "A statement answers two columns of one name, and a row is read by it.",
                UNAGREED,
                "Give one of the two columns another name with `AS`.",
            ],
            Self::NoRow | Self::Rows { .. } => [
                "A statement answered another number of rows than the application asked for.",
                UNAGREED,
                "Ask for as many rows as the statement can answer, as the detail says.",
            ],
        };
        Problem::of(code, said, self)
    }
}

/// A cursor a client sent back that no page is read by: the client's to
/// mend, by asking for the first page.
impl Explain for CursorError {
    fn explain(&self, code: Code) -> Problem {
        let what = match self {
            Self::Long | Self::Unreadable | Self::Forged => {
                "The cursor a page was asked for by is not one the application handed out."
            }
            Self::Unfit => "The cursor a page was asked for by is of another order of the rows.",
        };
        let todo = "Ask for the first page, and page on by the cursor each answer carries.";
        Problem::of(code, [what, UNPAGED, todo], self)
    }
}

/// A factory whose rows were not made, or were made and not kept, which
/// the statement's own error explains.
impl Explain for SeedError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Sql(fault) => return stored(code, fault, self),
            Self::Twice { .. } | Self::Unknown { .. } => (
                "A factory's columns are not those its rows are made of.",
                "Give the factory each column once, and set values for columns it has.",
            ),
            Self::Random(_) => (
                "The source of random bytes gave none for a factory's rows.",
                "Hand the factory a source that has bytes: a seeded one, in a test.",
            ),
        };
        Problem::of(code, [what, UNSEEDED, todo], self)
    }
}

/// A list of migrations that cannot be made as the program gives it, or
/// that is not one of the application's.
impl Explain for SetError {
    fn explain(&self, code: Code) -> Problem {
        let unlisted = "The program's list of migrations is not one.";
        let (what, todo) = match self {
            Self::Version { .. } => (unlisted, "Give each migration a version from 1 up."),
            Self::Twice { .. } => (unlisted, "Give each migration a version of its own."),
            Self::File { .. } => (
                unlisted,
                "Name each migration's file for its version and its name, as `0001_notes.sql`.",
            ),
            Self::History { .. } => (
                "The program gives the application two lists of migrations of one history.",
                "Give each list of migrations a history of its own.",
            ),
        };
        Problem::of(code, [what, UNMIGRATED, todo], self)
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
                "Another runner held the migrations' lease for longer than this one waits.",
                "Start it again once the other has finished, or give it more patience.",
            ),
            Self::LeaseForeign => (
                "The migrations' lease is kept where something else is.",
                "Keep the leases under a key of their own.",
            ),
            Self::LeaseLost { .. } => (
                "The migrations' lease was taken over while they ran.",
                "Start it again, each lease living longer than the longest migration runs.",
            ),
            Self::Failed { .. } => (
                "A migration failed.",
                "Mend it as the detail says, repair it where it is begun, and start again.",
            ),
            Self::Unfinished { .. } => (
                "A migration was begun and did not finish.",
                "Look at what it left, and repair it as undone or done.",
            ),
            Self::Foreign { .. } => (
                "The record of the migrations that ran holds a row that is not one.",
                "Check that this is the right database, and give the program one of its own.",
            ),
            Self::Changed { .. } | Self::Unlisted { .. } | Self::OutOfOrder { .. } => (
                "The migrations that ran are not the program's.",
                "Run the program whose migrations ran, or mend the list as the detail says.",
            ),
            Self::Control { .. } => (
                "A migration begins or ends a transaction of its own.",
                "Take out its own transaction's statements: it runs in its runner's.",
            ),
            Self::Missing { .. } => (
                "A repair names a migration the program does not list.",
                "Name the version of a migration the program lists.",
            ),
        };
        Problem::of(code, [what, UNMIGRATED, todo], self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_store::{MigrateError, StoreError};

    use super::*;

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
                wanted: "i64",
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
                wanted: "an integer",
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
        let unavailable = lunarlight_rand::RandomError::Unavailable {
            detail: "no source".to_owned(),
        };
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
            MigrationError::Control {
                version,
                name: name.clone(),
            },
            MigrationError::Failed {
                version,
                name,
                rolled_back: true,
                error: Box::new(StoreError::refused("no such table: nowhere")),
                ran: Box::default(),
            },
            MigrationError::Missing { version: 9 },
        ] {
            assert_eq!(assert_explained(&error).means(), UNMIGRATED);
        }
    }
}
