//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::Message;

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
