//! A ledger that was not laid out, read or written, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::LedgerError;

/// The database is for whoever runs the program to mend, and the wakes of a
/// job for whoever wrote it. The detail is the error's own sentence with the
/// database's fault, every credential in it withheld.
impl Explain for LedgerError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::Layout(_) => (
                "The tables of the scheduled jobs could not be made.",
                "No job is claimed until they are, so none runs on its schedule.",
                "Let the program make tables in its database, as the detail says what it refused, then start it again.",
            ),
            Self::Store(_) => (
                "The tables of the scheduled jobs could not be read or written.",
                "No run was claimed, so a job that is due stays due; a wake that was asked for may not be kept.",
                "Check that the database answers, then try again.",
            ),
            Self::Row => (
                "The table of the scheduled jobs holds a row with no time in it.",
                "The job it names does not run, and every other job does.",
                "Take the job's row out of `lunarlight_cron`: the job is then written in anew, and runs from its next time on.",
            ),
            Self::Full => (
                "The job waits for as many wakes as are kept of one.",
                "It is not woken for this time, and the wakes it has stay as they are.",
                "Keep the times in a table of your own, and wake the job for the soonest of them alone.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_store::{MigrateError, StoreError};

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNRUN = "ACME-1" { status: 503, title: "Not run", docs: "See the detail." }
    }

    #[test]
    fn each_error_says_what_became_of_the_job_and_what_to_do() {
        let down = || StoreError::unavailable("no answer in 5s");
        for (error, what, means, todo) in [
            (
                LedgerError::Layout(MigrateError::Unread(down())),
                "The tables of the scheduled jobs could not be made.",
                "No job is claimed until they are",
                "Let the program make tables",
            ),
            (
                LedgerError::Store(down()),
                "The tables of the scheduled jobs could not be read or written.",
                "No run was claimed",
                "Check that the database answers",
            ),
            (
                LedgerError::Row,
                "The table of the scheduled jobs holds a row with no time in it.",
                "The job it names does not run",
                "Take the job's row out of `lunarlight_cron`",
            ),
            (
                LedgerError::Full,
                "The job waits for as many wakes as are kept of one.",
                "It is not woken for this time",
                "Keep the times in a table of your own",
            ),
        ] {
            let problem = error.explain(UNRUN);
            assert_eq!(problem.code(), UNRUN);
            assert_eq!(problem.what(), what);
            assert!(problem.means().starts_with(means), "{}", problem.means());
            assert!(problem.todo().starts_with(todo), "{}", problem.todo());
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
