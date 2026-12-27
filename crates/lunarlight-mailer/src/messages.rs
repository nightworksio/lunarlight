//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A mailer sends the application's mail. A message's id is a text by which a mail is known.
pub(crate) const fn kind_bad_domain() -> Message<'static> {
    Message::plain("mailer.kind.bad_domain", "the domain a message's id is written at is no host name")
}

/// A mailer sends the application's mail. An SMTP server is the server a mail is handed to.
pub(crate) const fn kind_bad_server() -> Message<'static> {
    Message::plain("mailer.kind.bad_server", "the SMTP server's host, its port or the name it is greeted with is none")
}

/// A mailer sends the application's mail. A provider is a service that sends mail.
pub(crate) const fn kind_no_provider() -> Message<'static> {
    Message::plain("mailer.kind.no_provider", "the mail is sent through no provider")
}

/// A mailer sends the application's mail.
pub(crate) const fn kind_unsigned() -> Message<'static> {
    Message::plain("mailer.kind.unsigned", "a request to Amazon SES is signed by its caller, which a mailer does not do")
}

/// A mailer sends the application's mail. A notice is a mail it sends on its own account, such as one with a link, and a wording what it says.
pub(crate) const fn kind_bad_callback() -> Message<'static> {
    Message::plain("mailer.kind.bad_callback", "the address a link is written at is not https, or http to this machine, or holds a login or a fragment")
}

/// A mailer sends the application's mail. A notice is a mail it sends on its own account, such as one with a link, and a wording what it says.
pub(crate) const fn kind_unmarked() -> Message<'static> {
    Message::plain("mailer.kind.unmarked", "a wording that carries a link has a part with no place for it")
}

/// A mailer sends the application's mail. A notice is a mail it sends on its own account, such as one with a link, and a wording what it says.
pub(crate) const fn kind_marked() -> Message<'static> {
    Message::plain("mailer.kind.marked", "a wording that carries no link has a part with a place for one")
}

/// A mailer sends the application's mail. A notice is a mail it sends on its own account, such as one with a link, and a wording what it says.
pub(crate) const fn kind_unworded() -> Message<'static> {
    Message::plain("mailer.kind.unworded", "a notice has no wording")
}

/// A mailer sends the application's mail.
pub(crate) const fn kind_bad_mail() -> Message<'static> {
    Message::plain("mailer.kind.bad_mail", "the mail is not one that is written")
}

/// A mailer sends the application's mail. A message's id is a text by which a mail is known.
pub(crate) const fn kind_unrandom() -> Message<'static> {
    Message::plain("mailer.kind.unrandom", "no random bytes could be drawn for the message's id")
}

/// A mailer sends the application's mail.
pub(crate) const fn kind_undelivered() -> Message<'static> {
    Message::plain("mailer.kind.undelivered", "the mail was not sent")
}

/// A mailer sends the application's mail. A notice is a mail it sends on its own account, such as one with a link, and a wording what it says. The notice is a word of the application's. The fault is a message of its own.
pub(crate) fn of_notice<'m>(fault: &'m dyn Says, notice: &'m str) -> Message<'m> {
    let english = format!("{fault} ({notice})");
    Message::new("mailer.of_notice", english)
        .public("fault", fault.said())
        .public("notice", notice)
}

/// A mailer sends the application's mail. The fault is a message of its own. The reason is one too.
pub(crate) fn because<'m>(fault: &'m dyn Says, reason: &'m dyn Says) -> Message<'m> {
    let english = format!("{fault}: {reason}");
    Message::new("mailer.because", english)
        .public("fault", fault.said())
        .public("reason", reason.said())
}

/// A mailer sends the application's mail. It adds why one more provider did not take the mail. The fault is a message of its own.
pub(crate) fn and_provider<'m>(fault: &'m dyn Says, refused: &'m dyn Says) -> Message<'m> {
    let english = format!("{fault}; {refused}");
    Message::new("mailer.and_provider", english)
        .public("fault", fault.said())
        .public("refused", refused.said())
}

/// A mailer sends the application's mail.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unset() -> Sentence<'static> {
    Sentence::plain("mailer.explained.unset", "The application sends no mail as it is set up.")
}

/// A mailer sends the application's mail.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsent() -> Sentence<'static> {
    Sentence::plain("mailer.explained.unsent", "The mail was not sent, and whoever it was for has not received it.")
}

/// A mailer sends the application's mail.
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_mail_what() -> Sentence<'static> {
    Sentence::plain("mailer.explained.bad_mail.what", "A mail is not one that can be written.")
}

/// A mailer sends the application's mail.
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_mail_todo() -> Sentence<'static> {
    Sentence::plain("mailer.explained.bad_mail.todo", "Send it to an address that is one, to fewer recipients, or with less in it.")
}

/// A mailer sends the application's mail. The host is the machine the application runs on.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unrandom_what() -> Sentence<'static> {
    Sentence::plain("mailer.explained.unrandom.what", "The host gave no random bytes for a message's id.")
}

/// A mailer sends the application's mail. The host is the machine the application runs on.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unrandom_todo() -> Sentence<'static> {
    Sentence::plain("mailer.explained.unrandom.todo", "Try again later; mend the host's source of random bytes if it lasts.")
}

/// A mailer sends the application's mail.
#[cfg(feature = "problem")]
pub(crate) const fn explained_transient_what() -> Sentence<'static> {
    Sentence::plain("mailer.explained.transient.what", "The mail service did not take a mail, and may take it later.")
}

/// A mailer sends the application's mail.
#[cfg(feature = "problem")]
pub(crate) const fn explained_transient_todo() -> Sentence<'static> {
    Sentence::plain("mailer.explained.transient.todo", "Send it again later.")
}

/// A mailer sends the application's mail.
#[cfg(feature = "problem")]
pub(crate) const fn explained_undelivered_what() -> Sentence<'static> {
    Sentence::plain("mailer.explained.undelivered.what", "The mail service refused a mail.")
}

/// A mailer sends the application's mail. A credential is what the application proves itself by.
#[cfg(feature = "problem")]
pub(crate) const fn explained_undelivered_todo() -> Sentence<'static> {
    Sentence::plain("mailer.explained.undelivered.todo", "Mend what the detail names: the credential, the sender or the recipient.")
}

/// A mailer sends the application's mail.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unset_up_what() -> Sentence<'static> {
    Sentence::plain("mailer.explained.unset_up.what", "The application's mail is not set up as it is to be.")
}

/// A mailer sends the application's mail.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unset_up_todo() -> Sentence<'static> {
    Sentence::plain("mailer.explained.unset_up.todo", "Mend what the detail names where the mailer is built.")
}

/// It ends a message that says a setting "is not" this.
pub(crate) const fn expects_mailbox() -> Message<'static> {
    Message::plain("mailer.expects.mailbox", "one address, with or without a name, such as Notes <hello@notes.example>")
}

/// It ends a message that says a setting "is not" this.
pub(crate) const fn expects_host() -> Message<'static> {
    Message::plain("mailer.expects.host", "a host name, such as notes.example")
}

/// It ends a message that says a setting "is not" this.
pub(crate) const fn expects_port() -> Message<'static> {
    Message::plain("mailer.expects.port", "a port, from 1 to 65535")
}

/// It ends a message that says a setting "is not" this. The words before the comma are what is written.
pub(crate) const fn expects_through_smtp() -> Message<'static> {
    Message::plain("mailer.expects.through.smtp", "smtp, the one way this program sends mail")
}

/// It ends a message that says a setting "is not" this. The words before the comma are what is written.
pub(crate) const fn expects_through_services() -> Message<'static> {
    Message::plain("mailer.expects.through.services", "postmark, resend or mailgun, the ways this program sends mail")
}

/// It ends a message that says a setting "is not" this. The words before the comma are what is written.
pub(crate) const fn expects_through_any() -> Message<'static> {
    Message::plain("mailer.expects.through.any", "smtp, postmark, resend or mailgun, the ways this program sends mail")
}

/// It ends a message that says a setting "is not" this. The three words are what is written.
pub(crate) const fn expects_security() -> Message<'static> {
    Message::plain("mailer.expects.security", "tls, starttls or none")
}

/// It ends a message that says a setting "is not" this. The two words are what is written.
pub(crate) const fn expects_secured() -> Message<'static> {
    Message::plain("mailer.expects.secured", "tls or starttls, and a password is sent over no other")
}

/// It ends a message that says a setting "is not" this. NUL is a character that no text holds.
pub(crate) const fn expects_nul_free() -> Message<'static> {
    Message::plain("mailer.expects.nul_free", "text without a NUL")
}

/// It ends a message that says a setting "is not" this. The provider is a service that sends mail.
pub(crate) const fn expects_key() -> Message<'static> {
    Message::plain("mailer.expects.key", "a key as the provider writes one, with no space or line end")
}

/// It ends a message that says a setting "is not" this.
pub(crate) const fn expects_base() -> Message<'static> {
    Message::plain("mailer.expects.base", "an https address, such as https://api.eu.mailgun.net")
}
