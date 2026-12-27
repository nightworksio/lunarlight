//! Each error explained as a `lunarlight_problem::Problem`.

use lunarlight_problem::{Code, Explain, Problem};

use crate::error::{Error, Kind};
use crate::memory::MemoryError;
use crate::samples::SamplesError;

/// What came of it, where a query was refused or failed.
const UNANSWERED: &str = "The query has no answer.";

/// What came of it, where a sample was not kept.
const UNKEPT: &str = "The samples were not kept.";

/// What to do where expressions read more than they may.
const LIGHTER: &str = "Say which metric is meant, or write a shorter regular expression.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let kind = self.reason();
        let todo = match kind {
            Kind::Samples(error) => return error.explain(code),
            Kind::Experimental { .. } => {
                "Write the query without it: only the stable language is read."
            }
            Kind::TooLong { .. }
            | Kind::TooDeep { .. }
            | Kind::TooManyRegexes { .. }
            | Kind::RegexTooLarge { .. } => "Split the query, or raise the limit.",
            Kind::TooManySteps { .. } => "Ask for a shorter range or a longer step.",
            Kind::TooManySeries { .. }
            | Kind::TooManySamples { .. }
            | Kind::TooManyReads { .. }
            | Kind::TimedOut => "Match fewer series, or ask for a shorter range or a longer step.",
            Kind::TooMuchWork { .. } => LIGHTER,
            Kind::SameLabels => "Keep a label that tells the series apart.",
            Kind::ManyToMany | Kind::MultipleMatches => {
                "Match on more labels, or bring the series together with sum or max first."
            }
            _ => "Mend the query at the place it names.",
        };
        let what = if kind.is_of_query() {
            "The query cannot be read."
        } else {
            "The query could not be worked out."
        };
        Problem::of(code, [what, UNANSWERED, todo], self)
    }
}

impl Explain for SamplesError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::TooManySeries | Self::TooManySamples => {
                "Match fewer series, or ask for a shorter range."
            }
            Self::TooMuchWork => LIGHTER,
            Self::Unavailable => "Ask again in a while.",
            Self::Failed => "Look at what the store says of itself.",
        };
        let what = "The samples could not be read.";
        Problem::of(code, [what, UNANSWERED, todo], self)
    }
}

impl Explain for MemoryError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Full { .. } => {
                "Look for a label whose values never repeat, let go of old samples, or raise the \
                 limit."
            }
            Self::TargetFull { .. } => {
                "Look at what the target calls its series and drop the label that never repeats, \
                 or raise the limit of a target."
            }
            Self::TooLong { .. } => "Look for a label that holds a text, or raise the limit.",
            Self::TooLate => "Hand the samples of a series over in the order of their moments.",
        };
        let what = "The store did not take a sample.";
        Problem::of(code, [what, UNKEPT, todo], self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Limits, Query};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_ANSWER = "ACME-1" { status: 422, title: "No answer", docs: "Mend the query." }
    }

    fn todo(error: &impl Explain) -> String {
        let problem = error.explain(NO_ANSWER);
        assert_eq!(problem.code(), NO_ANSWER);
        problem.todo().to_owned()
    }

    #[test]
    fn a_query_that_cannot_be_read_says_what_to_do() {
        let error = Query::parse("up +", Limits::new()).unwrap_err();
        let problem = error.explain(NO_ANSWER);
        assert_eq!(
            [problem.what(), problem.means(), problem.todo()],
            [
                "The query cannot be read.",
                UNANSWERED,
                "Mend the query at the place it names."
            ]
        );
        assert_eq!(problem.detail(), Some("1:5: the query is not PromQL here"));
    }

    #[test]
    fn each_kind_says_what_to_do() {
        for (kind, said) in [
            (
                Kind::Experimental { name: "info" },
                "Write the query without it",
            ),
            (Kind::TooDeep { most: 1 }, "Split the query"),
            (Kind::TooManySteps { most: 1 }, "Ask for a shorter range or"),
            (Kind::TimedOut, "Match fewer series, or"),
            (Kind::TooMuchWork { most: 1 }, "Say which metric is meant"),
            (Kind::SameLabels, "Keep a label"),
            (Kind::ManyToMany, "Match on more labels"),
            (Kind::Samples(SamplesError::Unavailable), "Ask again"),
        ] {
            let found = todo(&Error::whole(kind));
            assert!(found.starts_with(said), "{found}");
        }
        let worked_out = Error::whole(Kind::SameLabels).explain(NO_ANSWER);
        assert_eq!(worked_out.what(), "The query could not be worked out.");
    }

    #[test]
    fn a_store_says_what_to_do() {
        for (found, said) in [
            (todo(&SamplesError::TooManySeries), "Match fewer series, or"),
            (
                todo(&SamplesError::TooMuchWork),
                "Say which metric is meant",
            ),
            (todo(&SamplesError::Unavailable), "Ask again in a while."),
            (todo(&SamplesError::Failed), "Look at what the store says"),
            (
                todo(&MemoryError::Full { most: 1 }),
                "Look for a label whose",
            ),
            (
                todo(&MemoryError::TargetFull { most: 1 }),
                "Look at what the target calls",
            ),
            (
                todo(&MemoryError::TooLong { most: 1 }),
                "Look for a label that",
            ),
            (todo(&MemoryError::TooLate), "Hand the samples"),
        ] {
            assert!(found.starts_with(said), "{found}");
        }
    }
}
