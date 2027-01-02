//! A config file that cannot be read, explained.

use lunarlight_problem::file::{Held, said};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Kind, messages};

/// A text refused for this reason, explained without the place: an
/// [`Error`](crate::Error) is explained so, with the line it names as the
/// detail.
impl Explain for Kind {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self {
            Kind::TooLarge { .. } => (said::larger(Held::Read), said::split()),
            Kind::Header | Kind::Key | Kind::Escape | Kind::Unclosed => {
                (said::unread(), said::repair())
            }
        };
        Problem::saying(code, &messages::explained_what(), &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;
    use crate::{GitConfig, Limits};

    const LARGER: &str = "The file is larger in one place than this application reads.";
    const REPAIR: &str = "Check the file at that line, or ask for a copy that is whole.";
    const SPLIT: &str = "Check that it is the file you meant, and split it if it is.";
    const UNREAD: &str = "Nothing in the file was read.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_CONFIG = "ACME-1" { status: 422, title: "No config", docs: "Send another file." }
    }

    #[test]
    fn each_refusal_says_what_it_means_and_what_to_do() {
        let cases = [
            ("[core\n", Limits::new(), UNREAD, REPAIR),
            ("[core]\n\tbare = \"x\n", Limits::new(), UNREAD, REPAIR),
            ("[core]\n", Limits::new().bytes(3), LARGER, SPLIT),
        ];
        for (text, limits, means, todo) in cases {
            let error = GitConfig::read(text, limits).unwrap_err();
            let problem = error.explain(NO_CONFIG);
            assert_eq!(problem.code(), NO_CONFIG);
            assert_eq!(problem.what(), "The git config file cannot be read.");
            assert_eq!(problem.means(), means);
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert!(problem.said().is_some(), "{error}");
            assert_eq!(
                problem.detail_said().map(lunarlight_said::Said::json),
                Some(error.said().json())
            );
        }
    }
}
