//! A file that cannot be read, explained.

use lunarlight_problem::file::{Held, said};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Kind, messages};

/// A file refused for this reason, explained without the place: what an
/// [`Error`](crate::Error) is explained as, with the line it names as the
/// detail.
impl Explain for Kind {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self {
            Kind::NotText => (said::unread(), messages::explained_todo_not_text()),
            Kind::TooLarge { .. }
            | Kind::TooManyRows { .. }
            | Kind::RowTooLong { .. }
            | Kind::TooManyCells { .. }
            | Kind::TooManyFileCells { .. }
            | Kind::CellTooLong { .. } => (said::larger(Held::Read), said::split()),
            Kind::Unclosed => (said::unread(), said::repair()),
        };
        Problem::saying(code, &messages::explained_what(), &means, &todo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Limits, Reading};

    const REPAIR: &str = "Check the file at that line, or ask for a copy that is whole.";
    const SPLIT: &str = "Check that it is the file you meant, and split it if it is.";
    const UNREAD: &str = "Nothing in the file was read.";
    const LARGER: &str = "The file is larger in one place than this application reads.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_CSV = "ACME-1" { status: 422, title: "No CSV", docs: "Send another file." }
    }

    #[test]
    fn each_refusal_says_what_it_means_and_what_to_do() {
        let cases = [
            (
                Reading::new().read(b"\xFF"),
                UNREAD,
                "Save the file as UTF-8, and send it again.",
            ),
            (Reading::new().read(b"\"a"), UNREAD, REPAIR),
            (
                Reading::new().limits(Limits::new().rows(1)).read(b"a\nb"),
                LARGER,
                SPLIT,
            ),
        ];
        for (answer, means, todo) in cases {
            let error = answer.unwrap_err();
            let problem = error.explain(NO_CSV);
            assert_eq!(problem.code(), NO_CSV);
            assert_eq!(problem.what(), "The CSV file cannot be read.");
            assert_eq!(problem.means(), means);
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert_eq!(error.reason().explain(NO_CSV).detail(), None);
        }
    }
}
