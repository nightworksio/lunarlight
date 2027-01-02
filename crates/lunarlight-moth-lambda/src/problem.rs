//! Why a function's process ended, why a job has no rule, why a queue has no
//! name and why there is no host, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{NotALambda, RuleError, ServeError, Unnamable};

/// What it means where the function's process does not serve.
const UNSERVED: &str = "The function answers no invocation, and its process ends.";

/// Where the runtime API is not Lambda's, its client cannot be built or it is
/// gone, the crate the error is of explains it.
impl Explain for ServeError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::NotLambda(error) => return error.explain(code),
            Self::NoClient(error) => return error.explain(code),
            Self::Stopped(stopped) => return stopped.explain(code),
            Self::NoRuntime(_) => (
                "The function's runtime could not be made.",
                "Give the function what the detail says it lacks, such as more memory.",
            ),
            Self::Unstarted(_) => (
                "The function did not start.",
                "Mend what the detail says failed; Lambda starts the function again at its next invocation.",
            ),
        };
        Problem::new(code, what, UNSERVED, todo).with_detail(&self.to_string())
    }
}

impl Explain for RuleError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Prefix(_) => (
                "The prefix of the rules' names is not one a rule may have.",
                "Write the prefix in ASCII letters, digits, `.`, `-` and `_`.",
            ),
            Self::Job(_) => (
                "A job of the application has a name no rule may have.",
                "Name the job in ASCII letters, digits, `.`, `-` and `_`, or shorten its name or the prefix.",
            ),
        };
        Problem::new(
            code,
            what,
            "No rule can start the application's jobs by their names.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

impl Explain for Unnamable {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A part of the queues' names is not one SQS takes.",
            "No message is sent to a queue of that name.",
            "Write it in ASCII letters, digits, `-` and `_`.",
        )
        .with_detail(&self.to_string())
    }
}

impl Explain for NotALambda {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A variable Lambda sets for a function is not set.",
            "The application has no region or no credentials, and reaches nothing of AWS's.",
            "Run the program as a Lambda function with a role, or set the variable the detail names as Lambda does.",
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use lunarlight_aws_lambda::{Failure, RunError, RuntimeError};
    use lunarlight_clock::SystemClock;
    use lunarlight_egress_reqwest::BuildError;
    use lunarlight_testkit::ScriptedHttp;

    use super::*;
    use crate::Host;
    use crate::testing::sqs;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        HOST = "ACME-9" { status: 500, title: "Not served", docs: "Run it under Lambda." }
    }

    #[test]
    fn a_function_that_does_not_serve_says_what_to_mend() {
        let http = ScriptedHttp::default();
        for (problem, what, means, todo) in [
            (
                ServeError::NoRuntime(io::Error::other("why")).explain(HOST),
                "The function's runtime could not be made.",
                "The function answers no invocation, and its process ends.",
                "Give the function what the detail says it lacks, such as more memory.",
            ),
            (
                ServeError::Unstarted(Failure::new("Moth.Unstarted", "why")).explain(HOST),
                "The function did not start.",
                "The function answers no invocation, and its process ends.",
                "Mend what the detail says failed; Lambda starts the function again at its next invocation.",
            ),
            (
                RuleError::Prefix("a b".to_owned()).explain(HOST),
                "The prefix of the rules' names is not one a rule may have.",
                "No rule can start the application's jobs by their names.",
                "Write the prefix in ASCII letters, digits, `.`, `-` and `_`.",
            ),
            (
                RuleError::Job("a b".to_owned()).explain(HOST),
                "A job of the application has a name no rule may have.",
                "No rule can start the application's jobs by their names.",
                "Name the job in ASCII letters, digits, `.`, `-` and `_`, or shorten its name or the prefix.",
            ),
            (
                sqs(&http).prefixed("a b").unwrap_err().explain(HOST),
                "A part of the queues' names is not one SQS takes.",
                "No message is sent to a queue of that name.",
                "Write it in ASCII letters, digits, `-` and `_`.",
            ),
            (
                Host::from_vars(|_| None, (), SystemClock, ())
                    .unwrap_err()
                    .explain(HOST),
                "A variable Lambda sets for a function is not set.",
                "The application has no region or no credentials, and reaches nothing of AWS's.",
                "Run the program as a Lambda function with a role, or set the variable the detail names as Lambda does.",
            ),
        ] {
            assert_eq!(problem.code(), HOST);
            assert_eq!(
                (problem.what(), problem.means(), problem.todo()),
                (what, means, todo)
            );
            assert!(problem.detail().is_some(), "{what}");
        }
        http.finish().unwrap();
    }

    #[test]
    fn what_another_crate_refused_is_explained_as_it_explains_it() {
        assert_eq!(
            ServeError::NotLambda(RuntimeError::Unset).explain(HOST),
            RuntimeError::Unset.explain(HOST)
        );
        assert_eq!(
            ServeError::NoClient(BuildError::Unchecked).explain(HOST),
            BuildError::Unchecked.explain(HOST)
        );
        assert_eq!(
            ServeError::Stopped(RunError::Unidentified).explain(HOST),
            RunError::Unidentified.explain(HOST)
        );
    }
}
