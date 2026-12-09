//! A feed that cannot be read, explained.

use lunarlight_problem::file::{self, Held, REPAIR, UNREAD};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that a feed passes a limit.
const LARGER: &str = file::larger(Held::Read);

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Kind::NotAFeed => (
                "The address does not answer with a feed.",
                UNREAD,
                "Check that the address is the feed's, in RSS, Atom or JSON Feed, and not its site's.",
            ),
            Kind::Encoding => (
                "The feed cannot be read.",
                UNREAD,
                "Ask the feed's owner to write it in UTF-8.",
            ),
            Kind::Xml(_) | Kind::Json(_) => ("The feed cannot be read.", UNREAD, REPAIR),
            Kind::TooLarge { .. } | Kind::TooDeep { .. } | Kind::TooMany { .. } => (
                "The feed cannot be read.",
                LARGER,
                "Check that the address is the feed you meant, or raise the limit if it is.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Limits, Options, read};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_FEED = "ACME-1" { status: 422, title: "No feed", docs: "Send another address." }
    }

    fn error(text: &[u8], options: &Options) -> Error {
        read(text, options).unwrap_err()
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        let tiny = Options::new().limits(Limits::default().bytes(4).depth(8));
        let shallow = Options::new().limits(Limits::default().bytes(1024).depth(1));
        let none = Options::new().entries(0);
        let cases = [
            (
                error(b"<html/>", &Options::new()),
                "The address does not answer",
                UNREAD,
                "Check that the address is the feed's",
            ),
            (
                error(b"<rss>\xff</rss>", &Options::new()),
                "The feed cannot be read.",
                UNREAD,
                "Ask the feed's owner",
            ),
            (
                error(b"<rss></feed>", &Options::new()),
                "The feed cannot be read.",
                UNREAD,
                "Check the file at that line",
            ),
            (
                error(b"{\"version\": }", &Options::new()),
                "The feed cannot be read.",
                UNREAD,
                "Check the file at that line",
            ),
            (
                error(b"<rss></rss>", &tiny),
                "The feed cannot be read.",
                LARGER,
                "Check that the address is the feed you meant",
            ),
            (
                error(b"<rss><a/></rss>", &shallow),
                "The feed cannot be read.",
                LARGER,
                "Check that the address is the feed you meant",
            ),
            (
                error(b"<rss><channel><item/></channel></rss>", &none),
                "The feed cannot be read.",
                LARGER,
                "Check that the address is the feed you meant",
            ),
        ];
        for (error, what, means, todo) in cases {
            let problem = error.explain(NO_FEED);
            assert_eq!(problem.code(), NO_FEED);
            assert!(problem.what().starts_with(what), "{error}");
            assert_eq!(problem.means(), means, "{error}");
            assert!(problem.todo().starts_with(todo), "{error}");
            assert_eq!(
                problem.detail(),
                Some(error.to_string().as_str()),
                "{error}"
            );
        }
    }
}
