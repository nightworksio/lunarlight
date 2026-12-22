//! An address, a message or a dialogue that was refused, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that the caller's own input was refused: nothing was
/// sent.
const UNSENT: &str = "Nothing was sent.";

/// What it means that the server refused or could not be read: the message
/// reached no one.
const UNDELIVERED: &str = "The message reached no one.";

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
                "An address, a name or a part of the message is not one that is written.",
                UNSENT,
                "Write each address as local@domain or Name <local@domain>, and name each recipient once.",
            ),
            Kind::TooLarge => (
                "The message is larger than it may be.",
                UNDELIVERED,
                "Send a smaller message, or raise the bound where it is the caller's own.",
            ),
            Kind::Transient => (
                "The mail server asked to be tried again later.",
                UNDELIVERED,
                "Send the message again later.",
            ),
            Kind::Refused => (
                "The mail server refused the message or the sign-in.",
                UNDELIVERED,
                "Check the credentials and every recipient's address, by the stage and the codes the error names.",
            ),
            Kind::NoStartTls | Kind::Injected | Kind::Cleartext => (
                "The connection to the mail server could not be secured.",
                UNDELIVERED,
                "Reach the server on its TLS port, or check what stands between this host and it.",
            ),
            Kind::Unanswered if self.perhaps_delivered() => (
                "The mail server said nothing after the whole message was written.",
                "The message may have reached its recipients.",
                "Check whether it arrived before sending it again, so that no one receives it twice.",
            ),
            Kind::Unanswered => (
                "The mail server could not be reached, or stopped answering.",
                UNDELIVERED,
                "Check that the host and port are a mail server's and reachable from here, then try again.",
            ),
            Kind::NoMechanism | Kind::NoSmtpUtf8 => (
                "The mail server does not offer what the message needs.",
                UNDELIVERED,
                "Sign in by a mechanism the server offers, or send through a server that offers SMTPUTF8.",
            ),
            _ => (
                "The mail server answered what is no SMTP dialogue.",
                UNDELIVERED,
                "Check that the host and port are a mail server's, then try again.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

/// What it means that a provider's request was refused before it was
/// sent: the provider was asked nothing.
#[cfg(feature = "vendors")]
const UNASKED: &str = "Nothing was sent to the provider.";

/// What it means that the provider was asked and did not take the
/// message: it reached no one.
#[cfg(feature = "vendors")]
const UNTAKEN: &str = "The provider did not take the message, which reached no one.";

/// What it means that a message's `Message-ID` was not read: the message
/// went out as it was.
#[cfg(feature = "vendors")]
const READ_BACK: &str =
    "The message was sent all the same; only the Message-ID it went out with is unknown.";

#[cfg(feature = "vendors")]
impl Explain for crate::vendors::Error {
    fn explain(&self, code: Code) -> Problem {
        use crate::vendors::Kind as Vendor;
        // Whether the provider answered: a refusal it answered is told by
        // what it said, and one that was never sent by why.
        let (what, means, todo) = match (self.reason(), self.status().is_some()) {
            // A credential is refused as every component refuses one.
            (Vendor::BadCredentials, _) => lunarlight_http::Credential::EXPLAINED,
            // A message sent before, whose field was asked for, went out
            // whatever the answer, so none of what follows, which is said
            // of a message to send, holds.
            (Vendor::Unsupported, _) if self.read_back() => (
                "The provider does not say which Message-ID it wrote into a message it sent.",
                READ_BACK,
                "Thread the next message on the id this one was written with, or send through a provider that says it.",
            ),
            (Vendor::BadId, _) => (
                "The id of the message is not one the provider gives.",
                READ_BACK,
                "Ask with the id the provider's answer gave when it took the message.",
            ),
            (Vendor::BadAnswer, _) => (
                "The provider's answer names no Message-ID that can be read.",
                READ_BACK,
                "Thread the next message without it, or ask again later.",
            ),
            _ if self.read_back() => (
                "The provider did not say which Message-ID it wrote into a message it sent.",
                READ_BACK,
                "Read the provider's code for the refusal: ask again once a wait it asked for has passed, and with a key that may read what was sent where it refused the key.",
            ),
            (Vendor::BadUrl | Vendor::BadDomain | Vendor::BadUser, _) => (
                "The provider's address, its sending domain or its sending user is not one a request is sent to.",
                UNASKED,
                "Name the provider by its HTTPS URL, Mailgun's domain by its host name, Graph's user by its id or its user principal name, and Gmail's by its address.",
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
                "The message, or what is sent beside it, is not one the provider takes.",
                UNASKED,
                "Send it through a provider that takes it, or keep it within what this one takes, by the kind the error names.",
            ),
            (Vendor::TooLarge, _) => (
                "The provider answered that the message is larger than it takes.",
                UNTAKEN,
                "Send a smaller message, with fewer or smaller attachments.",
            ),
            (Vendor::RejectedRecipient, _) => (
                "The provider refused a recipient of the message.",
                UNTAKEN,
                "Check the recipients' addresses, and whether the provider holds one as inactive.",
            ),
            (Vendor::RateLimited | Vendor::ProviderDown | Vendor::Transient, _) => (
                "The provider asks to be asked again later.",
                UNTAKEN,
                "Send the message again once the wait it asked for has passed.",
            ),
            (Vendor::Unanswered, _) if self.perhaps_taken() => (
                "The provider took the request and gave no answer.",
                "The message may have been taken, and may reach its recipients.",
                "Check whether it arrived before it is sent again, through this provider or another.",
            ),
            (Vendor::Unanswered, _) => (
                "The provider could not be reached.",
                UNASKED,
                "Send it again once the provider can be reached, or through another provider.",
            ),
            (Vendor::AuthFailed, _) => (
                "The provider did not take the credential, or it may not send.",
                UNTAKEN,
                "Give a credential the provider issued, allowed to send from this address.",
            ),
            _ => (
                "The provider refused the request.",
                UNTAKEN,
                "Read the provider's code for the refusal, such as an unverified sender, and change the request.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Stage;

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
        use lunarlight_http::{HttpError, UnansweredKind};
        use lunarlight_secret::SecretText;

        let place = SecretText::plain("smtp.example.org:465");
        let silent = HttpError::new(UnansweredKind::TimedOut, &place, "no reply");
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
