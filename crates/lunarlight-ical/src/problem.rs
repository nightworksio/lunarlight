//! A calendar that cannot be read or written, explained.

use lunarlight_problem::file::{Held, said};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Kind::TooLarge { .. }
            | Kind::LineTooLong { .. }
            | Kind::TooManyComponents { .. }
            | Kind::TooManyProperties { .. }
            | Kind::TooManyParams { .. }
            | Kind::TooDeep { .. }
            | Kind::CutShort => (
                messages::explained_read(),
                said::larger(Held::Read),
                said::split(),
            ),
            Kind::NotText => (
                messages::explained_read(),
                said::unread(),
                messages::explained_todo_not_text(),
            ),
            Kind::Empty | Kind::NotCalendar | Kind::Several => (
                messages::explained_read(),
                said::unread(),
                messages::explained_todo_calendar(),
            ),
            Kind::Name => (
                messages::explained_write(),
                messages::explained_unwritten(),
                messages::explained_todo_name(),
            ),
            Kind::Zone => (
                messages::explained_read(),
                said::unread(),
                messages::explained_todo_zone(),
            ),
            Kind::Year => (
                messages::explained_write(),
                messages::explained_unwritten(),
                messages::explained_todo_year(),
            ),
            Kind::Control => (
                messages::explained_write(),
                messages::explained_unwritten(),
                messages::explained_todo_control(),
            ),
            Kind::Recurrence => (
                messages::explained_write(),
                messages::explained_unwritten(),
                messages::explained_todo_recurrence(),
            ),
            Kind::Syntax
            | Kind::Unclosed
            | Kind::Mismatched
            | Kind::Outside
            | Kind::Value
            | Kind::EndAndDuration => (messages::explained_read(), said::unread(), said::repair()),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::Timestamp;

    use crate::{Calendar, Event, Limits, Property, Window};

    const UNWRITTEN: &str = "No calendar file was written.";
    const READ: &str = "The calendar file cannot be read.";
    const WRITE: &str = "The calendar cannot be written.";
    const REPAIR: &str = "Check the file at that line, or ask for a copy that is whole.";
    const SPLIT: &str = "Check that it is the file you meant, and split it if it is.";
    const UNREAD: &str = "Nothing in the file was read.";
    const LARGER: &str = "The file is larger in one place than this application reads.";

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
                .occurrences(&Window::new(Timestamp::MIN, Timestamp::MAX), |_| None).strict()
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
            (
                Calendar::new("p")
                    .with_event(&Event::new("u", Timestamp::UNIX_EPOCH).with_rule(
                        crate::Rule::parse("FREQ=DAILY").unwrap(),
                    ))
                    .unwrap_err(),
                WRITE,
                UNWRITTEN,
                "Give the event a start",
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
