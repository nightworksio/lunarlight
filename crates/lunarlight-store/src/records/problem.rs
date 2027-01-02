//! The errors of a record, explained.

use lunarlight_problem::{Code, Explain, Problem};

use super::RecordError;

impl Explain for RecordError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::Store(error) => return error.explain(code),
            Self::Unsettled(_) => (
                "The store did not answer while the record was being written.",
                "The change was made once or not at all, and the record does not tell which.",
                "Read the record before making the change again.",
            ),
            Self::Unreadable { .. } => (
                "What the store holds is not a record this program can read.",
                "Nothing was written, and the value is as it was.",
                "Check that no other program writes under the same keys, and clear the value away or write it again.",
            ),
            Self::Unwritable { .. } => (
                "The record cannot be written as bytes.",
                "Nothing was written.",
                "Read why below: the record holds a value its format has no way to write.",
            ),
            Self::Contended { .. } => (
                "The record kept changing while it was being written.",
                "This change was not made. The record holds what another writer put there.",
                "Try again in a moment. Where it keeps happening, wait between the tries or let fewer writers change the one record.",
            ),
            Self::Unmatched { .. } => (
                "What becomes of the records was not answered for each of them.",
                "Nothing was written.",
                "This is a fault of the program: answer a change for each record of the list, in its order.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StoreError;
    use crate::records::{Attempts, Unfit};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        RECORD = "ACME-2" { status: 503, title: "No record", docs: "Check the record." }
    }

    #[test]
    fn a_store_that_failed_is_explained_as_the_store_explains_it() {
        let away = StoreError::unavailable("no answer");
        assert_eq!(
            RecordError::Store(away.clone()).explain(RECORD),
            away.explain(RECORD)
        );
    }

    #[test]
    fn a_record_error_says_what_became_of_the_record_and_what_to_do() {
        for (error, what, means, todo) in [
            (
                RecordError::unreadable(Unfit::new("no number at byte 3")),
                "What the store holds is not a record this program can read.",
                "Nothing was written, and the value is as it was.",
                "Check that no other program writes under the same keys, and clear the value away or write it again.",
            ),
            (
                RecordError::Unsettled(StoreError::unavailable("no answer")),
                "The store did not answer while the record was being written.",
                "The change was made once or not at all, and the record does not tell which.",
                "Read the record before making the change again.",
            ),
            (
                RecordError::unwritable(Unfit::new("a map key is not text")),
                "The record cannot be written as bytes.",
                "Nothing was written.",
                "Read why below: the record holds a value its format has no way to write.",
            ),
            (
                RecordError::Contended {
                    attempts: Attempts::DEFAULT,
                },
                "The record kept changing while it was being written.",
                "This change was not made. The record holds what another writer put there.",
                "Try again in a moment. Where it keeps happening, wait between the tries or let fewer writers change the one record.",
            ),
            (
                RecordError::Unmatched {
                    listed: 3,
                    given: 2,
                },
                "What becomes of the records was not answered for each of them.",
                "Nothing was written.",
                "This is a fault of the program: answer a change for each record of the list, in its order.",
            ),
        ] {
            let problem = error.explain(RECORD);
            assert_eq!(problem.code(), RECORD);
            assert_eq!(problem.what(), what);
            assert_eq!(problem.means(), means);
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
