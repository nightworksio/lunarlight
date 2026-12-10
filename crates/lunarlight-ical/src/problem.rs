//! A calendar that cannot be read or written, explained.

use lunarlight_problem::file::{self, Held, REPAIR, SPLIT, UNREAD};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that a file passes a limit.
const LARGER: &str = file::larger(Held::Read);

/// What it means that a calendar was not written: nothing of it is.
const UNWRITTEN: &str = "No calendar file was written.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Kind::TooLarge { .. }
            | Kind::LineTooLong { .. }
            | Kind::TooManyComponents { .. }
            | Kind::TooManyProperties { .. }
            | Kind::TooManyParams { .. }
            | Kind::TooDeep { .. } => (READ, LARGER, SPLIT),
            Kind::NotText => (
                READ,
                UNREAD,
                "Save the calendar as UTF-8, and send it again.",
            ),
            Kind::Empty | Kind::NotCalendar | Kind::Several => (
                READ,
                UNREAD,
                "Check that it is the calendar file you meant, holding one calendar.",
            ),
            Kind::Name => (
                WRITE,
                UNWRITTEN,
                "Name each component, property and parameter with letters, digits and -.",
            ),
            Kind::Zone => (
                READ,
                UNREAD,
                "Define the zone in the file with a VTIMEZONE, or name one the time zone database has.",
            ),
            Kind::Year => (
                WRITE,
                UNWRITTEN,
                "Give a time between the years 0 and 9999.",
            ),
            Kind::Control => (
                WRITE,
                UNWRITTEN,
                "Take the control characters out of the value, or write it as a text, which escapes them.",
            ),
            Kind::Syntax
            | Kind::Unclosed
            | Kind::Mismatched
            | Kind::Outside
            | Kind::Value
            | Kind::EndAndDuration => (READ, UNREAD, REPAIR),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

/// What it is that a file was refused.
const READ: &str = "The calendar file cannot be read.";

/// What it is that a calendar was refused for writing.
const WRITE: &str = "The calendar cannot be written.";

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::Timestamp;

    use crate::{Calendar, Event, Limits, Property, Window};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_CALENDAR = "ACME-1" { status: 422, title: "No calendar", docs: "Send another file." }
    }

    #[test]
    fn each_refusal_says_what_it_means_and_what_to_do() {
        let read =
            |text: &str, limits: Limits| Calendar::read(text.as_bytes(), limits).unwrap_err();
        let written = |property: Property| {
            Calendar::new("p")
                .with_property(property)
                .write()
                .unwrap_err()
        };
        let cases = [
            (
                read("BEGIN:VCALENDAR\r\nEND:VCALENDAR", Limits::new().bytes(3)),
                READ,
                LARGER,
                SPLIT,
            ),
            (
                Calendar::read(b"BEGIN:VCALENDAR\r\nX:\xFF\r\n", Limits::new()).unwrap_err(),
                READ,
                UNREAD,
                "Save the calendar",
            ),
            (read("", Limits::new()), READ, UNREAD, "Check that it is"),
            (
                read("BEGIN:VCALENDAR\r\nX", Limits::new()),
                READ,
                UNREAD,
                REPAIR,
            ),
            (
                Calendar::read(
                    b"BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART;TZID=Nowhere:20261224T090000\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
                    Limits::new(),
                )
                .unwrap()
                .occurrences(&Window::new(Timestamp::MIN, Timestamp::MAX), |_| None)
                .unwrap_err(),
                READ,
                UNREAD,
                "Define the zone",
            ),
            (
                written(Property::raw("A B", "")),
                WRITE,
                UNWRITTEN,
                "Name each",
            ),
            (
                Calendar::new("p")
                    .with_event(&Event::new("u", Timestamp::MIN))
                    .unwrap_err(),
                WRITE,
                UNWRITTEN,
                "Give a time",
            ),
            (
                written(Property::raw("URL", "a\nb")),
                WRITE,
                UNWRITTEN,
                "Take the control",
            ),
        ];
        for (error, what, means, todo) in cases {
            let problem = error.explain(NO_CALENDAR);
            assert_eq!(problem.code(), NO_CALENDAR);
            assert_eq!(problem.what(), what, "{error}");
            assert_eq!(problem.means(), means, "{error}");
            assert!(problem.todo().starts_with(todo), "{error}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
