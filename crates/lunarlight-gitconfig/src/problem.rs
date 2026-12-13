//! A config file that cannot be read, explained.

use lunarlight_problem::file::{self, Held, REPAIR, SPLIT, UNREAD};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self.reason() {
            Kind::TooLarge { .. } => (file::larger(Held::Read), SPLIT),
            Kind::Header | Kind::Key | Kind::Escape | Kind::Unclosed => (UNREAD, REPAIR),
        };
        Problem::new(code, "The git config file cannot be read.", means, todo)
            .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GitConfig, Limits};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_CONFIG = "ACME-1" { status: 422, title: "No config", docs: "Send another file." }
    }

    #[test]
    fn each_refusal_says_what_it_means_and_what_to_do() {
        let cases = [
            ("[core\n", Limits::new(), UNREAD, REPAIR),
            ("[core]\n\tbare = \"x\n", Limits::new(), UNREAD, REPAIR),
            (
                "[core]\n",
                Limits::new().bytes(3),
                file::larger(Held::Read),
                SPLIT,
            ),
        ];
        for (text, limits, means, todo) in cases {
            let error = GitConfig::read(text, limits).unwrap_err();
            let problem = error.explain(NO_CONFIG);
            assert_eq!(problem.code(), NO_CONFIG);
            assert_eq!(problem.what(), "The git config file cannot be read.");
            assert_eq!(problem.means(), means);
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
