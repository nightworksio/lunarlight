//! A question with no answer, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{ClientError, Kind, messages};

/// What the service said is not told again here: its own
/// [`Problem`](crate::Problem) holds it.
impl Explain for ClientError {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self.reason() {
            Kind::Ended => (
                messages::explained_ended_means(),
                messages::explained_ended_todo(),
            ),
            Kind::Refused if self.may_be_done() => (
                messages::explained_failed_means(),
                messages::explained_unsure_todo(),
            ),
            Kind::Refused => (
                messages::explained_refused_means(),
                messages::explained_refused_todo(),
            ),
            Kind::Offline => (
                messages::explained_offline_means(),
                messages::explained_offline_todo(),
            ),
            Kind::Unanswered => (
                messages::explained_unanswered_means(),
                messages::explained_unsure_todo(),
            ),
            Kind::Unreadable => (
                messages::explained_unreadable_means(),
                messages::explained_unreadable_todo(),
            ),
            Kind::Unsendable => (
                messages::explained_unsendable_means(),
                messages::explained_unsendable_todo(),
            ),
        };
        Problem::saying(code, &messages::explained_what(), &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_http::{HttpError, UnansweredKind};
    use lunarlight_said::Says as _;
    use lunarlight_secret::SecretText;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNASKED = "ACME-5" { status: 502, title: "No answer", docs: "Ask again." }
    }

    #[test]
    fn each_error_says_whether_it_was_done_and_what_to_do() {
        let failed = |kind| {
            let url = SecretText::plain("https://notes.example/");
            ClientError::from(HttpError::new(kind, &url, "gone"))
        };
        let refused_on = |status, ended| {
            let none = lunarlight_http::Headers::new();
            let response = lunarlight_http::Response::new(status, none, "");
            ClientError::refused(&response, None, ended)
        };
        let refused = |ended| refused_on(401, ended);
        let unfit = serde_json::from_str::<u8>("a").unwrap_err();
        for (error, means, todo) in [
            (refused(true), "nothing was done", "sign in"),
            (refused(false), "was not done", "what the service said"),
            (
                refused_on(504, false),
                "may have been done or not",
                "before a change",
            ),
            (
                failed(UnansweredKind::Unconnected),
                "was not sent, and nothing",
                "a network",
            ),
            (
                failed(UnansweredKind::Broken),
                "may have been done or not",
                "before a change",
            ),
            (
                ClientError::unreadable(200, &unfit),
                "is not known",
                "agree on the type",
            ),
            (
                failed(UnansweredKind::Refused),
                "as it is written",
                "where the page writes it",
            ),
        ] {
            let problem = error.explain(UNASKED);
            assert_eq!(problem.code(), UNASKED);
            assert!(problem.means().contains(means), "{problem:?}");
            assert!(problem.todo().contains(todo), "{problem:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert!(problem.said().is_some(), "{error}");
            assert_eq!(
                problem.detail_said().map(lunarlight_said::Said::json),
                Some(error.said().json())
            );
        }
    }
}
