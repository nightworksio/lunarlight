//! A cassette that could not be read, and a recording that is not handed
//! over, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::read::ReadError;
use crate::scrub::Refused;

/// What it means that a cassette was not read.
const UNREAD: &str = "Nothing is replayed from it.";

/// What it means that a recording was refused.
const UNWRITTEN: &str = "The recording was not handed over, so no file holds it.";

/// The error's own sentence is the detail. It says where, and never quotes
/// the file.
impl Explain for ReadError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::TooLong { .. } => "Record fewer exchanges in one cassette.",
            Self::NotJson => "Record the cassette again: it was cut off, or changed by hand.",
            Self::Version { .. } => {
                "Record the cassette again, or read it with the version that wrote it."
            }
            Self::Invalid { .. } => "Record the cassette again, or correct that part of it.",
        };
        Problem::new(code, "The cassette could not be read.", UNREAD, todo)
            .with_detail(&self.to_string())
    }
}

/// A leak says where the credential is and never what it is, so its places
/// are the detail.
impl Explain for Refused {
    fn explain(&self, code: Code) -> Problem {
        match self {
            Self::Leak(leaks) => Problem::new(
                code,
                "The recording would still hold a credential.",
                UNWRITTEN,
                "Hand the scrubber the secret as it is written there, or leave that exchange out.",
            )
            .with_detail(&leaks.places().join("; ")),
            Self::Rules(error) => Problem::new(
                code,
                "The rules the recording is scrubbed by cannot be used.",
                UNWRITTEN,
                "Change the rule the detail names, then record again.",
            )
            .with_detail(&error.to_string()),
            Self::Format(error) => Problem::new(
                code,
                "The recording is not a cassette a reader takes.",
                UNWRITTEN,
                "Record again, and report this if it happens again: a recorder writes what a reader takes.",
            )
            .with_detail(&error.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_redact::RuleError;

    use super::*;
    use crate::leak::Leaks;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        CASSETTE = "ACME-1" { status: 500, title: "No cassette", docs: "Record again." }
    }

    #[test]
    fn each_cassette_that_is_not_read_says_why_and_what_to_do() {
        for (error, todo, detail) in [
            (
                ReadError::TooLong { limit: 16 },
                "Record fewer exchanges in one cassette.",
                "the cassette is longer than 16 bytes".to_owned(),
            ),
            (
                ReadError::NotJson,
                "Record the cassette again: it was cut off, or changed by hand.",
                "the cassette is not JSON".to_owned(),
            ),
            (
                ReadError::Version { found: Some(9) },
                "Record the cassette again, or read it with the version that wrote it.",
                format!(
                    "the cassette is of version 9, and this reads version {} only",
                    crate::VERSION
                ),
            ),
            (
                ReadError::Invalid {
                    at: "exchanges[0].request.url".to_owned(),
                    wanted: "a text",
                },
                "Record the cassette again, or correct that part of it.",
                "exchanges[0].request.url in the cassette is not a text".to_owned(),
            ),
        ] {
            let problem = error.explain(CASSETTE);
            assert_eq!(problem.code(), CASSETTE);
            assert_eq!(problem.what(), "The cassette could not be read.");
            assert_eq!(problem.means(), "Nothing is replayed from it.");
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(detail.as_str()));
        }
    }

    #[test]
    fn each_recording_that_is_refused_says_why_and_what_to_do() {
        let places = vec![
            "exchange 0, in the body of the response".to_owned(),
            "exchange 2, in the URL".to_owned(),
        ];
        for (refused, what, todo, detail) in [
            (
                Refused::Leak(Leaks(places)),
                "The recording would still hold a credential.",
                "Hand the scrubber the secret as it is written there, or leave that exchange out.",
                "exchange 0, in the body of the response; exchange 2, in the URL",
            ),
            (
                Refused::Rules(RuleError::Known),
                "The rules the recording is scrubbed by cannot be used.",
                "Change the rule the detail names, then record again.",
                "the known values are too many or too long to be looked for at once",
            ),
            (
                Refused::Format(ReadError::NotJson),
                "The recording is not a cassette a reader takes.",
                "Record again, and report this if it happens again: a recorder writes what a reader takes.",
                "the cassette is not JSON",
            ),
        ] {
            let problem = refused.explain(CASSETTE);
            assert_eq!(problem.code(), CASSETTE);
            assert_eq!(problem.what(), what);
            assert_eq!(
                problem.means(),
                "The recording was not handed over, so no file holds it."
            );
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(detail));
        }
    }
}
