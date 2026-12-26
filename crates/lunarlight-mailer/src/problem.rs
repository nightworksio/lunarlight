//! A mailer's errors, explained.
//!
//! An error's own sentence is its problem's detail, which is kept for the
//! log and left out of the document a client is answered with, as every
//! problem's detail is.

use lunarlight_problem::{Code, Explain, Problem};

use crate::error::{MailError, MailErrorKind};
use crate::settings::SettingsError;

/// What it means that the application is not set up as it is to be: it
/// sends no mail until it is mended.
const UNSET: &str = "The application sends no mail as it is set up.";

/// What it means that a mail was not sent.
const UNSENT: &str = "The mail was not sent, and whoever it was for has not received it.";

/// An error by what is to be done about it: the application's setup
/// mended, the mail itself, or the same mail sent again.
impl Explain for MailError {
    fn explain(&self, code: Code) -> Problem {
        let said = match self.reason() {
            MailErrorKind::BadMail => [
                "A mail is not one that can be written.",
                UNSENT,
                "Send it to an address that is one, to fewer recipients, or with less in it.",
            ],
            MailErrorKind::Unrandom => [
                "The host gave no random bytes for a message's id.",
                UNSENT,
                "Try again later; mend the host's source of random bytes if it lasts.",
            ],
            MailErrorKind::Undelivered if self.transient() => [
                "The mail service did not take a mail, and may take it later.",
                UNSENT,
                "Send it again later.",
            ],
            MailErrorKind::Undelivered => [
                "The mail service refused a mail.",
                UNSENT,
                "Mend what the detail names: the credential, the sender or the recipient.",
            ],
            _ => [
                "The application's mail is not set up as it is to be.",
                UNSET,
                "Mend what the detail names where the mailer is built.",
            ],
        };
        Problem::of(code, said, self)
    }
}

/// An environment that describes no mailer: each variable to put right is
/// in the detail, by its name.
impl Explain for SettingsError {
    fn explain(&self, code: Code) -> Problem {
        let said = [
            "The program's environment describes no mailer.",
            UNSET,
            "Set each variable the detail names to what it has to be.",
        ];
        Problem::of(code, said, self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Ways;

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
    fn an_environment_that_describes_no_mailer_names_each_variable() {
        use lunarlight_testkit::{FakeClock, FakeRandom, ScriptedHttp};

        let ways = Ways::api(ScriptedHttp::default());
        let refused = ways.mailer(|_| None, FakeClock::default(), FakeRandom::seeded(1));
        let problem = refused.err().unwrap().explain(FAILED);
        assert_eq!(
            problem.detail(),
            Some("2 settings cannot be used: MAIL_THROUGH is missing; MAIL_FROM is missing")
        );
        assert_eq!(problem.means(), UNSET);
        assert_ne!(problem.what(), "");
        assert_ne!(problem.todo(), "");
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
