//! Each error of the crate, explained.

use lunarlight_http::Credential;
use lunarlight_problem::{Code, Explain, Problem};

use crate::command::OutputError;
use crate::id_token::{IdTokenError, IdTokenKind};
use crate::job::Unset;
use crate::results::{ResultsError, ResultsKind};
use crate::workflow::{UsesError, WorkflowError, WorkflowKind};

/// The name and the delimiter are the caller's own, and nothing of the
/// value is shown: the error holds its kind alone.
impl Explain for OutputError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Name => "Name the output with no line break, `=` or `<` in it.",
            Self::Delimiter | Self::DelimiterInValue => {
                "Draw a new delimiter at random, one line long, as the runner's toolkit does."
            }
        };
        Problem::new(
            code,
            "A step's output could not be written.",
            "Nothing was written, so no later step reads it.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

/// The error names the variable, which is no secret, and holds no value.
impl Explain for Unset {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A variable the job needs is not set.",
            "Nothing that needs it is done.",
            "Set the variable for the job, as its CI's documentation says, or run the job where its CI sets it.",
        )
        .with_detail(&self.to_string())
    }
}

/// What the CI said of a refusal is in the detail, withheld; no token, no
/// request token and no URL is in any part of it. A request token is
/// refused as every component refuses a credential.
impl Explain for IdTokenError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self.reason() {
            IdTokenKind::BadToken => return refused(code, self),
            IdTokenKind::NoCi | IdTokenKind::Unsupported => {
                "Run the job on a CI that issues ID tokens, or name the variable that holds one."
            }
            IdTokenKind::Unnamed | IdTokenKind::NotSet | IdTokenKind::NotGranted => {
                "Give the job its ID token as its CI's documentation says, and name what the CI leaves to the job."
            }
            IdTokenKind::Address => {
                "Run the job where the CI's address for ID tokens is https, with no login in it."
            }
            IdTokenKind::Audience => {
                "Ask for the audience the token is made for, or have the CI make it for the one asked."
            }
            _ => "Ask again; if the CI answers the same, read what it said.",
        };
        Problem::new(
            code,
            "The run's ID token could not be had.",
            "Nothing that takes the token is reached without it.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

/// The error holds its kind alone, and nothing of the text.
impl Explain for UsesError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A uses: names nothing a runner runs.",
            "The runner refuses the workflow before any of its jobs starts.",
            "Write it as owner/repository[/path]@ref, https://host/owner/repository[/path]@ref on Forgejo, ./path or docker://image, with no expression.",
        )
        .with_detail(&self.to_string())
    }
}

/// The error names the line, and quotes nothing of the text.
impl Explain for WorkflowError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self.reason() {
            WorkflowKind::Shape => "Write the value at that line in the shape the runner reads.",
            _ => "Write the file as YAML within the bounds it is read in, each key once.",
        };
        Problem::new(
            code,
            "A workflow could not be read.",
            "Nothing in it is checked.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

/// What the service said of a refusal is in the detail, withheld; no
/// token and no signed address is in any part of it. A runtime token is
/// refused as every component refuses a credential. An answer that does not
/// say what was done is not told as nothing done.
impl Explain for ResultsError {
    fn explain(&self, code: Code) -> Problem {
        let means = match self.reason() {
            ResultsKind::Unsaid
            | ResultsKind::Unanswered
            | ResultsKind::TooLong
            | ResultsKind::Unreachable => {
                "Whether the service did what it was asked, or holds what it was asked for, is not known."
            }
            _ => "Nothing was saved to or restored from the cache, and no artifact was kept.",
        };
        let todo = match self.reason() {
            ResultsKind::BadToken => return refused(code, self),
            ResultsKind::NotSet | ResultsKind::NoRun => {
                "Pass on the ACTIONS_RESULTS_URL and ACTIONS_RUNTIME_TOKEN the runner hands an action."
            }
            ResultsKind::Address => {
                "Reach the results service and its storage at an https address with no login in it."
            }
            ResultsKind::Unsaid => {
                "Look up what the service holds before doing it again; check its toolkit if it answers the same."
            }
            _ => {
                "Ask again; GitHub changes the service as its toolkit changes, so check the toolkit if it answers the same."
            }
        };
        Problem::new(code, "The results service could not be asked.", means, todo)
            .with_detail(&self.to_string())
    }
}

/// The problem of a credential `error` refused, as `http` explains one.
fn refused(code: Code, error: &impl std::fmt::Display) -> Problem {
    let (what, means, todo) = Credential::EXPLAINED;
    Problem::new(code, what, means, todo).with_detail(&error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_OUTPUT = "ACME-1" { status: 500, title: "No output", docs: "Write it again." }
    }

    #[test]
    fn each_output_not_written_says_what_to_change() {
        let drawn = "Draw a new delimiter at random, one line long, as the runner's toolkit does.";
        for (error, todo) in [
            (
                OutputError::Name,
                "Name the output with no line break, `=` or `<` in it.",
            ),
            (OutputError::Delimiter, drawn),
            (OutputError::DelimiterInValue, drawn),
        ] {
            let problem = error.explain(NO_OUTPUT);
            assert_eq!(problem.code(), NO_OUTPUT);
            assert_eq!(problem.what(), "A step's output could not be written.");
            assert_eq!(
                problem.means(),
                "Nothing was written, so no later step reads it."
            );
            assert_eq!(problem.todo(), todo, "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn each_new_error_says_what_it_means_and_what_to_do() {
        use crate::job::Variables;
        use crate::workflow::{Options, Uses, Workflow};
        use crate::{Ask, id_token};

        let none = Variables::default();
        let unsupported: Variables = [("BUILD_TAG", "j")].into_iter().collect();
        let gitlab: Variables = [("GITLAB_CI", "true")].into_iter().collect();
        let ungranted: Variables = [("GITHUB_ACTIONS", "true")].into_iter().collect();
        let plain: Variables = [
            ("GITHUB_ACTIONS", "true"),
            ("ACTIONS_ID_TOKEN_REQUEST_URL", "http://t.example"),
            ("ACTIONS_ID_TOKEN_REQUEST_TOKEN", "t"),
        ]
        .into_iter()
        .collect();
        let audience: Variables = [("GITLAB_CI", "true"), ("T", "e30.e30.c2ln")]
            .into_iter()
            .collect();
        for (variables, ask, todo) in [
            (&none, Ask::new(), "Run the job on a CI"),
            (&unsupported, Ask::new(), "Run the job on a CI"),
            (&gitlab, Ask::new(), "Give the job its ID token"),
            (&ungranted, Ask::new(), "Give the job its ID token"),
            (&plain, Ask::new(), "Run the job where"),
            (
                &audience,
                Ask::new().variable("T").audience("a"),
                "Ask for the audience",
            ),
            (
                &audience,
                Ask::new().variable("T").audience("a").variable("U"),
                "Give the job",
            ),
        ] {
            let error = id_token(variables, &ask).unwrap_err();
            let problem = error.explain(NO_OUTPUT);
            assert_eq!(problem.what(), "The run's ID token could not be had.");
            assert!(problem.todo().starts_with(todo), "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
        let unreachable = crate::IdTokenError::from(lunarlight_http::HttpError::new(
            lunarlight_http::UnansweredKind::Unconnected,
            &lunarlight_secret::SecretText::plain("https://t.example"),
            "down",
        ));
        assert!(
            unreachable
                .explain(NO_OUTPUT)
                .todo()
                .starts_with("Ask again")
        );

        let unset = none.required("GITHUB_RUN_ID").unwrap_err();
        let problem = unset.explain(NO_OUTPUT);
        assert_eq!(problem.what(), "A variable the job needs is not set.");
        assert!(problem.todo().starts_with("Set the variable"));
        assert_eq!(problem.detail(), Some("GITHUB_RUN_ID is not set"));

        let uses = Uses::read("").unwrap_err().explain(NO_OUTPUT);
        assert_eq!(uses.what(), "A uses: names nothing a runner runs.");

        let shape = Workflow::read("jobs: []", &Options::new()).unwrap_err();
        assert!(
            shape
                .explain(NO_OUTPUT)
                .todo()
                .starts_with("Write the value")
        );
        let yaml = Workflow::read("a: [", &Options::new()).unwrap_err();
        let problem = yaml.explain(NO_OUTPUT);
        assert!(problem.todo().starts_with("Write the file as YAML"));
        assert_eq!(problem.what(), "A workflow could not be read.");

        let unset = crate::results::Results::from_variables(&none).unwrap_err();
        assert!(unset.explain(NO_OUTPUT).todo().starts_with("Pass on"));
        let address = crate::results::Results::new(
            "http://r.example",
            lunarlight_secret::Secret::new(String::new()),
        )
        .unwrap_err();
        assert!(address.explain(NO_OUTPUT).todo().starts_with("Reach"));
        let refused = crate::results::read_finalized(&lunarlight_http::Response::new(
            500,
            lunarlight_http::Headers::new(),
            "down",
        ))
        .unwrap_err();
        let problem = refused.explain(NO_OUTPUT);
        assert!(problem.todo().starts_with("Ask again"));
        assert_eq!(problem.what(), "The results service could not be asked.");
    }

    #[test]
    fn an_answer_that_does_not_say_what_was_done_is_not_told_as_nothing_done() {
        let explained = |body: &str| {
            let headers = lunarlight_http::Headers::new();
            let answer = lunarlight_http::Response::new(200, headers, body);
            crate::results::read_finalized(&answer)
                .unwrap_err()
                .explain(NO_OUTPUT)
        };
        let unsaid = explained("{}");
        assert!(unsaid.means().ends_with("is not known."));
        assert!(unsaid.todo().starts_with("Look up"));
        assert!(explained("down").means().ends_with("is not known."));
        let cut = ResultsError::from(lunarlight_http::HttpError::new(
            lunarlight_http::UnansweredKind::Broken,
            &lunarlight_secret::SecretText::plain("https://results.example"),
            "no answer in time",
        ));
        let unreachable = cut.explain(NO_OUTPUT);
        assert!(unreachable.means().ends_with("is not known."));
        let refused = explained(r#"{"ok":false}"#);
        assert!(refused.means().starts_with("Nothing was saved"));
        assert!(refused.todo().starts_with("Ask again"));
    }

    #[test]
    fn a_refused_token_is_explained_as_every_refused_credential_is() {
        let (what, means, todo) = Credential::EXPLAINED;
        let variables: crate::job::Variables = [
            ("GITHUB_ACTIONS", "true"),
            ("ACTIONS_ID_TOKEN_REQUEST_URL", "https://t.example"),
            ("ACTIONS_ID_TOKEN_REQUEST_TOKEN", "t\n"),
        ]
        .into_iter()
        .collect();
        let id_token = crate::id_token(&variables, &crate::Ask::new()).unwrap_err();
        assert_eq!(id_token.reason(), IdTokenKind::BadToken);
        let results = crate::results::Results::new(
            "https://r.example",
            lunarlight_secret::Secret::new("t\n".to_owned()),
        )
        .unwrap_err();
        assert_eq!(results.reason(), ResultsKind::BadToken);
        for (problem, detail) in [
            (id_token.explain(NO_OUTPUT), id_token.to_string()),
            (results.explain(NO_OUTPUT), results.to_string()),
        ] {
            assert_eq!(problem.code(), NO_OUTPUT);
            assert_eq!(
                [problem.what(), problem.means(), problem.todo()],
                [what, means, todo]
            );
            assert_eq!(problem.detail(), Some(detail.as_str()));
        }
        assert_eq!(
            id_token.to_string(),
            format!(
                "{}, so no ID token is asked of GitHub Actions",
                Credential::REFUSED
            )
        );
        assert_eq!(results.to_string(), Credential::REFUSED);
    }
}
