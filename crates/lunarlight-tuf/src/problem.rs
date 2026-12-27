//! A repository that is not taken, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that a file was refused.
const REFUSED: &str = "Nothing of it was taken, and what was trusted before is trusted still.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        if let Some(store) = self.store() {
            return store.explain(code);
        }
        let (what, todo) = match self.reason() {
            Kind::BadUrl => (
                "The repository's address cannot be asked.",
                "Write it as `https://`, a host and any path, with no login, query or fragment.",
            ),
            Kind::Answered | Kind::Unanswered(_) => (
                "The repository did not hand over a file.",
                "Try again later, and check the repository's address where it goes on.",
            ),
            Kind::Freeze => (
                "The repository's files have expired.",
                "Check this machine's clock. Where it is right, whoever keeps the repository has not renewed it, or newer files are kept from this machine.",
            ),
            Kind::TooManyRoots => (
                "The root this machine trusts is many roots behind.",
                "Renew again: those that were followed are kept, and it goes on from there.",
            ),
            Kind::Unverifiable => (
                "A signature of the repository could not be checked.",
                "Hand in a verifier that checks the algorithm the detail names.",
            ),
            Kind::BadPath => (
                "The path is not one a target can have.",
                "Write it with a `/` between its parts, and none of them empty, `.` or `..`.",
            ),
            Kind::NoTarget => (
                "The repository has no such target.",
                "Check the target's path.",
            ),
            Kind::TooLong | Kind::TooManyRoles => (
                "The repository has more than is read.",
                "Raise the limit where the repository is one you know to be that large.",
            ),
            Kind::Malformed | Kind::SpecVersion | Kind::KeyId | Kind::UnknownHash => (
                "The repository is not written as is read here.",
                "Tell whoever keeps it, and take a later first root where the one handed in is refused.",
            ),
            _ => (
                "What the repository handed over is not what its keys signed last.",
                "Try again later. Where it goes on, do not use what it hands over, and tell whoever keeps it.",
            ),
        };
        Problem::new(code, what, REFUSED, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_store::StoreError;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        RENEWED = "ACME-7" { status: 502, title: "Renewal", docs: "Look at the repository." }
    }

    #[test]
    fn each_kind_says_what_to_do() {
        for (kind, what, todo) in [
            (Kind::BadUrl, "The repository's address", "Write it as"),
            (
                Kind::Answered,
                "The repository did not hand",
                "Try again later, and",
            ),
            (
                Kind::Freeze,
                "The repository's files have",
                "Check this machine's clock.",
            ),
            (Kind::TooManyRoots, "The root this machine", "Renew again"),
            (Kind::Unverifiable, "A signature of", "Hand in a verifier"),
            (Kind::BadPath, "The path is not", "Write it with"),
            (
                Kind::NoTarget,
                "The repository has no such",
                "Check the target's path.",
            ),
            (Kind::TooLong, "The repository has more", "Raise the limit"),
            (
                Kind::KeyId,
                "The repository is not",
                "Tell whoever keeps it",
            ),
            (
                Kind::Rollback,
                "What the repository handed",
                "Try again later. Where",
            ),
        ] {
            let error = Error::from(kind);
            let problem = error.explain(RENEWED);
            assert_eq!(problem.code(), RENEWED);
            assert!(problem.what().starts_with(what), "{kind:?}");
            assert_eq!(problem.means(), REFUSED);
            assert!(problem.todo().starts_with(todo), "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn a_store_that_fails_explains_itself() {
        let store = StoreError::unavailable("it is away");
        let problem = Error::from(store.clone()).explain(RENEWED);
        assert_eq!(problem.what(), store.explain(RENEWED).what());
    }
}
