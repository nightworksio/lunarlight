//! Why a stage was not committed, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Error;

/// A conflict is mended by reading the branch again, and a refusal is the
/// files port's own, explained as that crate explains it. The paths a
/// conflict names are its detail, which no document holds.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        match self {
            Self::Conflict { .. } => Problem::new(
                code,
                "The branch holds other than the stage expected.",
                "Nothing of the stage was written: it lands whole, or not at all.",
                "Read the files again, and stage the change over what is there.",
            )
            .with_detail(&self.to_string()),
            Self::Refused(refused) => refused.explain(code),
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_files::{Below, FilesError, FilesErrorKind};

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        STAGE = "ACME-6" { status: 409, title: "Not committed", docs: "Stage it again." }
    }

    #[test]
    fn a_conflict_says_to_read_again_and_names_its_paths_in_the_detail() {
        let error = Error::Conflict {
            paths: vec!["a/b".to_owned(), "c".to_owned()],
        };
        let problem = error.explain(STAGE);
        assert_eq!(problem.code(), STAGE);
        assert_eq!(
            problem.what(),
            "The branch holds other than the stage expected."
        );
        assert_eq!(
            problem.means(),
            "Nothing of the stage was written: it lands whole, or not at all."
        );
        assert_eq!(
            problem.todo(),
            "Read the files again, and stage the change over what is there."
        );
        assert_eq!(
            problem.detail(),
            Some("the branch holds other than the stage expected at a/b, c")
        );
    }

    #[test]
    fn a_refusal_is_explained_as_the_files_port_explains_it() {
        let path = Below::new("state/kept").unwrap();
        let refused = FilesError::new(FilesErrorKind::Escaped, &path, "a link");
        assert_eq!(
            Error::Refused(refused.clone()).explain(STAGE),
            refused.explain(STAGE)
        );
    }
}
