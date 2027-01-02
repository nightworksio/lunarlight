//! Why an address is no page of this machine's own, and why no browser was
//! opened, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{OpenError, PageError, messages};

impl Explain for PageError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Unreadable => messages::explained_page_unreadable(),
            Self::Scheme => messages::explained_page_scheme(),
            Self::Login => messages::explained_page_login(),
            Self::Elsewhere => messages::explained_page_elsewhere(),
        };
        Problem::saying(
            code,
            &messages::explained_page_what(),
            &messages::explained_page_means(),
            &todo,
        )
        .detailed(self)
    }
}

/// The page is served all the same, so each says how its person gets to it.
impl Explain for OpenError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Remote => messages::explained_browser_remote(),
            Self::NoDisplay => messages::explained_browser_no_display(),
            Self::NoOpener => messages::explained_browser_no_opener(),
            Self::Failed => messages::explained_browser_failed(),
        };
        Problem::saying(
            code,
            &messages::explained_browser_what(),
            &messages::explained_browser_means(),
            &todo,
        )
        .detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        PAGE = "ACME-3" { status: 500, title: "No page", docs: "Open it by hand." }
    }

    #[test]
    fn each_address_that_is_no_page_says_what_to_write() {
        for (error, todo) in [
            (
                PageError::Unreadable,
                "Write it as a URL, such as http://127.0.0.1:8080/.",
            ),
            (PageError::Scheme, "Serve the page over http or https."),
            (PageError::Login, "Leave the login out of the address."),
            (
                PageError::Elsewhere,
                "Name a page at localhost or at a loopback address.",
            ),
        ] {
            let problem = error.explain(PAGE);
            assert_eq!(problem.code(), PAGE);
            assert_eq!(
                (problem.what(), problem.means(), problem.todo()),
                (
                    "The address is no page of this machine's own.",
                    "No browser was asked to open it.",
                    todo
                )
            );
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn a_page_that_is_not_opened_says_how_its_person_gets_to_it() {
        for (error, todo) in [
            (
                OpenError::Remote,
                "Forward the page's port to the machine you sit at, and open the address there.",
            ),
            (
                OpenError::NoDisplay,
                "Open the address in a browser that can reach this machine.",
            ),
            (
                OpenError::NoOpener,
                "Open the address in a browser yourself, or install one that opens pages for other \
                 programs.",
            ),
            (OpenError::Failed, "Open the address in a browser yourself."),
        ] {
            let problem = error.explain(PAGE);
            assert_eq!(problem.code(), PAGE);
            assert_eq!(
                (problem.what(), problem.means(), problem.todo()),
                (
                    "No browser was opened.",
                    "The page is not shown, and is at its address still.",
                    todo
                )
            );
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
