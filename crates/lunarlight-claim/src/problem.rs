//! A claim that could not be asked for, kept or read, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::error::ClaimError;
use crate::messages;
use crate::presence::PresenceError;
use crate::record::Error;

impl Explain for ClaimError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Files(error) => return error.explain(code),
            Self::Presence(error) => return error.explain(code),
            Self::Foreign { .. } => (
                messages::explained_foreign_what(),
                messages::explained_foreign_todo(),
            ),
            Self::Lifetime => (
                messages::explained_lifetime_what(),
                messages::explained_lifetime_todo(),
            ),
            Self::Holder => (
                messages::explained_holder_what(),
                messages::explained_holder_todo(),
            ),
            Self::Late => (
                messages::explained_late_what(),
                messages::explained_late_todo(),
            ),
        };
        let means = match self {
            Self::Late => messages::explained_late_means(),
            Self::Foreign { .. } => messages::explained_foreign_means(),
            _ => messages::explained_not_asked(),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

impl Explain for PresenceError {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_presence_what(),
            &messages::explained_not_asked(),
            &messages::explained_presence_todo(),
        )
        .detailed(self)
    }
}

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_record_what(),
            &messages::explained_record_means(),
            &messages::explained_record_todo(),
        )
        .detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_files::{Below, FilesError, FilesErrorKind};
    use lunarlight_said::{Said, Says as _};

    use super::*;

    /// What it means that a claim was not asked for.
    const NOT_ASKED: &str = "The claim was not asked for.";

    /// What it means that a claim was not renewed in time.
    const STOPPED: &str = "The work was stopped, as another may hold the claim.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_CLAIM = "ACME-1" { status: 503, title: "No claim", docs: "Ask again." }
    }

    #[test]
    fn each_refusal_says_what_it_means_and_what_to_do() {
        let left = "The file was left as it is, and nobody was given the claim.";
        let foreign = ClaimError::Foreign {
            path: "locks/1".to_owned(),
            error: Error::NotAClaim,
        };
        for (error, what, means, todo) in [
            (
                foreign,
                "A file that is not a claim stands where one is kept.",
                left,
                "Look at what the file is, and keep the claim in a directory of its own.",
            ),
            (
                ClaimError::Lifetime,
                "The lifetime of the claim is not one a claim can have.",
                NOT_ASKED,
                "Choose a lifetime well above the time a write takes, such as 30 seconds.",
            ),
            (
                ClaimError::Holder,
                "The holder's name is not one a claim can hold.",
                NOT_ASKED,
                "Use a short name of one line that says what the holder does.",
            ),
            (
                ClaimError::Late,
                "The program could not show in time that it still holds the claim.",
                STOPPED,
                "Look at what holds up the disk the claim is kept on, or choose a longer lifetime.",
            ),
            (
                PresenceError::new("read-only").into(),
                "The machine could not show that the program holds the claim.",
                NOT_ASKED,
                "Read why below, and give the program a directory of this machine's own disk to write in.",
            ),
        ] {
            let problem = error.explain(NO_CLAIM);
            assert_eq!(problem.what(), what);
            assert_eq!(problem.means(), means);
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert!(problem.said().is_some(), "{error}");
            assert_eq!(
                problem.detail_said().map(Said::json),
                Some(error.said().json())
            );
        }
    }

    #[test]
    fn the_files_refusal_is_explained_as_the_files_explain_it() {
        let at = Below::new("locks/1").unwrap();
        let refused = FilesError::new(FilesErrorKind::Refused, &at, "a full disk");
        let own = refused.explain(NO_CLAIM);
        let problem = ClaimError::from(refused).explain(NO_CLAIM);
        assert_eq!(problem.what(), own.what());
        assert_eq!(problem.detail(), own.detail());
    }

    #[test]
    fn a_file_that_is_no_claim_says_so() {
        let problem = Error::TooLong.explain(NO_CLAIM);
        assert_eq!(
            problem.what(),
            "The file is not a claim this program can read."
        );
        assert_eq!(
            problem.means(),
            "Who holds the claim is not known, so nobody was given it."
        );
        assert_eq!(
            problem.todo(),
            "Look at what wrote the file: another program, or a later version of this one."
        );
        assert_eq!(problem.detail(), Some("a claim holds at most 1024 bytes"));
    }
}
