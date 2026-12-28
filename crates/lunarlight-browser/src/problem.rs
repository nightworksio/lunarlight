//! A frame that was not read, a plan that was not made, or a page that was
//! not shot, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::error::{Error, Reason};

/// What it means that a frame was not read.
const UNREAD: &str = "Nothing of the frame was acted on.";

/// What it means that a plan was not made.
const UNPLANNED: &str = "No plan was made, so no browser was told anything.";

/// What it means that a page was not shot.
const UNSHOT: &str = "The page has no shots, and the run went on to the next page.";

/// What it means that a step was not carried out.
const UNPREPARED: &str = "The run ended there, and no page was shot.";

/// What `reason` is, what it means and what to do about it.
const fn explained(reason: Reason) -> (&'static str, &'static str, &'static str) {
    match reason {
        Reason::Unreadable | Reason::Malformed | Reason::Repeated => (
            "A frame the browser sent could not be read.",
            UNREAD,
            "Check that the endpoint is a browser's, and that the protocol is the one it speaks.",
        ),
        Reason::TooLarge | Reason::TooDeep => (
            "A frame the browser sent is larger than the run reads.",
            UNREAD,
            "Raise the plan's limits where a page's capture is this large.",
        ),
        Reason::NoPages | Reason::TooManyPages => (
            "The plan names no page, or more than a run takes.",
            UNPLANNED,
            "Name at least one page, and split a longer list over several runs.",
        ),
        Reason::BadUrl => (
            "A page's address is not one a run takes.",
            UNPLANNED,
            "Give an http or https URL with a host and no login.",
        ),
        Reason::BadMarker => (
            "The marker is not an attribute name a run takes.",
            UNPLANNED,
            "Name an attribute of lower-case letters, digits and hyphens, such as data-shot.",
        ),
        Reason::BadViewport | Reason::BadScale => (
            "The viewport or the device scale is outside what a run takes.",
            UNPLANNED,
            "Give a viewport and a device scale a browser can lay a page out at.",
        ),
        Reason::TimedOut => (
            "A page was not shot within its time.",
            UNSHOT,
            "Check that the page loads, or give the plan a longer time for each page.",
        ),
        Reason::Navigation => (
            "The browser could not go to a page.",
            UNSHOT,
            "Check that the address is reachable from where the browser runs.",
        ),
        Reason::Crashed | Reason::Closed => (
            "The page's tab or the connection to the browser was lost.",
            UNSHOT,
            "Check that the browser is still running, and run the page again.",
        ),
        Reason::Refused => (
            "The browser answered a command with an error.",
            UNSHOT,
            "Check that the browser is one whose version speaks the protocol's commands.",
        ),
        Reason::BadMeasure | Reason::BadRect | Reason::BadImage => (
            "What the page or the browser answered is not what a run reads.",
            UNSHOT,
            "Check that the endpoint is a browser's and the page is one it can lay out.",
        ),
        Reason::BadName | Reason::DuplicateName => (
            "A marked element's name cannot be taken.",
            UNSHOT,
            "Name each marked element once, in letters, digits, dots, underscores and hyphens.",
        ),
        Reason::TooMany => (
            "The page marks more elements or texts than a run shoots.",
            UNSHOT,
            "Mark fewer of them, or raise the plan's bound on them.",
        ),
        Reason::BadSelector | Reason::BadSteps | Reason::BadMargin => (
            "The steps or the margin of the plan are not ones a run takes.",
            UNPLANNED,
            "Begin the steps by going somewhere, end them by waiting, and name each element.",
        ),
        Reason::Misdirected => (
            "A step fills in a value on a host it is not bound to.",
            UNPLANNED,
            "Go to a host the value may be sent to, or wait there, before the step that fills it.",
        ),
        Reason::Elsewhere => (
            "The page led elsewhere before a value was filled in.",
            UNPREPARED,
            "Wait for the address the page leads to in a step of its own, if the value is for it.",
        ),
        Reason::Unfit | Reason::NotPrepared => (
            "What is done before the pages was not done.",
            UNPREPARED,
            "Check the step's selector against the page the step before leads to.",
        ),
    }
}

impl Explain for Reason {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = explained(*self);
        Problem::new(code, what, means, todo).with_detail(self.says())
    }
}

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = explained(self.reason());
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_SHOT = "ACME-1" { status: 502, title: "No shot", docs: "Try again." }
    }

    #[test]
    fn each_reason_says_what_it_means_and_what_to_do() {
        let mut classes = BTreeSet::new();
        for reason in Reason::ALL {
            let (what, means, todo) = explained(reason);
            classes.insert(what);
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
            assert_eq!(problem.detail(), Some(reason.says()));
            let error = Error::new(reason).at(3);
            let problem = error.explain(NO_SHOT);
            assert_eq!(problem.what(), what);
            assert_eq!(problem.means(), means);
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
        assert_eq!(classes.len(), 17);
        assert_eq!(
            explained(Reason::TimedOut).2,
            "Check that the page loads, or give the plan a longer time for each page."
        );
        assert_eq!(
            explained(Reason::BadUrl).0,
            "A page's address is not one a run takes."
        );
    }
}
