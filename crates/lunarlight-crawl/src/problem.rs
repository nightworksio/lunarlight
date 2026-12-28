//! A sitemap that cannot be read, or written, explained.

use lunarlight_problem::file::{Held, said};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Kind, WriteError, messages};

/// A sitemap refused for this reason, explained without the place: an
/// [`Error`](crate::Error) is explained so, with the line it names as the
/// detail.
impl Explain for Kind {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Kind::NotASitemap => (
                messages::explained_what_not_a_sitemap(),
                said::unread(),
                messages::explained_todo_not_a_sitemap(),
            ),
            Kind::Encoding => (
                messages::explained_what_unread(),
                said::unread(),
                messages::explained_todo_encoding(),
            ),
            Kind::Xml(_) => (
                messages::explained_what_unread(),
                said::unread(),
                said::repair(),
            ),
            Kind::TooLarge { .. } | Kind::TooDeep { .. } | Kind::TooMany { .. } => (
                messages::explained_what_unread(),
                said::larger(Held::Read),
                messages::explained_todo_larger(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

impl Explain for WriteError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Unwritable { .. } => (
                messages::explained_what_unwritable(),
                messages::explained_todo_unwritable(),
            ),
            Self::TooMany { .. } | Self::TooLarge { .. } => (
                messages::explained_what_larger(),
                messages::explained_todo_split(),
            ),
        };
        Problem::saying(code, &what, &messages::explained_means_unwritten(), &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Entry, Error, Limits, Sitemap};

    const UNWRITTEN: &str = "No sitemap was written.";
    const UNREAD: &str = "Nothing in the file was read.";
    const LARGER: &str = "The file is larger in one place than this application reads.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_SITEMAP = "ACME-1" { status: 422, title: "No sitemap", docs: "Send another address." }
    }

    fn error(bytes: &[u8], limits: Limits) -> Error {
        Sitemap::read(bytes, limits).unwrap_err()
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        let limits = Limits::new();
        let deep = format!("<urlset>{}{}</urlset>", "<a>".repeat(16), "</a>".repeat(16));
        let cases = [
            (
                error(b"<html/>", limits),
                "The address does not answer",
                UNREAD,
                "Check that the address is the sitemap's",
            ),
            (
                error(b"<urlset>\xff</urlset>", limits),
                "The sitemap cannot be read.",
                UNREAD,
                "Ask the site's owner",
            ),
            (
                error(b"<urlset></url>", limits),
                "The sitemap cannot be read.",
                UNREAD,
                "Check the file at that line",
            ),
            (
                error(b"<urlset/>", limits.sitemap_bytes(2)),
                "The sitemap cannot be read.",
                LARGER,
                "Check that the address is the sitemap you meant",
            ),
            (
                error(deep.as_bytes(), limits),
                "The sitemap cannot be read.",
                LARGER,
                "Check that the address is the sitemap you meant",
            ),
            (
                error(b"<urlset><url/></urlset>", limits.entries(0)),
                "The sitemap cannot be read.",
                LARGER,
                "Check that the address is the sitemap you meant",
            ),
        ];
        for (error, what, means, todo) in cases {
            let problem = error.explain(NO_SITEMAP);
            assert_eq!(problem.code(), NO_SITEMAP);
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
    fn a_sitemap_not_written_says_what_to_do() {
        let unwritable = Sitemap::urls(vec![Entry::new("\u{1}")])
            .write()
            .unwrap_err();
        let problem = unwritable.explain(NO_SITEMAP);
        assert!(problem.what().starts_with("An entry of the sitemap"));
        assert_eq!(problem.means(), UNWRITTEN);
        assert!(problem.todo().starts_with("Take the control character"));
        assert_eq!(problem.detail(), Some(unwritable.to_string().as_str()));
        for large in [
            WriteError::TooMany { limit: 1 },
            WriteError::TooLarge { limit: 1 },
        ] {
            let problem = large.explain(NO_SITEMAP);
            assert!(problem.what().starts_with("The sitemap is larger"));
            assert!(problem.todo().starts_with("Split the entries"));
        }
    }
}
