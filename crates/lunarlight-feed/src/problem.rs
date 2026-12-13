//! A feed that cannot be read, or polled, explained.

use lunarlight_problem::file::{self, Held, REPAIR, UNREAD};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Kind, PollError};

/// What it means that a poll found nothing: the cursor it began with is
/// the one to poll with again.
const UNPOLLED: &str = "Nothing of the feed was taken, and its cursor is as it was.";

/// What it means that a feed passes a limit.
const LARGER: &str = file::larger(Held::Read);

/// A text refused for this reason, explained without the place: an
/// [`Error`](crate::Error) is explained so, with the line it names as the
/// detail.
impl Explain for Kind {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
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

impl Explain for PollError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Unread(error) => return error.explain(code),
            Self::Refused(_) => (
                "The feed's address refused a page of it.",
                "Check that the address is still the feed's, and that it may be read as it is asked; a feed gone for good is no longer polled.",
            ),
            Self::Unanswered(_) => (
                "The feed's address did not answer.",
                "Check that it can be reached from here, then poll again.",
            ),
        };
        Problem::new(code, what, UNPOLLED, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Error, Limits, Options, read};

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
            // A page of a poll that is no feed is explained as the feed is.
            let polled = PollError::Unread(error).explain(NO_FEED);
            assert_eq!(polled.what(), error.explain(NO_FEED).what());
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

    #[test]
    fn a_page_refused_or_unanswered_says_the_cursor_is_kept() {
        let unanswered = PollError::Unanswered(lunarlight_http::UnansweredKind::TimedOut);
        for (error, what, todo) in [
            (
                PollError::Refused(410),
                "The feed's address refused",
                "Check that the address",
            ),
            (
                unanswered,
                "The feed's address did not answer",
                "Check that it can be reached",
            ),
        ] {
            let problem = error.explain(NO_FEED);
            assert!(problem.what().starts_with(what), "{error}");
            assert_eq!(problem.means(), UNPOLLED);
            assert!(problem.todo().starts_with(todo), "{error}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
