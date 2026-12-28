//! Each error explained as a `lunarlight_problem::Problem`.

use lunarlight_problem::{Code, Explain, Problem};

use crate::error::{Error, Kind};
use crate::memory::MemoryError;
use crate::messages;
use crate::samples::SamplesError;

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let kind = self.reason();
        let todo = match kind {
            Kind::Samples(error) => return error.explain(code),
            Kind::Experimental { .. } => messages::explained_experimental(),
            Kind::TooLong { .. }
            | Kind::TooDeep { .. }
            | Kind::TooManyRegexes { .. }
            | Kind::RegexTooLarge { .. } => messages::explained_split(),
            Kind::TooManySteps { .. } => messages::explained_steps(),
            Kind::TooManySeries { .. }
            | Kind::TooManySamples { .. }
            | Kind::TooManyReads { .. }
            | Kind::TimedOut => messages::explained_fewer(),
            Kind::TooMuchWork { .. } => messages::explained_lighter(),
            Kind::SameLabels => messages::explained_label(),
            Kind::ManyToMany | Kind::MultipleMatches => messages::explained_matching(),
            _ => messages::explained_mend(),
        };
        let what = if kind.is_of_query() {
            messages::explained_unread()
        } else {
            messages::explained_unworked()
        };
        Problem::saying(code, &what, &messages::explained_unanswered(), &todo).detailed(self)
    }
}

impl Explain for SamplesError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::TooManySeries | Self::TooManySamples => messages::explained_samples_fewer(),
            Self::TooMuchWork => messages::explained_lighter(),
            Self::Unavailable => messages::explained_samples_later(),
            Self::Failed => messages::explained_samples_store(),
        };
        let what = messages::explained_samples_what();
        Problem::saying(code, &what, &messages::explained_unanswered(), &todo).detailed(self)
    }
}

impl Explain for MemoryError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Full { .. } => messages::explained_memory_full(),
            Self::TargetFull { .. } => messages::explained_memory_target_full(),
            Self::TooLong { .. } => messages::explained_memory_too_long(),
            Self::TooLate => messages::explained_memory_too_late(),
        };
        let what = messages::explained_memory_what();
        Problem::saying(code, &what, &messages::explained_memory_means(), &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Limits, Query};

    const UNANSWERED: &str = "The query has no answer.";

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
        assert_eq!(
            problem
                .detail_said()
                .map(lunarlight_said::Said::json)
                .as_deref(),
            Some(
                r#"{"id":"promql.at","arguments":{"line":1,"column":5,"what":{"id":"promql.kind.syntax","arguments":{}}}}"#
            )
        );
        assert!(problem.said().is_some());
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
