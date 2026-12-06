//! A request nothing answered, explained.

use lunarlight_problem::{Code, Explain, Problem, still_failing};

use crate::error::{HttpError, Unanswered};

/// What it means that nothing of the request left.
const UNSENT: &str = "The request was not sent, so nothing was changed there.";

/// What it means that the request may have arrived.
const SENT: &str = "The request may have been acted on before the answer was lost.";

/// What it means and what to do follow from how far the request got: one that
/// may have been acted on is looked into before it is made again.
impl Explain for HttpError {
    fn explain(&self, code: Code) -> Problem {
        let (happened, todo) = match self.unanswered() {
            Unanswered::Refused => (
                "may not be reached from here",
                "Check the address, and what this application is allowed to reach.",
            ),
            Unanswered::Unconnected => (
                "could not be reached",
                "Check that the service is running and that its address is right, then try again.",
            ),
            Unanswered::Broken => (
                "broke off before it answered",
                "Check whether it was acted on, then try again if it was not.",
            ),
            Unanswered::TimedOut => (
                "did not answer in time",
                "Check whether it was acted on, then try again later if it was not.",
            ),
        };
        let means = if self.unanswered().unsent() {
            UNSENT
        } else {
            SENT
        };
        let reason = self.reason();
        let detail = still_failing(self.attempts()).map_or_else(
            || reason.to_owned(),
            |persisted| format!("{reason}; {persisted}"),
        );
        Problem::new(code, format!("{} {happened}.", self.url()), means, todo).with_detail(&detail)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_secret::SecretText;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_ANSWER = "ACME-1" { status: 502, title: "No answer", docs: "Try again." }
    }

    fn unanswered(how: Unanswered) -> HttpError {
        let url = SecretText::plain("https://api.example/items");
        HttpError::new(how, &url, "connection reset (os error 54)")
    }

    #[test]
    fn each_way_to_go_unanswered_says_what_it_means_and_what_to_do() {
        let explained = [
            (
                Unanswered::Refused,
                "https://api.example/items may not be reached from here.",
                "The request was not sent, so nothing was changed there.",
                "Check the address, and what this application is allowed to reach.",
            ),
            (
                Unanswered::Unconnected,
                "https://api.example/items could not be reached.",
                "The request was not sent, so nothing was changed there.",
                "Check that the service is running and that its address is right, then try again.",
            ),
            (
                Unanswered::Broken,
                "https://api.example/items broke off before it answered.",
                "The request may have been acted on before the answer was lost.",
                "Check whether it was acted on, then try again if it was not.",
            ),
            (
                Unanswered::TimedOut,
                "https://api.example/items did not answer in time.",
                "The request may have been acted on before the answer was lost.",
                "Check whether it was acted on, then try again later if it was not.",
            ),
        ];
        for (how, what, means, todo) in explained {
            let problem = unanswered(how).explain(NO_ANSWER);
            assert_eq!(problem.code(), NO_ANSWER);
            assert_eq!(problem.what(), what);
            assert_eq!(problem.means(), means);
            assert_eq!(problem.todo(), todo);
        }
    }

    #[test]
    fn the_detail_is_the_client_s_reason_and_how_hard_it_was_tried() {
        let once = unanswered(Unanswered::Broken);
        assert_eq!(
            once.explain(NO_ANSWER).detail(),
            Some("connection reset (os error 54)")
        );
        assert_eq!(
            once.clone().after(1).explain(NO_ANSWER).detail(),
            Some("connection reset (os error 54)")
        );
        assert_eq!(
            once.after(2).explain(NO_ANSWER).detail(),
            Some("connection reset (os error 54); still failing after 2 attempts")
        );
    }
}
