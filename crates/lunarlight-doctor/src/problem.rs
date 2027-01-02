//! A problem a project raised, reported as a finding, and an object a report
//! did not keep, explained.

use lunarlight_problem::Problem;
#[cfg(feature = "redact")]
use lunarlight_problem::{Code, Explain};

use crate::evidence::Evidence;
use crate::finding::Finding;
#[cfg(feature = "redact")]
use crate::messages;
#[cfg(feature = "redact")]
use crate::report::ExtensionError;
use crate::status::Status;
use crate::words::Words;

impl Finding {
    /// The finding that reports `problem`, as `status`.
    ///
    /// A project that raises its errors as problems has already written the
    /// three sentences a finding needs, so they are taken as they are: the
    /// problem's `what`, `means` and `todo` are the finding's. This is the
    /// one place that maps one onto the other, so a doctor that reports
    /// problems says them as every other surface of the project does. A
    /// problem made of messages makes a finding of the same messages.
    ///
    /// What a finding has no field for becomes its first evidence, before
    /// anything the caller adds:
    ///
    /// - `code`, the problem's code, which is what a reader searches the
    ///   error index for.
    /// - `detail`, where the problem has one. It is the technical detail
    ///   that is meant for whoever runs the system, on a terminal or in a
    ///   log, which is who reads a doctor, and the problem has already
    ///   withheld every credential in it.
    ///
    /// The code's title and its HTTP status are left out. The title is the
    /// same for every problem with the code, so the code finds it in the
    /// index. The HTTP status says how a surface that answers a request
    /// answers with the problem, and a doctor answers no request.
    ///
    /// The status is the caller's, because the problem cannot say it. Its
    /// HTTP status tells a client whose fault a failed request was, not
    /// whether the system still works: the same setting that a service
    /// refuses to start without is one that another reads around with a
    /// default. The doctor knows which, and says
    /// [`Fail`](Status::Fail) when something will not work,
    /// [`Warn`](Status::Warn) when it works at a cost, and
    /// [`Skip`](Status::Skip) when the problem kept the check from running.
    /// [`Ok`](Status::Ok) is taken too, as for a finding that holds and has
    /// more to say, though a problem is seldom that.
    ///
    /// Where the problem is in a file, [`at`](Self::at) says where:
    ///
    /// ```
    /// use lunarlight_doctor::{Evidence, Finding, Location, Status};
    /// use lunarlight_problem::Problem;
    ///
    /// lunarlight_problem::codes! {
    ///     index: "https://acme.example/errors",
    ///     ACME_E0001 = {
    ///         status: 422,
    ///         title: "A setting is not a duration",
    ///         docs: "A duration is a number and a unit, such as `30s`.",
    ///     },
    /// }
    ///
    /// let problem = Problem::new(
    ///     ACME_E0001,
    ///     "`cache.ttl` is `soon`, which is not a duration.",
    ///     "The cache cannot be opened, so the service does not start.",
    ///     "Write it as a number and a unit, such as `30s`.",
    /// );
    /// let finding =
    ///     Finding::from_problem(Status::Fail, &problem).at(Location::at_column("app.toml", 4, 7));
    /// assert_eq!(finding.what(), problem.what());
    /// assert_eq!(finding.todo(), Some(problem.todo()));
    /// assert_eq!(finding.evidence(), [Evidence::shown("code", "ACME_E0001")]);
    /// ```
    #[must_use]
    pub fn from_problem(status: Status, problem: &Problem) -> Self {
        let [what, means, todo] = sentences(problem);
        let mut finding = Self::said(status, what)
            .with_means(means)
            .with_todo(todo)
            .with(Evidence::shown("code", problem.code().as_str()));
        if let Some(detail) = problem.detail() {
            finding = finding.with(Evidence::shown("detail", detail));
        }
        finding
    }
}

/// The three sentences of `problem`, each with the message that says it
/// where the problem was made of messages.
fn sentences(problem: &Problem) -> [Words; 3] {
    let english = [problem.what(), problem.means(), problem.todo()];
    let Some(said) = problem.said() else {
        return english.map(Words::from);
    };
    let [what, means, todo] = english;
    [
        Words::saying(what, said.what()),
        Words::saying(means, said.means()),
        Words::saying(todo, said.todo()),
    ]
}

/// The object is the application's own to write otherwise. The detail is
/// the error's own sentence, which says of a secret neither which nor where.
#[cfg(feature = "redact")]
impl Explain for ExtensionError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Leak(_) => (
                messages::explained_leak_what(),
                messages::explained_leak_todo(),
            ),
            Self::Json(_) => (
                messages::explained_json_what(),
                messages::explained_json_todo(),
            ),
        };
        let means = messages::explained_unkept();
        Problem::saying(code, &what, &means, &todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::location::Location;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NOT_A_DURATION = "ACME-1" {
            status: 422,
            title: "A setting is not a duration",
            docs: "A duration is a number and a unit.",
        },
    }

    fn problem() -> Problem {
        Problem::new(
            NOT_A_DURATION,
            "`cache.ttl` is `soon`.",
            "The cache cannot be opened.",
            "Write it as `30s`.",
        )
    }

    #[test]
    fn the_three_sentences_of_a_problem_are_the_findings() {
        for status in Status::ALL {
            let finding = Finding::from_problem(status, &problem());
            assert_eq!(finding.status(), status);
            assert_eq!(finding.what(), "`cache.ttl` is `soon`.");
            assert_eq!(finding.means(), Some("The cache cannot be opened."));
            assert_eq!(finding.todo(), Some("Write it as `30s`."));
            assert_eq!(finding.location(), None);
        }
    }

    #[test]
    fn the_messages_of_a_problem_are_the_findings() {
        use lunarlight_said::{Said, Sentence};

        let problem = Problem::saying(
            NOT_A_DURATION,
            &Sentence::plain("acme.what", "It is no duration."),
            &Sentence::plain("acme.means", "The cache stays shut."),
            &Sentence::plain("acme.todo", "Write it as `30s`."),
        );
        let finding = Finding::from_problem(Status::Fail, &problem);
        assert_eq!(
            [
                (finding.what(), finding.what_said().map(Said::id)),
                (finding.means().unwrap(), finding.means_said().map(Said::id)),
                (finding.todo().unwrap(), finding.todo_said().map(Said::id)),
            ],
            [
                ("It is no duration.", Some("acme.what")),
                ("The cache stays shut.", Some("acme.means")),
                ("Write it as `30s`.", Some("acme.todo")),
            ]
        );
        let plain = Finding::from_problem(Status::Fail, &self::problem());
        assert_eq!(plain.what_said(), None);
    }

    #[test]
    fn the_code_and_the_detail_come_first_in_the_evidence() {
        let bare = Finding::from_problem(Status::Fail, &problem());
        assert_eq!(bare.evidence(), [Evidence::shown("code", "ACME-1")]);
        let detailed = Finding::from_problem(
            Status::Warn,
            &problem().with_detail("invalid duration at offset 0"),
        )
        .shown("cache.ttl", "soon");
        assert_eq!(
            detailed.evidence(),
            [
                Evidence::shown("code", "ACME-1"),
                Evidence::shown("detail", "invalid duration at offset 0"),
                Evidence::shown("cache.ttl", "soon"),
            ]
        );
    }

    #[test]
    fn a_problem_in_a_file_is_reported_where_it_is() {
        let finding =
            Finding::from_problem(Status::Fail, &problem().with_detail("expected a unit"))
                .at(Location::at_column("config/app.toml", 4, 7));
        assert_eq!(
            serde_json::to_value(&finding).unwrap(),
            json!({
                "status": "fail",
                "what": "`cache.ttl` is `soon`.",
                "means": "The cache cannot be opened.",
                "todo": "Write it as `30s`.",
                "location": { "file": "config/app.toml", "line": 4, "column": 7 },
                "evidence": [
                    { "name": "code", "value": "ACME-1" },
                    { "name": "detail", "value": "expected a unit" },
                ],
            })
        );
    }

    #[test]
    fn a_credential_in_the_detail_stays_withheld() {
        let leaky = problem().with_detail("could not open redis://cache:hunter2@cache.internal");
        let finding = Finding::from_problem(Status::Fail, &leaky);
        let detail = serde_json::to_string(&finding).unwrap();
        assert!(!detail.contains("hunter2"), "{detail}");
        assert_eq!(
            finding.evidence().get(1),
            Some(&Evidence::shown("detail", leaky.detail().unwrap()))
        );
    }

    #[cfg(feature = "redact")]
    #[test]
    fn an_object_not_kept_says_what_to_change_in_it() {
        let unread = crate::Report::new("doctor")
            .set_extension("[]")
            .unwrap_err();
        for (error, what, todo) in [
            (
                ExtensionError::Leak(lunarlight_redact::Leak),
                "The application's object holds a known secret.",
                "Take the secret out of the object, and say that one is set in place of what it is.",
            ),
            (
                ExtensionError::Json(unread),
                "The application's object is not JSON a report keeps.",
                "Hand over one JSON object with each key once, as the detail says where it is not.",
            ),
        ] {
            let problem = error.explain(NOT_A_DURATION);
            assert_eq!(problem.code(), NOT_A_DURATION);
            assert_eq!(
                [problem.what(), problem.means(), problem.todo()],
                [
                    what,
                    "The object was not kept, and the report stays as it was.",
                    todo,
                ]
            );
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert!(problem.said().is_some(), "{error:?}");
        }
    }
}
