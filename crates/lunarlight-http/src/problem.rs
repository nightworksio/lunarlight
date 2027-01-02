//! A request nothing answered, a response's field that could not be read,
//! a next page that is not followed, a host name that is not one and a URL
//! no credential may be sent below, explained.

use lunarlight_problem::{Code, Explain, Problem, still_failing};

use crate::base::BaseError;
use crate::challenge::ChallengeError;
use crate::error::{HttpError, UnansweredKind, UnconnectedKind};
use crate::host::HostNameError;
use crate::link::{LinkError, NextPageError};
use crate::streamed::PieceError;

#[cfg(feature = "http")]
mod converted;
mod local;
mod multipart;
mod range;
mod session;
mod trace_context;
mod values;

/// What it means that nothing of the request left.
const UNSENT: &str = "The request was not sent, so nothing was changed there.";

/// What it means that the request may have arrived.
const SENT: &str = "The request may have been acted on before the answer was lost.";

/// What it means and what to do follow from how far the request got: one that
/// may have been acted on is looked into before it is made again.
impl Explain for HttpError {
    fn explain(&self, code: Code) -> Problem {
        let (happened, todo) = match self.unanswered() {
            UnansweredKind::Unsendable => (
                "cannot be sent as it is written",
                "Write the request otherwise: its reason says what no client sends.",
            ),
            UnansweredKind::Refused => (
                "may not be reached from here",
                "Check the address, and what this application is allowed to reach.",
            ),
            UnansweredKind::Unconnected => {
                ("could not be reached", unconnected(self.unconnected()))
            }
            UnansweredKind::Broken => (
                "broke off before it answered",
                "Check whether it was acted on, then try again if it was not.",
            ),
            UnansweredKind::TimedOut => (
                "did not answer in time",
                "Check whether it was acted on, then try again later if it was not.",
            ),
        };
        let means = if self.unanswered().unsent() {
            UNSENT
        } else {
            SENT
        };
        let reason = self.reason();
        let detail = still_failing(self.attempts()).map_or_else(
            || reason.to_owned(),
            |persisted| format!("{reason}; {persisted}"),
        );
        Problem::new(code, format!("{} {happened}.", self.url()), means, todo).with_detail(&detail)
    }
}

/// What to do where no connection was made: a certificate that was refused
/// is refused again however often it is tried.
const fn unconnected(why: Option<UnconnectedKind>) -> &'static str {
    match why {
        Some(UnconnectedKind::Untrusted) => {
            "Check the certificate the service shows, and the authorities or the certificates \
             this application trusts."
        }
        _ => "Check that the service is running and that its address is right, then try again.",
    }
}

/// A body too long is the caller's to read more of, or the service's to
/// send less of; one that broke off is explained as its request is.
impl Explain for PieceError {
    fn explain(&self, code: Code) -> Problem {
        match self {
            Self::TooLong(long) => Problem::new(
                code,
                "The answer is longer than is read.",
                "What was read of it is its start, and is not the whole.",
                "Raise the most bytes that are read where the answer may be this long, or ask \
                 the service for less at once.",
            )
            .with_detail(&long.to_string()),
            Self::Unanswered(error) => error.explain(code),
        }
    }
}

/// What it means that a field of a response was not read.
const UNREAD: &str = "Nothing of the field is used, as if the response did not have it.";

/// What to do about a field a service wrote wrongly, which is the service's
/// to correct.
const REPORT: &str =
    "Report it to whoever runs the service: the field is not written as its RFC says.";

/// What to do about a field that holds more than is read.
const FEWER: &str = "Ask the service for less at once, or report it to whoever runs the service.";

/// The error's own sentence is the detail. It gives the reason and never the
/// field, which may carry a step of a handshake.
impl Explain for ChallengeError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::TooLong | Self::TooMany => FEWER,
            Self::Malformed => REPORT,
        };
        Problem::new(
            code,
            "The challenges of the response could not be read.",
            UNREAD,
            todo,
        )
        .with_detail(&self.to_string())
    }
}

/// The error's own sentence is the detail. It gives the reason and never the
/// field, whose targets may be signed.
impl Explain for LinkError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::TooLong | Self::TooMany => FEWER,
            Self::Malformed => REPORT,
        };
        Problem::new(
            code,
            "The links of the response could not be read.",
            UNREAD,
            todo,
        )
        .with_detail(&self.to_string())
    }
}

/// Links that cannot be read are explained as [`LinkError`] explains them.
/// A next page at another origin is the service's to explain, or the
/// caller's to follow where it trusts that origin: the request after it
/// would carry the listing's credential there. The detail names the origin,
/// which holds no credential, and nothing of the page's path or query,
/// which a service may sign.
impl Explain for NextPageError {
    fn explain(&self, code: Code) -> Problem {
        match self {
            Self::Links(refused) => refused.explain(code),
            Self::Elsewhere(_) => Problem::new(
                code,
                "The next page of a listing is at another origin than the page that names it.",
                "The listing ends there: no request, and no credential it carries, goes to \
                 that origin.",
                "Report it to whoever runs the service; where the origin is one you trust, \
                 ask it for the page with the credential that is meant for it.",
            )
            .with_detail(&self.to_string()),
        }
    }
}

/// The error's own sentence is the detail. It gives the fault and its place
/// and never the text, which may be a whole URL with a credential in it.
impl Explain for HostNameError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A host name could not be read.",
            "Nothing is reached by it, and nothing it names is allowed.",
            "Write it as labels of ASCII letters, digits and hyphens parted by dots, \
             a name in another script in its ASCII form (`xn--`).",
        )
        .with_detail(&self.to_string())
    }
}

/// A credential would be sent below the URL, so it is refused before
/// anything is sent; the fault says what to write instead.
impl Explain for BaseError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A URL could not be used as where a credential is sent.",
            "Nothing is sent to it, so no credential goes where it may be read.",
            "Write it as an https URL with a host and no login, or allow plain http \
             where the service is reached over a network that is trusted.",
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_secret::SecretText;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_ANSWER = "ACME-1" { status: 502, title: "No answer", docs: "Try again." }
    }

    fn unanswered(how: UnansweredKind) -> HttpError {
        let url = SecretText::plain("https://api.example/items");
        HttpError::new(how, &url, "connection reset (os error 54)")
    }

    #[test]
    fn each_way_to_go_unanswered_says_what_it_means_and_what_to_do() {
        let explained = [
            (
                UnansweredKind::Unsendable,
                "https://api.example/items cannot be sent as it is written.",
                "The request was not sent, so nothing was changed there.",
                "Write the request otherwise: its reason says what no client sends.",
            ),
            (
                UnansweredKind::Refused,
                "https://api.example/items may not be reached from here.",
                "The request was not sent, so nothing was changed there.",
                "Check the address, and what this application is allowed to reach.",
            ),
            (
                UnansweredKind::Unconnected,
                "https://api.example/items could not be reached.",
                "The request was not sent, so nothing was changed there.",
                "Check that the service is running and that its address is right, then try again.",
            ),
            (
                UnansweredKind::Broken,
                "https://api.example/items broke off before it answered.",
                "The request may have been acted on before the answer was lost.",
                "Check whether it was acted on, then try again if it was not.",
            ),
            (
                UnansweredKind::TimedOut,
                "https://api.example/items did not answer in time.",
                "The request may have been acted on before the answer was lost.",
                "Check whether it was acted on, then try again later if it was not.",
            ),
        ];
        for (how, what, means, todo) in explained {
            let problem = unanswered(how).explain(NO_ANSWER);
            assert_eq!(problem.code(), NO_ANSWER);
            assert_eq!(problem.what(), what);
            assert_eq!(problem.means(), means);
            assert_eq!(problem.todo(), todo);
        }
    }

    #[test]
    fn a_certificate_refused_is_not_to_be_tried_again_as_it_is() {
        let url = SecretText::plain("https://api.example/items");
        for (why, todo) in [
            (
                UnconnectedKind::Untrusted,
                "Check the certificate the service shows, and the authorities or the \
                 certificates this application trusts.",
            ),
            (
                UnconnectedKind::TimedOut,
                "Check that the service is running and that its address is right, then try again.",
            ),
        ] {
            let problem = HttpError::unconnecting(&url, why, "why").explain(NO_ANSWER);
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some("why"));
        }
    }

    #[test]
    fn a_body_with_no_next_piece_says_what_to_do_about_its_length_or_its_request() {
        let long = PieceError::TooLong(crate::TooLong::new(4)).explain(NO_ANSWER);
        assert_eq!(long.what(), "The answer is longer than is read.");
        assert_eq!(
            long.means(),
            "What was read of it is its start, and is not the whole."
        );
        assert_eq!(
            long.todo(),
            "Raise the most bytes that are read where the answer may be this long, or ask the \
             service for less at once."
        );
        assert_eq!(
            long.detail(),
            Some("the body is longer than is read, which is 4 bytes")
        );
        let broken = unanswered(UnansweredKind::Broken);
        assert_eq!(
            PieceError::Unanswered(broken.clone()).explain(NO_ANSWER),
            broken.explain(NO_ANSWER)
        );
    }

    #[test]
    fn the_detail_is_the_client_s_reason_and_how_hard_it_was_tried() {
        let once = unanswered(UnansweredKind::Broken);
        assert_eq!(
            once.explain(NO_ANSWER).detail(),
            Some("connection reset (os error 54)")
        );
        assert_eq!(
            once.clone().after(1).explain(NO_ANSWER).detail(),
            Some("connection reset (os error 54)")
        );
        assert_eq!(
            once.after(2).explain(NO_ANSWER).detail(),
            Some("connection reset (os error 54); still failing after 2 attempts")
        );
    }

    #[test]
    fn challenges_that_are_not_read_say_why_and_who_corrects_them() {
        for (error, todo, detail) in [
            (
                ChallengeError::TooLong,
                FEWER,
                "its challenges are longer than are read",
            ),
            (
                ChallengeError::TooMany,
                FEWER,
                "it has more challenges, or parameters on a challenge, than are read",
            ),
            (
                ChallengeError::Malformed,
                REPORT,
                "its challenges are not written as RFC 9110 says",
            ),
        ] {
            let problem = error.explain(NO_ANSWER);
            assert_eq!(problem.code(), NO_ANSWER);
            assert_eq!(
                problem.what(),
                "The challenges of the response could not be read."
            );
            assert_eq!(
                problem.means(),
                "Nothing of the field is used, as if the response did not have it."
            );
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(detail));
        }
    }

    #[test]
    fn a_url_no_credential_may_go_below_says_its_fault() {
        let error = crate::Base::new("http://api.example", crate::Plain::Refused).unwrap_err();
        let problem = error.explain(NO_ANSWER);
        assert_eq!(problem.code(), NO_ANSWER);
        assert_eq!(
            problem.what(),
            "A URL could not be used as where a credential is sent."
        );
        assert_eq!(
            problem.detail(),
            Some("the URL is plain http to a host it may not be sent to")
        );
    }

    #[test]
    fn links_that_are_not_read_say_why_and_who_corrects_them() {
        for (error, todo, detail) in [
            (
                LinkError::TooLong,
                "Ask the service for less at once, or report it to whoever runs the service.",
                "its links are longer than are read",
            ),
            (
                LinkError::TooMany,
                "Ask the service for less at once, or report it to whoever runs the service.",
                "it has more links, or parameters on a link, than are read",
            ),
            (
                LinkError::Malformed,
                "Report it to whoever runs the service: the field is not written as its RFC says.",
                "its links are not written as RFC 8288 says",
            ),
        ] {
            let problem = error.explain(NO_ANSWER);
            assert_eq!(problem.code(), NO_ANSWER);
            assert_eq!(
                problem.what(),
                "The links of the response could not be read."
            );
            assert_eq!(
                problem.means(),
                "Nothing of the field is used, as if the response did not have it."
            );
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(detail));
        }
    }

    #[test]
    fn a_next_page_elsewhere_names_its_origin_and_links_unread_say_why() {
        let elsewhere = NextPageError::Elsewhere(Some("https://other.example".to_owned()));
        let problem = elsewhere.explain(NO_ANSWER);
        assert_eq!(problem.code(), NO_ANSWER);
        assert_eq!(
            problem.what(),
            "The next page of a listing is at another origin than the page that names it."
        );
        assert_eq!(
            problem.means(),
            "The listing ends there: no request, and no credential it carries, goes to \
             that origin."
        );
        assert_eq!(
            problem.todo(),
            "Report it to whoever runs the service; where the origin is one you trust, \
             ask it for the page with the credential that is meant for it."
        );
        assert_eq!(
            problem.detail(),
            Some("the next page is at https://other.example, not at the page's origin")
        );
        let nowhere = NextPageError::Elsewhere(None).explain(NO_ANSWER);
        assert_eq!(nowhere.what(), problem.what());
        assert_eq!(
            nowhere.detail(),
            Some("the next page is at no origin that is the page's")
        );
        let unread = NextPageError::Links(LinkError::Malformed).explain(NO_ANSWER);
        assert_eq!(unread, LinkError::Malformed.explain(NO_ANSWER));
    }

    #[test]
    fn a_host_name_that_is_not_one_says_what_is_wrong_and_where() {
        let refused = crate::HostName::new("api..example").unwrap_err();
        let problem = refused.explain(NO_ANSWER);
        assert_eq!(problem.code(), NO_ANSWER);
        assert_eq!(problem.what(), "A host name could not be read.");
        assert_eq!(
            problem.means(),
            "Nothing is reached by it, and nothing it names is allowed."
        );
        assert_eq!(
            problem.todo(),
            "Write it as labels of ASCII letters, digits and hyphens parted by dots, \
             a name in another script in its ASCII form (`xn--`)."
        );
        assert_eq!(
            problem.detail(),
            Some("the host name has an empty label, at byte 4")
        );
    }
}
