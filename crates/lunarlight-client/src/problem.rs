//! A question with no answer, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{ClientError, Kind};

/// What the service said is not told again here: its own
/// [`Problem`](crate::Problem) holds it.
impl Explain for ClientError {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self.reason() {
            Kind::Ended => (
                "The person is not signed in, and nothing was done.",
                "Have the person sign in, and ask again with what they wrote.",
            ),
            Kind::Refused if self.may_be_done() => (
                "The service failed, and what was asked for may have been done or not.",
                "Read what is there before a change is asked for again.",
            ),
            Kind::Refused => (
                "What was asked for was not done.",
                "Read what the service said of it, and ask again once that is put right.",
            ),
            Kind::Offline => (
                "The request was not sent, and nothing was done.",
                "Ask again once there is a network.",
            ),
            Kind::Unanswered => (
                "What was asked for may have been done or not.",
                "Read what is there before a change is asked for again.",
            ),
            Kind::Unreadable => (
                "What was asked for may have been done, and its answer is not known.",
                "Have the page and the service agree on the type: one of them is older than the other.",
            ),
            Kind::Unsendable => (
                "The request was not sent, and is not sent as it is written.",
                "Put right the question where the page writes it.",
            ),
        };
        let what = "A question of the page has no answer.";
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_http::{HttpError, UnansweredKind};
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
        }
    }
}
