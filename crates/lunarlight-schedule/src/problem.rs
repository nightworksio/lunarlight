//! A schedule or a quiet window that was not read, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Error;

/// What it means that a schedule was not read: nothing runs by it.
const UNSCHEDULED: &str = "Nothing runs at the times it was meant to name.";

/// What it means that a quiet window was not read: nothing is held back.
const UNQUIETED: &str = "Nothing is held back for quiet hours.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::Window | Self::Time | Self::NoWidth => (
                "The quiet hours cannot be read.",
                UNQUIETED,
                "Write the window as two times of day joined by -, such as 22:00-07:00.",
            ),
            Self::Days => (
                "The days of the quiet hours cannot be read.",
                UNQUIETED,
                "Name the days Mon to Sun, alone or as ranges joined by , such as Mon-Fri or \
                 Sat,Sun, before the window.",
            ),
            Self::Always => (
                "The quiet hours never end.",
                UNQUIETED,
                "Leave some of the week outside them, or hold everything back without a window.",
            ),
            Self::Interval => (
                "The interval is none a job runs by.",
                UNSCHEDULED,
                "Name a whole number of minutes from 1 to 525600, or a cron expression for a time \
                 of day.",
            ),
            Self::TooLong { .. } => (
                "The schedule is longer than any schedule needs.",
                UNSCHEDULED,
                "Write five fields, or one of @hourly, @daily, @weekly and @monthly.",
            ),
            Self::Never => (
                "The schedule never fires.",
                UNSCHEDULED,
                "Name a day that its months have.",
            ),
            _ => (
                "The schedule cannot be read.",
                UNSCHEDULED,
                "Write five fields of numbers, *, ranges, steps and lists, or one of @hourly, \
                 @daily, @weekly and @monthly.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Field;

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
