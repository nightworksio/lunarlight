//! A schedule or a quiet window that was not read, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::Window | Self::Time | Self::NoWidth => (
                messages::explained_window_what(),
                messages::explained_unquieted(),
                messages::explained_window_todo(),
            ),
            Self::Days => (
                messages::explained_days_what(),
                messages::explained_unquieted(),
                messages::explained_days_todo(),
            ),
            Self::Always => (
                messages::explained_always_what(),
                messages::explained_unquieted(),
                messages::explained_always_todo(),
            ),
            Self::Interval => (
                messages::explained_interval_what(),
                messages::explained_unscheduled(),
                messages::explained_interval_todo(),
            ),
            Self::TooLong { .. } => (
                messages::explained_too_long_what(),
                messages::explained_unscheduled(),
                messages::explained_too_long_todo(),
            ),
            Self::Never => (
                messages::explained_never_what(),
                messages::explained_unscheduled(),
                messages::explained_never_todo(),
            ),
            _ => (
                messages::explained_unread_what(),
                messages::explained_unscheduled(),
                messages::explained_unread_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Field;

    const UNSCHEDULED: &str = "Nothing runs at the times it was meant to name.";
    const UNQUIETED: &str = "Nothing is held back for quiet hours.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_SCHEDULE = "ACME-1" { status: 422, title: "No schedule", docs: "Try another." }
    }

    #[test]
    fn each_error_says_what_it_means_and_what_to_do() {
        let cases = [
            (Error::Window, UNQUIETED, "Write the window"),
            (Error::Time, UNQUIETED, "Write the window"),
            (Error::NoWidth, UNQUIETED, "Write the window"),
            (
                Error::TooLong { limit: 1 },
                UNSCHEDULED,
                "Write five fields, or",
            ),
            (Error::Never, UNSCHEDULED, "Name a day"),
            (Error::Interval, UNSCHEDULED, "Name a whole number"),
            (Error::Days, UNQUIETED, "Name the days Mon to Sun"),
            (Error::Always, UNQUIETED, "Leave some of the week"),
            (
                Error::Name { field: Field::Day },
                UNSCHEDULED,
                "Write five fields of",
            ),
            (
                Error::Fields { found: 2 },
                UNSCHEDULED,
                "Write five fields of",
            ),
        ];
        for (error, means, todo) in cases {
            let problem = error.explain(NO_SCHEDULE);
            assert_eq!(problem.code(), NO_SCHEDULE);
            assert_eq!(problem.means(), means, "{error}");
            assert!(problem.todo().starts_with(todo), "{error}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
        assert_eq!(
            Error::Window.explain(NO_SCHEDULE).what(),
            "The quiet hours cannot be read."
        );
        assert_eq!(
            Error::Never.explain(NO_SCHEDULE).what(),
            "The schedule never fires."
        );
        assert_eq!(
            Error::Days.explain(NO_SCHEDULE).what(),
            "The days of the quiet hours cannot be read."
        );
        assert_eq!(
            Error::Always.explain(NO_SCHEDULE).what(),
            "The quiet hours never end."
        );
        assert_eq!(
            Error::TooLong { limit: 1 }.explain(NO_SCHEDULE).what(),
            "The schedule is longer than any schedule needs."
        );
        assert_eq!(
            Error::Shortcut.explain(NO_SCHEDULE).what(),
            "The schedule cannot be read."
        );
    }
}
