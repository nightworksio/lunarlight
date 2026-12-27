//! A mailer's errors, explained.
//!
//! An error's own sentence is its problem's detail, which is kept for the
//! log and left out of the document a client is answered with, as every
//! problem's detail is.

use lunarlight_problem::{Code, Explain, Problem};

use crate::error::{MailError, MailErrorKind};
use crate::messages;

/// An error by what is to be done about it: the application's setup
/// mended, the mail itself, or the same mail sent again.
impl Explain for MailError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            MailErrorKind::BadMail => (
                messages::explained_bad_mail_what(),
                messages::explained_unsent(),
                messages::explained_bad_mail_todo(),
            ),
            MailErrorKind::Unrandom => (
                messages::explained_unrandom_what(),
                messages::explained_unsent(),
                messages::explained_unrandom_todo(),
            ),
            MailErrorKind::Undelivered if self.transient() => (
                messages::explained_transient_what(),
                messages::explained_unsent(),
                messages::explained_transient_todo(),
            ),
            MailErrorKind::Undelivered => (
                messages::explained_undelivered_what(),
                messages::explained_unsent(),
                messages::explained_undelivered_todo(),
            ),
            _ => (
                messages::explained_unset_up_what(),
                messages::explained_unset(),
                messages::explained_unset_up_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNSET: &str = "The application sends no mail as it is set up.";
    const UNSENT: &str = "The mail was not sent, and whoever it was for has not received it.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        FAILED = "ACME-1" { status: 500, title: "Failed", docs: "See the detail." }
    }

    #[test]
    fn each_error_explains_itself_with_its_own_sentence_as_the_detail() {
        let errors = [
            MailError::new(MailErrorKind::BadDomain),
            MailError::new(MailErrorKind::BadMail),
            MailError::new(MailErrorKind::Unrandom),
            MailError::undelivered(true),
            MailError::undelivered(false),
        ];
        for error in errors {
            let problem = error.explain(FAILED);
            assert_eq!(problem.code(), FAILED);
            assert_ne!(problem.what(), "");
            assert_ne!(problem.todo(), "");
            let detail = error.to_string();
            assert_eq!(problem.detail(), Some(detail.as_str()), "{}", error.kind());
        }
    }

    #[test]
    fn an_error_is_told_by_what_is_to_be_done_about_it() {
        let what = |error: MailError| error.explain(FAILED).what().to_owned();
        let means = |error: MailError| error.explain(FAILED).means().to_owned();
        assert_eq!(
            what(MailError::new(MailErrorKind::BadMail)),
            "A mail is not one that can be written."
        );
        assert_eq!(
            what(MailError::new(MailErrorKind::Unrandom)),
            "The host gave no random bytes for a message's id."
        );
        assert_eq!(
            what(MailError::undelivered(true)),
            "The mail service did not take a mail, and may take it later."
        );
        assert_eq!(
            what(MailError::undelivered(false)),
            "The mail service refused a mail."
        );
        for kind in [
            MailErrorKind::BadDomain,
            MailErrorKind::BadServer,
            MailErrorKind::NoProvider,
            MailErrorKind::Unsigned,
            MailErrorKind::BadCallback,
            MailErrorKind::Unmarked,
            MailErrorKind::Marked,
            MailErrorKind::Unworded,
        ] {
            let error = MailError::new(kind);
            assert_eq!(
                what(error.clone()),
                "The application's mail is not set up as it is to be."
            );
            assert_eq!(means(error), UNSET, "{}", kind.name());
        }
        assert_eq!(means(MailError::new(MailErrorKind::BadMail)), UNSENT);
        assert_eq!(means(MailError::undelivered(false)), UNSENT);
    }
}
