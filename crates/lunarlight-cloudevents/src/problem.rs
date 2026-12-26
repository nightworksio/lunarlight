//! An event that is not read or not made, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What happened, whatever is wrong with the event.
const WHAT: &str = "The event cannot be taken.";

/// What it means that a document or a message is not one of an event, and
/// what to do.
const UNREAD: (&str, &str) = (
    "What was sent is not an event as CloudEvents 1.0 writes one.",
    "Send one event as JSON, a batch of them where batches are asked for, or an event's attributes as headers.",
);

/// What it means that an event passes a bound, and what to do.
const LARGER: (&str, &str) = (
    "The event is larger than this application reads.",
    "Send less in one event, or fewer events in one batch, or raise the limit.",
);

/// What it means that an attribute is off its rule, and what to do.
const ATTRIBUTE: (&str, &str) = (
    "An attribute of the event is not as CloudEvents 1.0 asks.",
    "Correct the attribute the detail names, and send the event again.",
);

/// What it means that the data is off its media type, and what to do.
const DATA: (&str, &str) = (
    "The data of the event is not what its media type says it is.",
    "Correct the data or `datacontenttype`, and send the event again.",
);

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self.reason() {
            Kind::Json | Kind::NotAnEvent | Kind::NotABatch | Kind::Mode => UNREAD,
            Kind::TooLarge | Kind::TooDeep | Kind::TooManyExtensions | Kind::TooManyEvents => {
                LARGER
            }
            Kind::Repeated
            | Kind::Missing
            | Kind::Empty
            | Kind::SpecVersion
            | Kind::Name
            | Kind::Type
            | Kind::Characters
            | Kind::Escape
            | Kind::Uri
            | Kind::MediaType
            | Kind::Time => ATTRIBUTE,
            Kind::Data | Kind::BothData | Kind::Base64 | Kind::Charset => DATA,
        };
        Problem::new(code, WHAT, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_EVENT = "ACME-1" { status: 400, title: "No event", docs: "Send another." }
    }

    #[test]
    fn each_refusal_says_what_it_means_and_what_to_do() {
        for (kind, means, todo) in [
            (Kind::Mode, "What was sent is not", "Send one event as JSON"),
            (
                Kind::TooLarge,
                "The event is larger",
                "Send less in one event",
            ),
            (
                Kind::Time,
                "An attribute of the event",
                "Correct the attribute",
            ),
            (Kind::Base64, "The data of the event", "Correct the data"),
        ] {
            let error = Error::about(kind, "time");
            let problem = error.explain(NO_EVENT);
            assert_eq!(problem.code(), NO_EVENT);
            assert_eq!(problem.what(), "The event cannot be taken.");
            assert!(problem.means().starts_with(means), "{}", problem.means());
            assert!(problem.todo().starts_with(todo), "{}", problem.todo());
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
