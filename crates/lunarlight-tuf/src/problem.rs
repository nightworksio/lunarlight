//! A repository that is not taken, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        if let Some(store) = self.store() {
            return store.explain(code);
        }
        let (what, todo) = match self.reason() {
            Kind::BadUrl => (
                messages::explained_bad_url_what(),
                messages::explained_bad_url_todo(),
            ),
            Kind::Answered | Kind::Unanswered(_) => (
                messages::explained_unanswered_what(),
                messages::explained_unanswered_todo(),
            ),
            Kind::Freeze => (
                messages::explained_freeze_what(),
                messages::explained_freeze_todo(),
            ),
            Kind::TooManyRoots => (
                messages::explained_too_many_roots_what(),
                messages::explained_too_many_roots_todo(),
            ),
            Kind::Unverifiable => (
                messages::explained_unverifiable_what(),
                messages::explained_unverifiable_todo(),
            ),
            Kind::BadPath => (
                messages::explained_bad_path_what(),
                messages::explained_bad_path_todo(),
            ),
            Kind::NoTarget => (
                messages::explained_no_target_what(),
                messages::explained_no_target_todo(),
            ),
            Kind::TooLong | Kind::TooManyRoles => (
                messages::explained_too_large_what(),
                messages::explained_too_large_todo(),
            ),
            Kind::Malformed | Kind::SpecVersion | Kind::KeyId | Kind::UnknownHash => (
                messages::explained_unread_what(),
                messages::explained_unread_todo(),
            ),
            _ => (
                messages::explained_untrusted_what(),
                messages::explained_untrusted_todo(),
            ),
        };
        Problem::saying(code, &what, &messages::explained_means(), &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_store::StoreError;

    use super::*;

    const REFUSED: &str = "Nothing of it was taken, and what was trusted before is trusted still.";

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
