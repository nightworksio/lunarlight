//! An address, a message or a dialogue that was refused, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Kind::Empty
            | Kind::Control
            | Kind::Unaddressed
            | Kind::BadLocal
            | Kind::BadDomain
            | Kind::TooLong
            | Kind::BadName
            | Kind::BadMessageId
            | Kind::NoRecipient
            | Kind::TooManyRecipients
            | Kind::RepeatedRecipient
            | Kind::BadFieldName
            | Kind::ReservedField
            | Kind::BadFilename
            | Kind::BadMediaType
            | Kind::TooManyAttachments
            | Kind::BadContentId
            | Kind::RepeatedContentId
            | Kind::InlineWithoutHtml
            | Kind::BareLineEnd
            | Kind::LineTooLong
            | Kind::BadHello
            | Kind::BadCredentials => (
                messages::explained_unwritten_what(),
                messages::explained_unsent(),
                messages::explained_unwritten_todo(),
            ),
            Kind::TooLarge => (
                messages::explained_too_large_what(),
                messages::explained_undelivered(),
                messages::explained_too_large_todo(),
            ),
            Kind::Transient => (
                messages::explained_transient_what(),
                messages::explained_undelivered(),
                messages::explained_transient_todo(),
            ),
            Kind::Refused => (
                messages::explained_refused_what(),
                messages::explained_undelivered(),
                messages::explained_refused_todo(),
            ),
            Kind::NoStartTls | Kind::Injected | Kind::Cleartext => (
                messages::explained_unsecured_what(),
                messages::explained_undelivered(),
                messages::explained_unsecured_todo(),
            ),
            Kind::Unanswered if self.perhaps_delivered() => (
                messages::explained_perhaps_what(),
                messages::explained_perhaps_means(),
                messages::explained_perhaps_todo(),
            ),
            Kind::Unanswered => (
                messages::explained_unanswered_what(),
                messages::explained_undelivered(),
                messages::explained_unanswered_todo(),
            ),
            Kind::NoMechanism | Kind::NoSmtpUtf8 => (
                messages::explained_unoffered_what(),
                messages::explained_undelivered(),
                messages::explained_unoffered_todo(),
            ),
            _ => (
                messages::explained_undialogued_what(),
                messages::explained_undelivered(),
                messages::explained_undialogued_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(feature = "vendors")]
impl Explain for crate::vendors::Error {
    fn explain(&self, code: Code) -> Problem {
        use crate::vendors::Kind as Vendor;
        // Whether the provider answered: a refusal it answered is told by
        // what it said, and one that was never sent by why.
        let (what, means, todo) = match (self.reason(), self.status().is_some()) {
            // A credential is refused as every component refuses one.
            (Vendor::BadCredentials, _) => lunarlight_http::Credential::explained(),
            // A message sent before, whose field was asked for, went out
            // whatever the answer, so none of what follows, which is said
            // of a message to send, holds.
            (Vendor::Unsupported, _) if self.read_back() => (
                messages::explained_vendors_unsaid_what(),
                messages::explained_vendors_read_back(),
                messages::explained_vendors_unsaid_todo(),
            ),
            (Vendor::BadId, _) => (
                messages::explained_vendors_bad_id_what(),
                messages::explained_vendors_read_back(),
                messages::explained_vendors_bad_id_todo(),
            ),
            (Vendor::BadAnswer, _) => (
                messages::explained_vendors_bad_answer_what(),
                messages::explained_vendors_read_back(),
                messages::explained_vendors_bad_answer_todo(),
            ),
            _ if self.read_back() => (
                messages::explained_vendors_not_read_back_what(),
                messages::explained_vendors_read_back(),
                messages::explained_vendors_not_read_back_todo(),
            ),
            (Vendor::BadUrl | Vendor::BadDomain | Vendor::BadUser, _) => (
                messages::explained_vendors_unaddressed_what(),
                messages::explained_vendors_unasked(),
                messages::explained_vendors_unaddressed_todo(),
            ),
            (
                Vendor::AsciiOnly
                | Vendor::BlindUnwritten
                | Vendor::TooManyRecipients
                | Vendor::TooLarge
                | Vendor::InlineWithoutHtml
                | Vendor::BadTag
                | Vendor::BadThread
                | Vendor::HoldsBoundary
                | Vendor::Unsupported,
                false,
            ) => (
                messages::explained_vendors_beyond_what(),
                messages::explained_vendors_unasked(),
                messages::explained_vendors_beyond_todo(),
            ),
            (Vendor::TooLarge, _) => (
                messages::explained_vendors_too_large_what(),
                messages::explained_vendors_untaken(),
                messages::explained_vendors_too_large_todo(),
            ),
            (Vendor::RejectedRecipient, _) => (
                messages::explained_vendors_rejected_what(),
                messages::explained_vendors_untaken(),
                messages::explained_vendors_rejected_todo(),
            ),
            (Vendor::RateLimited | Vendor::ProviderDown | Vendor::Transient, _) => (
                messages::explained_vendors_later_what(),
                messages::explained_vendors_untaken(),
                messages::explained_vendors_later_todo(),
            ),
            (Vendor::Unanswered, _) if self.perhaps_taken() => (
                messages::explained_vendors_perhaps_what(),
                messages::explained_vendors_perhaps_means(),
                messages::explained_vendors_perhaps_todo(),
            ),
            (Vendor::Unanswered, _) => (
                messages::explained_vendors_unreached_what(),
                messages::explained_vendors_unasked(),
                messages::explained_vendors_unreached_todo(),
            ),
            (Vendor::AuthFailed, _) => (
                messages::explained_vendors_auth_failed_what(),
                messages::explained_vendors_untaken(),
                messages::explained_vendors_auth_failed_todo(),
            ),
            _ => (
                messages::explained_vendors_refused_what(),
                messages::explained_vendors_untaken(),
                messages::explained_vendors_refused_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Stage;

    const UNDELIVERED: &str = "The message reached no one.";
    const READ_BACK: &str =
        "The message was sent all the same; only the Message-ID it went out with is unknown.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        MAIL = "ACME-9" { status: 502, title: "Mail", docs: "Look at the mail server." }
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        for (kind, what) in [
            (Kind::BadLocal, "An address, a name"),
            (Kind::TooLarge, "The message is larger"),
            (Kind::Transient, "The mail server asked"),
            (Kind::Refused, "The mail server refused"),
            (Kind::Injected, "The connection to the mail server"),
            (Kind::NoSmtpUtf8, "The mail server does not offer"),
            (Kind::UnreadableReply, "The mail server answered what"),
        ] {
            let error = Error::at(kind, Stage::Mail).answered(550, Some("5.1.1"));
            let problem = error.explain(MAIL);
            assert_eq!(problem.code(), MAIL);
            assert!(problem.what().starts_with(what), "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn a_connection_that_failed_says_whether_the_message_may_have_arrived() {
        use lunarlight_http::UnansweredKind;
        use lunarlight_secret::SecretText;
        use lunarlight_socket::SocketError;

        let place = SecretText::plain("smtp.example.org:465");
        let silent = SocketError::new(UnansweredKind::TimedOut, &place, "no reply");
        let unsent = Error::unanswered_at(Some(Stage::Greeting), silent.clone(), false);
        let problem = unsent.explain(MAIL);
        assert!(
            problem
                .what()
                .starts_with("The mail server could not be reached")
        );
        assert_eq!(problem.means(), UNDELIVERED);
        assert_eq!(problem.detail(), Some(unsent.to_string().as_str()));
        let written = Error::unanswered_at(Some(Stage::Message), silent, true);
        let problem = written.explain(MAIL);
        assert!(
            problem
                .what()
                .starts_with("The mail server said nothing after")
        );
        assert_eq!(
            problem.means(),
            "The message may have reached its recipients."
        );
        assert!(problem.todo().starts_with("Check whether it arrived"));
    }

    #[cfg(feature = "vendors")]
    #[test]
    fn each_kind_of_a_provider_says_what_it_means_and_what_to_do() {
        use crate::vendors::{Error as Refusal, Kind as Vendor, Provider};
        use lunarlight_http::{HttpError, UnansweredKind};
        use lunarlight_secret::SecretText;

        let url = SecretText::plain("https://gmail.googleapis.com/send");
        let silent = |how| HttpError::new(how, &url, "nothing answered");
        let unsent = |kind| Refusal::new(kind, Provider::Postmark);
        let answered = |kind| unsent(kind).answered(422, Some("300"), None, None);
        for (error, what) in [
            (unsent(Vendor::BadUrl), "The provider's address"),
            (
                unsent(Vendor::BadCredentials),
                "A credential could not be carried",
            ),
            (unsent(Vendor::TooLarge), "The message, or what"),
            (unsent(Vendor::Unsupported), "The message, or what"),
            (answered(Vendor::TooLarge), "The provider answered that"),
            (
                answered(Vendor::RejectedRecipient),
                "The provider refused a recipient",
            ),
            (answered(Vendor::RateLimited), "The provider asks"),
            (answered(Vendor::AuthFailed), "The provider did not take"),
            (
                answered(Vendor::Refused),
                "The provider refused the request",
            ),
            (
                Refusal::unanswered_as(Provider::Gmail, silent(UnansweredKind::TimedOut)),
                "The provider took the request and gave no answer",
            ),
            (
                Refusal::unanswered_as(Provider::Gmail, silent(UnansweredKind::Unconnected)),
                "The provider could not be reached",
            ),
        ] {
            let problem = error.explain(MAIL);
            assert_eq!(problem.code(), MAIL);
            assert!(problem.what().starts_with(what), "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[cfg(feature = "vendors")]
    #[test]
    fn a_message_id_not_read_back_says_the_message_went_out_all_the_same() {
        use crate::vendors::{Error as Refusal, Kind as Vendor, Provider};

        let unsent = |kind| Refusal::new(kind, Provider::Resend).reading_back();
        let answered = |kind| {
            Refusal::new(kind, Provider::Resend)
                .answered(404, Some("not_found"), None, None)
                .reading_back()
        };
        for (error, what) in [
            (unsent(Vendor::Unsupported), "The provider does not say"),
            (unsent(Vendor::BadId), "The id of the message"),
            (answered(Vendor::BadAnswer), "The provider's answer names"),
            (answered(Vendor::Refused), "The provider did not say"),
            (answered(Vendor::AuthFailed), "The provider did not say"),
            (answered(Vendor::RateLimited), "The provider did not say"),
        ] {
            let problem = error.explain(MAIL);
            assert!(problem.what().starts_with(what), "{error:?}");
            assert_eq!(problem.means(), READ_BACK, "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
