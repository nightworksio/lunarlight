//! The errors of a store, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::error::{FailedKind, StoreError};
use crate::migrate::MigrateError;

impl Explain for StoreError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.failed() {
            FailedKind::Unavailable => (
                "The store could not be reached.",
                "What was being written may or may not have been kept.",
                "Check that the store is running and reachable from here, then read what it holds.",
            ),
            FailedKind::Refused => (
                "The store refused what it was asked.",
                "Nothing was written.",
                "Check that the program and the store's layout belong together.",
            ),
            FailedKind::Unaddressed => (
                "The store's address could not be read.",
                "Nothing was asked of the store, so nothing was written.",
                "Check the address the program is given for its store.",
            ),
            FailedKind::Foreign => (
                "What is kept where the store looked is not the store's.",
                "It was not read as a value, and was left as it is.",
                "Look at what another wrote there, then move it away or give the store a place of its own.",
            ),
            FailedKind::Standby => (
                "The store's server follows another, and may answer what was there before.",
                "Nothing was asked of it, so nothing was written.",
                "Give the program the address of the server that takes writes.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(self.reason())
    }
}

/// What it means that a database is not laid out as the program knows it.
const MEANS: &str = "The program does not start on a database laid out for another.";

impl Explain for MigrateError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Unread(_) => (
                "Which migrations ran could not be read.",
                "Check that the database is running, and that this login may read its tables.",
            ),
            Self::Foreign => (
                "The list of migrations that ran is not one.",
                "Check that this is the right database, and give the program one of its own.",
            ),
            Self::Replaced { .. } => (
                "Another migration ran in the place of one of these.",
                "Put the migrations that ran back in their order, and add new ones after them.",
            ),
            Self::Newer { .. } => (
                "A newer program laid the database out.",
                "Run that program, or a later one.",
            ),
            Self::Failed { .. } => (
                "A migration failed.",
                "Read why below, put it right, and start the program again.",
            ),
        };
        Problem::new(code, what, MEANS, todo).with_detail(&self.to_string())
    }
}

/// A page's size is the caller's own choice, or one it passed on from
/// whoever asked it, so the fault is its to change; no page was asked for,
/// so nothing was read.
impl Explain for crate::page::NoPage {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A page of keys could not be asked for at the size given.",
            "No page was asked for, so nothing was read.",
            "Ask for a page of at least one key, and of no more than a page holds.",
        )
        .with_detail(&self.to_string())
    }
}

/// A lease's lifetime is the program's own choice, so the fault is its to
/// change; nothing was taken, so nothing waits on it.
#[cfg(feature = "lease")]
impl Explain for crate::lease::NoLifetime {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A lease could not be made for the lifetime given.",
            "Nothing was taken, so the work it was to guard is not started.",
            "Give the lease a lifetime longer than none, and shorter than a clock can count.",
        )
        .with_detail(&self.to_string())
    }
}

/// The sizes of a store of pieces are the program's own choice, as the
/// store beneath bounds them, so the fault is its to change; no store was
/// made, so nothing was written.
#[cfg(feature = "pieces")]
impl Explain for crate::pieced::NoRoom {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A store of pieces could not be made for the sizes given.",
            "No store was made, so nothing was written.",
            "Give each piece room for a head, and keep a value in at least one piece.",
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        STORE = "ACME-1" { status: 503, title: "No store", docs: "Check the store." }
    }

    #[test]
    fn a_store_error_says_what_became_of_a_write() {
        let problem = StoreError::unavailable("no answer").explain(STORE);
        assert_eq!(problem.code(), STORE);
        assert_eq!(problem.what(), "The store could not be reached.");
        assert_eq!(
            problem.means(),
            "What was being written may or may not have been kept."
        );
        assert_eq!(
            problem.todo(),
            "Check that the store is running and reachable from here, then read what it holds."
        );
        assert_eq!(problem.detail(), Some("no answer"));
        let problem = StoreError::refused("no such table").explain(STORE);
        assert_eq!(problem.what(), "The store refused what it was asked.");
        assert_eq!(problem.means(), "Nothing was written.");
        assert_eq!(
            problem.todo(),
            "Check that the program and the store's layout belong together."
        );
        assert_eq!(problem.detail(), Some("no such table"));
        let problem = StoreError::unaddressed("DATABASE_URL is not an address").explain(STORE);
        assert_eq!(problem.what(), "The store's address could not be read.");
        assert_eq!(
            problem.means(),
            "Nothing was asked of the store, so nothing was written."
        );
        assert_eq!(
            problem.todo(),
            "Check the address the program is given for its store."
        );
        assert_eq!(problem.detail(), Some("DATABASE_URL is not an address"));
        let problem = StoreError::foreign("the file holds no stamp").explain(STORE);
        assert_eq!(
            problem.what(),
            "What is kept where the store looked is not the store's."
        );
        assert_eq!(
            problem.means(),
            "It was not read as a value, and was left as it is."
        );
        assert_eq!(
            problem.todo(),
            "Look at what another wrote there, then move it away or give the store a place of its own."
        );
        assert_eq!(problem.detail(), Some("the file holds no stamp"));
        let problem = StoreError::standby("it is in recovery").explain(STORE);
        assert_eq!(
            problem.what(),
            "The store's server follows another, and may answer what was there before."
        );
        assert_eq!(
            problem.means(),
            "Nothing was asked of it, so nothing was written."
        );
        assert_eq!(
            problem.todo(),
            "Give the program the address of the server that takes writes."
        );
        assert_eq!(problem.detail(), Some("it is in recovery"));
    }

    #[test]
    fn a_migration_error_says_what_to_do() {
        let error = || StoreError::refused("no such table");
        let name = || "notes".to_owned();
        for (error, what, todo) in [
            (
                MigrateError::Unread(error()),
                "Which migrations ran could not be read.",
                "Check that the database is running, and that this login may read its tables.",
            ),
            (
                MigrateError::Foreign,
                "The list of migrations that ran is not one.",
                "Check that this is the right database, and give the program one of its own.",
            ),
            (
                MigrateError::Replaced {
                    number: 1,
                    name: name(),
                    ran: "tags".to_owned(),
                },
                "Another migration ran in the place of one of these.",
                "Put the migrations that ran back in their order, and add new ones after them.",
            ),
            (
                MigrateError::Newer { ran: 2, known: 1 },
                "A newer program laid the database out.",
                "Run that program, or a later one.",
            ),
            (
                MigrateError::Failed {
                    number: 1,
                    name: name(),
                    error: error(),
                },
                "A migration failed.",
                "Read why below, put it right, and start the program again.",
            ),
        ] {
            let problem = error.explain(STORE);
            assert_eq!(problem.code(), STORE);
            assert_eq!(problem.what(), what);
            assert_eq!(
                problem.means(),
                "The program does not start on a database laid out for another."
            );
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[cfg(feature = "lease")]
    #[test]
    fn a_lease_of_no_lifetime_says_what_a_lifetime_is() {
        let problem = crate::NoLifetime.explain(STORE);
        assert_eq!(problem.code(), STORE);
        assert_eq!(
            problem.what(),
            "A lease could not be made for the lifetime given."
        );
        assert_eq!(
            problem.means(),
            "Nothing was taken, so the work it was to guard is not started."
        );
        assert_eq!(
            problem.todo(),
            "Give the lease a lifetime longer than none, and shorter than a clock can count."
        );
        assert_eq!(
            problem.detail(),
            Some(
                "a lease holds for more than no time, and for less than a lifetime a clock can count"
            )
        );
    }

    #[test]
    fn a_page_of_no_size_says_what_a_page_holds() {
        let problem = crate::NoPage.explain(STORE);
        assert_eq!(problem.code(), STORE);
        assert_eq!(
            problem.what(),
            "A page of keys could not be asked for at the size given."
        );
        assert_eq!(
            problem.means(),
            "No page was asked for, so nothing was read."
        );
        assert_eq!(
            problem.todo(),
            "Ask for a page of at least one key, and of no more than a page holds."
        );
        assert_eq!(
            problem.detail(),
            Some("a page holds at least one key, and no more than 1000 of them")
        );
    }

    #[cfg(feature = "pieces")]
    #[test]
    fn a_store_of_pieces_with_no_room_says_what_room_it_needs() {
        let problem = crate::NoRoom.explain(STORE);
        assert_eq!(problem.code(), STORE);
        assert_eq!(
            problem.what(),
            "A store of pieces could not be made for the sizes given."
        );
        assert_eq!(
            problem.means(),
            "No store was made, so nothing was written."
        );
        assert_eq!(
            problem.todo(),
            "Give each piece room for a head, and keep a value in at least one piece."
        );
        assert_eq!(
            problem.detail(),
            Some(
                "a piece holds at least the 13 bytes of a head, and a value is kept in at least one piece"
            )
        );
    }
}
