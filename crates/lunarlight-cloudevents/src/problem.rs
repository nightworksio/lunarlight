//! An event that is not read or not made, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self.reason() {
            Kind::Json | Kind::NotAnEvent | Kind::NotABatch | Kind::Mode => (
                messages::explained_unread_means(),
                messages::explained_unread_todo(),
            ),
            Kind::TooLarge | Kind::TooDeep | Kind::TooManyExtensions | Kind::TooManyEvents => (
                messages::explained_larger_means(),
                messages::explained_larger_todo(),
            ),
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
            | Kind::Time => (
                messages::explained_attribute_means(),
                messages::explained_attribute_todo(),
            ),
            Kind::Data | Kind::BothData | Kind::Base64 | Kind::Charset => (
                messages::explained_data_means(),
                messages::explained_data_todo(),
            ),
        };
        Problem::saying(code, &messages::explained_what(), &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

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
            assert!(problem.said().is_some(), "{error}");
            assert_eq!(
                problem.detail_said().map(lunarlight_said::Said::json),
                Some(error.said().json())
            );
        }
    }
}
