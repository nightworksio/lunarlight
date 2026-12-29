//! A frame that was not read, a plan that was not made, or a page that was
//! not shot, explained.

use lunarlight_problem::{Code, Explain, Problem};
use lunarlight_said::Sentence;

use crate::error::{Error, Reason};
use crate::messages;

/// What `reason` is, what it means and what to do about it.
const fn explained(reason: Reason) -> [Sentence<'static>; 3] {
    match reason {
        Reason::Unreadable | Reason::Malformed | Reason::Repeated => [
            messages::explained_frame_what(),
            messages::explained_unread(),
            messages::explained_frame_todo(),
        ],
        Reason::TooLarge | Reason::TooDeep => [
            messages::explained_larger_what(),
            messages::explained_unread(),
            messages::explained_larger_todo(),
        ],
        Reason::NoPages | Reason::TooManyPages => [
            messages::explained_pages_what(),
            messages::explained_unplanned(),
            messages::explained_pages_todo(),
        ],
        Reason::BadUrl => [
            messages::explained_url_what(),
            messages::explained_unplanned(),
            messages::explained_url_todo(),
        ],
        Reason::BadMarker => [
            messages::explained_marker_what(),
            messages::explained_unplanned(),
            messages::explained_marker_todo(),
        ],
        Reason::BadViewport | Reason::BadScale => [
            messages::explained_size_what(),
            messages::explained_unplanned(),
            messages::explained_size_todo(),
        ],
        Reason::TimedOut => [
            messages::explained_timed_out_what(),
            messages::explained_unshot(),
            messages::explained_timed_out_todo(),
        ],
        Reason::Navigation => [
            messages::explained_navigation_what(),
            messages::explained_unshot(),
            messages::explained_navigation_todo(),
        ],
        Reason::Crashed | Reason::Closed => [
            messages::explained_lost_what(),
            messages::explained_unshot(),
            messages::explained_lost_todo(),
        ],
        Reason::Refused => [
            messages::explained_refused_what(),
            messages::explained_unshot(),
            messages::explained_refused_todo(),
        ],
        Reason::BadMeasure | Reason::BadRect | Reason::BadImage => [
            messages::explained_answer_what(),
            messages::explained_unshot(),
            messages::explained_answer_todo(),
        ],
        Reason::BadName | Reason::DuplicateName => [
            messages::explained_name_what(),
            messages::explained_unshot(),
            messages::explained_name_todo(),
        ],
        Reason::TooMany => [
            messages::explained_many_what(),
            messages::explained_unshot(),
            messages::explained_many_todo(),
        ],
        Reason::BadSelector | Reason::BadSteps | Reason::BadMargin => [
            messages::explained_steps_what(),
            messages::explained_unplanned(),
            messages::explained_steps_todo(),
        ],
        Reason::Misdirected => [
            messages::explained_misdirected_what(),
            messages::explained_unplanned(),
            messages::explained_misdirected_todo(),
        ],
        Reason::Elsewhere => [
            messages::explained_elsewhere_what(),
            messages::explained_unprepared(),
            messages::explained_elsewhere_todo(),
        ],
        Reason::Unfit | Reason::NotPrepared => [
            messages::explained_unfit_what(),
            messages::explained_unprepared(),
            messages::explained_unfit_todo(),
        ],
    }
}

impl Explain for Reason {
    fn explain(&self, code: Code) -> Problem {
        let [what, means, todo] = explained(*self);
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let [what, means, todo] = explained(self.reason());
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use lunarlight_said::{Said, Says as _};

    use super::*;

    /// What it means that a frame was not read.
    const UNREAD: &str = "Nothing of the frame was acted on.";

    /// What it means that a plan was not made.
    const UNPLANNED: &str = "No plan was made, so no browser was told anything.";

    /// What it means that a page was not shot.
    const UNSHOT: &str = "The page has no shots, and the run went on to the next page.";

    /// What it means that a step was not carried out.
    const UNPREPARED: &str = "The run ended there, and no page was shot.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_SHOT = "ACME-1" { status: 502, title: "No shot", docs: "Try again." }
    }

    #[test]
    fn each_reason_says_what_it_means_and_what_to_do() {
        let mut classes = BTreeSet::new();
        for reason in Reason::ALL {
            let [what, means, todo] = explained(reason).map(|one| one.english().to_owned());
            classes.insert(what.clone());
            let means_by_kind = match reason.name() {
                "unreadable" | "too_large" | "too_deep" | "repeated" | "malformed" => UNREAD,
                "no_pages" | "too_many_pages" | "bad_url" | "bad_marker" | "bad_viewport"
                | "bad_scale" | "bad_selector" | "bad_steps" | "bad_margin" | "misdirected" => {
                    UNPLANNED
                }
                "elsewhere" | "unfit" | "not_prepared" => UNPREPARED,
                _ => UNSHOT,
            };
            assert_eq!(means, means_by_kind, "{reason:?}");
            let problem = reason.explain(NO_SHOT);
            assert_eq!(problem.code(), NO_SHOT);
            assert_eq!(problem.what(), what);
            assert_eq!(problem.means(), means);
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(reason.to_string().as_str()));
            let error = Error::new(reason).at(3);
            let problem = error.explain(NO_SHOT);
            assert_eq!(problem.what(), what);
            assert_eq!(problem.means(), means);
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert!(problem.said().is_some(), "{error}");
            assert_eq!(
                problem.detail_said().map(Said::json),
                Some(error.said().json())
            );
        }
        assert_eq!(classes.len(), 17);
        assert_eq!(
            explained(Reason::TimedOut)[2].english(),
            "Check that the page loads, or give the plan a longer time for each page."
        );
        assert_eq!(
            explained(Reason::BadUrl)[0].english(),
            "A page's address is not one a run takes."
        );
    }
}
