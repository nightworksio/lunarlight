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
}
