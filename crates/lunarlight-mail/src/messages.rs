//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// It is said of an e-mail address, written as `local@domain` or with a name before it.
pub(crate) const fn kind_empty() -> Message<'static> {
    Message::plain("mail.kind.empty", "it is empty")
}

/// It is said of an e-mail address, written as `local@domain` or with a name before it.
pub(crate) const fn kind_control() -> Message<'static> {
    Message::plain("mail.kind.control", "it holds a control character, such as a line break")
}

/// It is said of an e-mail address, written as `local@domain` or with a name before it.
pub(crate) const fn kind_unaddressed() -> Message<'static> {
    Message::plain("mail.kind.unaddressed", "it is no address: write it as local@domain or as Name <local@domain>")
}

/// It is said of an e-mail address, written as `local@domain` or with a name before it. The local part is what stands before the `@`.
pub(crate) fn kind_bad_local(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("its local part is not letters, digits and !#$%&'*+-/=?^_`{{|}}~ in runs joined by single dots, at most {most} bytes");
    Message::new("mail.kind.bad_local", english)
        .public("most", most)
}

/// It is said of an e-mail address, written as `local@domain` or with a name before it. The domain is what stands after the `@`, and a label a part of it between two dots.
pub(crate) fn kind_bad_domain(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("its domain is not labels of ASCII letters, digits and hyphens joined by single dots, each at most {most} bytes and starting and ending with a letter or digit, the last no number; write an international domain in its xn-- form and an address in brackets");
    Message::new("mail.kind.bad_domain", english)
        .public("most", most)
}

/// It is said of an e-mail address, written as `local@domain` or with a name before it.
pub(crate) fn kind_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("it is longer than the {most} bytes an address holds");
    Message::new("mail.kind.too_long", english)
        .public("most", most)
}

/// It is said of an e-mail address, written as `local@domain` or with a name before it.
pub(crate) fn kind_bad_name(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("its display name is longer than {most} bytes, or holds a control character, a line separator, a quote, a backslash, < or >");
    Message::new("mail.kind.bad_name", english)
        .public("most", most)
}

/// It is said of a mail that is to be sent. A message id is a text by which a mail is known.
pub(crate) const fn kind_bad_message_id() -> Message<'static> {
    Message::plain("mail.kind.bad_message_id", "the message id is not a dot-atom, @ and a domain")
}

/// It is said of a mail that is to be sent.
pub(crate) const fn kind_no_recipient() -> Message<'static> {
    Message::plain("mail.kind.no_recipient", "the message names no recipient")
}

/// It is said of a mail that is to be sent.
pub(crate) fn kind_too_many_recipients(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the message names more than the {most} recipients every mail server takes in one message");
    Message::new("mail.kind.too_many_recipients", english)
        .public("most", most)
}

/// It is said of a mail that is to be sent.
pub(crate) const fn kind_repeated_recipient() -> Message<'static> {
    Message::plain("mail.kind.repeated_recipient", "the message names one address twice")
}

/// It is said of a mail that is to be sent. A header field is a line at the head of a mail.
pub(crate) const fn kind_bad_field_name() -> Message<'static> {
    Message::plain("mail.kind.bad_field_name", "the header field's name is not printable ASCII without a colon, of a length a line holds")
}

/// It is said of a mail that is to be sent. A header field is a line at the head of a mail.
pub(crate) const fn kind_reserved_field() -> Message<'static> {
    Message::plain("mail.kind.reserved_field", "the header field is one the message writes itself from its own parts")
}

/// It is said of a file that goes with a mail.
pub(crate) fn kind_bad_filename(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the attachment's name is empty, . or .., longer than {most} bytes, or holds a control character, a line separator, a quote, a slash, a backslash or a character that hides or reorders text");
    Message::new("mail.kind.bad_filename", english)
        .public("most", most)
}

/// It is said of a file that goes with a mail. A media type says what a file is, such as `image/png`.
pub(crate) fn kind_bad_media_type(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the attachment's media type is not a type and a subtype of letters, digits and !#$&-^_.+ of at most {most} bytes, or is a multipart or message type");
    Message::new("mail.kind.bad_media_type", english)
        .public("most", most)
}

/// It is said of a file that goes with a mail.
pub(crate) fn kind_too_many_attachments(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the message carries more than the {most} attachments it may");
    Message::new("mail.kind.too_many_attachments", english)
        .public("most", most)
}

/// An inline part is a picture or another file that the text of a mail shows by its content id.
pub(crate) fn kind_bad_content_id(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the inline part's content id is not a dot-atom, @ and a domain of at most {most} bytes");
    Message::new("mail.kind.bad_content_id", english)
        .public("most", most)
}

/// An inline part is a picture or another file that the text of a mail shows by its content id.
pub(crate) const fn kind_repeated_content_id() -> Message<'static> {
    Message::plain("mail.kind.repeated_content_id", "the message carries two inline parts of one content id")
}

/// An inline part is a picture or another file that the text of a mail shows by its content id.
pub(crate) const fn kind_inline_without_html() -> Message<'static> {
    Message::plain("mail.kind.inline_without_html", "the message carries an inline part and no HTML to show it")
}

/// It is said of a mail that is to be sent.
pub(crate) const fn kind_too_large() -> Message<'static> {
    Message::plain("mail.kind.too_large", "the message is larger than it may be")
}

/// It is said of a mail that is to be sent. CRLF is the pair of characters that ends a line.
pub(crate) const fn kind_bare_line_end() -> Message<'static> {
    Message::plain("mail.kind.bare_line_end", "the message holds a carriage return or a line feed outside a CRLF pair")
}

/// It is said of a mail that is to be sent.
pub(crate) const fn kind_line_too_long() -> Message<'static> {
    Message::plain("mail.kind.line_too_long", "the message holds a line longer than the 998 bytes a line holds")
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other.
pub(crate) const fn kind_unreadable_reply() -> Message<'static> {
    Message::plain("mail.kind.unreadable_reply", "the SMTP server answered with something that is no SMTP reply")
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other.
pub(crate) const fn kind_reply_too_long() -> Message<'static> {
    Message::plain("mail.kind.reply_too_long", "the SMTP server answered with a reply longer than is read")
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The client is what sends the mail.
pub(crate) const fn kind_bad_hello() -> Message<'static> {
    Message::plain("mail.kind.bad_hello", "the name the client greets with is neither a host name nor an address literal")
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The mechanism is the way the client signs in.
pub(crate) const fn kind_bad_credentials() -> Message<'static> {
    Message::plain("mail.kind.bad_credentials", "the user name or the password holds a character its mechanism cannot carry")
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other.
pub(crate) const fn kind_refused() -> Message<'static> {
    Message::plain("mail.kind.refused", "the SMTP server refused")
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other.
pub(crate) const fn kind_transient() -> Message<'static> {
    Message::plain("mail.kind.transient", "the SMTP server asked to be tried again later")
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. STARTTLS and TLS secure the connection.
pub(crate) const fn kind_no_starttls() -> Message<'static> {
    Message::plain("mail.kind.no_starttls", "the SMTP server does not offer STARTTLS, which the dialogue requires; someone between may have removed it, or the server takes TLS on another port")
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. STARTTLS and TLS secure the connection.
pub(crate) const fn kind_injected() -> Message<'static> {
    Message::plain("mail.kind.injected", "the SMTP server sent more after its answer to STARTTLS, before TLS began, which someone between may have added")
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other.
pub(crate) const fn kind_out_of_turn() -> Message<'static> {
    Message::plain("mail.kind.out_of_turn", "the SMTP server sent a reply nothing asked for")
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The mechanism is the way the client signs in.
pub(crate) const fn kind_no_mechanism() -> Message<'static> {
    Message::plain("mail.kind.no_mechanism", "the SMTP server does not offer the mechanism the dialogue signs in by")
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. A credential is what the client signs in with.
pub(crate) const fn kind_cleartext() -> Message<'static> {
    Message::plain("mail.kind.cleartext", "the connection is not secured, and a credential is not sent over it")
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. SMTPUTF8 is what a server calls it to take such an address.
pub(crate) const fn kind_no_smtputf8() -> Message<'static> {
    Message::plain("mail.kind.no_smtputf8", "the SMTP server does not offer SMTPUTF8, which an address beyond ASCII needs (RFC 6531)")
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other.
pub(crate) const fn kind_unasked() -> Message<'static> {
    Message::plain("mail.kind.unasked", "the dialogue was handed what it did not ask for")
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other.
pub(crate) const fn kind_unanswered() -> Message<'static> {
    Message::plain("mail.kind.unanswered", "the connection to the SMTP server could not be made or broke off, or the server said nothing in time")
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own.
pub(crate) fn during_greeting(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault} in its greeting");
    Message::new("mail.during.greeting", english)
        .public("fault", fault.said())
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own.
pub(crate) fn during_hello(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault} in its answer to EHLO");
    Message::new("mail.during.hello", english)
        .public("fault", fault.said())
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own.
pub(crate) fn during_starttls(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault} in its answer to STARTTLS");
    Message::new("mail.during.starttls", english)
        .public("fault", fault.said())
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own.
pub(crate) fn during_auth(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault} in its answer to AUTH");
    Message::new("mail.during.auth", english)
        .public("fault", fault.said())
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own.
pub(crate) fn during_mail(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault} in its answer to MAIL FROM");
    Message::new("mail.during.mail", english)
        .public("fault", fault.said())
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own.
pub(crate) fn during_recipient(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault} in its answer to RCPT TO");
    Message::new("mail.during.recipient", english)
        .public("fault", fault.said())
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own.
pub(crate) fn during_data(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault} in its answer to DATA");
    Message::new("mail.during.data", english)
        .public("fault", fault.said())
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own.
pub(crate) fn during_content(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault} in its answer to the message");
    Message::new("mail.during.content", english)
        .public("fault", fault.said())
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own.
pub(crate) fn waiting_greeting(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault}, waiting for its greeting");
    Message::new("mail.waiting.greeting", english)
        .public("fault", fault.said())
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own.
pub(crate) fn waiting_hello(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault}, waiting for its answer to EHLO");
    Message::new("mail.waiting.hello", english)
        .public("fault", fault.said())
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own.
pub(crate) fn waiting_starttls(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault}, waiting for its answer to STARTTLS, or TLS");
    Message::new("mail.waiting.starttls", english)
        .public("fault", fault.said())
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own.
pub(crate) fn waiting_auth(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault}, waiting for its answer to AUTH");
    Message::new("mail.waiting.auth", english)
        .public("fault", fault.said())
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own.
pub(crate) fn waiting_mail(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault}, waiting for its answer to MAIL FROM");
    Message::new("mail.waiting.mail", english)
        .public("fault", fault.said())
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own.
pub(crate) fn waiting_recipient(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault}, waiting for its answer to RCPT TO");
    Message::new("mail.waiting.recipient", english)
        .public("fault", fault.said())
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own.
pub(crate) fn waiting_data(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault}, waiting for its answer to DATA");
    Message::new("mail.waiting.data", english)
        .public("fault", fault.said())
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The words in capitals are what is sent and stay as they are. The fault is a message of its own.
pub(crate) fn waiting_content(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault}, waiting for the message to be written, or its answer to it");
    Message::new("mail.waiting.content", english)
        .public("fault", fault.said())
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other. The recipient is a place in the list of those the mail is for, counted from 0. The fault is a message of its own.
pub(crate) fn more_recipient(fault: &dyn Says, at: impl Into<Whole>) -> Message<'_> {
    let at: Whole = at.into();
    let english = format!("{fault}, for the envelope's recipient {at} counted from 0, so the message went to no one");
    Message::new("mail.more.recipient", english)
        .public("fault", fault.said())
        .public("at", at)
}

/// The code is a number a server answered with. The fault is a message of its own.
pub(crate) fn more_code(fault: &dyn Says, code: impl Into<Whole>) -> Message<'_> {
    let code: Whole = code.into();
    let english = format!("{fault} ({code})");
    Message::new("mail.more.code", english)
        .public("fault", fault.said())
        .public("code", code)
}

/// The codes are what a server answered with. The fault is a message of its own.
pub(crate) fn more_codes<'m>(fault: &'m dyn Says, code: impl Into<Whole>, enhanced: &'m str) -> Message<'m> {
    let code: Whole = code.into();
    let english = format!("{fault} ({code} {enhanced})");
    Message::new("mail.more.codes", english)
        .public("fault", fault.said())
        .public("code", code)
        .public("enhanced", enhanced)
}

/// It is said of a mail that is to be sent. The fault is a message of its own.
pub(crate) fn more_sizes(fault: &dyn Says, bytes: impl Into<Whole>, most: impl Into<Whole>) -> Message<'_> {
    let bytes: Whole = bytes.into();
    let most: Whole = most.into();
    let english = format!("{fault}: it is {bytes} bytes, and may be {most}");
    Message::new("mail.more.sizes", english)
        .public("fault", fault.said())
        .public("bytes", bytes)
        .public("most", most)
}

/// It is said of a mail that is to be sent. The fault is a message of its own.
pub(crate) fn more_written(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault}, after the whole message was written, so it may have been delivered");
    Message::new("mail.more.written", english)
        .public("fault", fault.said())
}

/// The fault is a message of its own. The connection is one too, and says how it failed.
pub(crate) fn more_connection<'m>(fault: &'m dyn Says, connection: &'m dyn Says) -> Message<'m> {
    let english = format!("{fault}: {connection}");
    Message::new("mail.more.connection", english)
        .public("fault", fault.said())
        .public("connection", connection.said())
}

/// The provider is a service that sends mail. The fault is a message of its own.
#[cfg(feature = "vendors")]
pub(crate) fn vendors_of<'m>(provider: &'m str, fault: &'m dyn Says) -> Message<'m> {
    let english = format!("{provider}: {fault}");
    Message::new("mail.vendors.of", english)
        .public("provider", provider)
        .public("fault", fault.said())
}

/// The provider is a service that sends mail. The fault is a message of its own. The code is the provider's own word for the refusal.
#[cfg(feature = "vendors")]
pub(crate) fn vendors_answered<'m>(fault: &'m dyn Says, status: impl Into<Whole>, code: &'m str) -> Message<'m> {
    let status: Whole = status.into();
    let english = format!("{fault} ({status} {code})");
    Message::new("mail.vendors.answered", english)
        .public("fault", fault.said())
        .public("status", status)
        .private("code", code)
}

/// The provider is a service that sends mail. The fault is a message of its own. How is a word such as `timed_out`.
#[cfg(feature = "vendors")]
pub(crate) fn vendors_unanswered<'m>(fault: &'m dyn Says, how: &'m str) -> Message<'m> {
    let english = format!("{fault} ({how})");
    Message::new("mail.vendors.unanswered", english)
        .public("fault", fault.said())
        .public("how", how)
}

/// The provider is a service that sends mail. The fault is a message of its own. The wait is a number of seconds.
#[cfg(feature = "vendors")]
pub(crate) fn vendors_wait<'m>(fault: &'m dyn Says, wait: &'m str) -> Message<'m> {
    let english = format!("{fault}, and asked to wait {wait} s");
    Message::new("mail.vendors.wait", english)
        .public("fault", fault.said())
        .public("wait", wait)
}

/// The provider is a service that sends mail. The fault is a message of its own.
#[cfg(feature = "vendors")]
pub(crate) fn vendors_recipients(fault: &dyn Says, count: impl Into<Whole>, most: impl Into<Whole>) -> Message<'_> {
    let count: Whole = count.into();
    let most: Whole = most.into();
    let english = format!("{fault}: it is {count} recipients, and may be {most}");
    Message::new("mail.vendors.recipients", english)
        .public("fault", fault.said())
        .public("count", count)
        .public("most", most)
}

/// The provider is a service that sends mail.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_bad_url() -> Message<'static> {
    Message::plain("mail.vendors.kind.bad_url", "the base URL is not https, or plain http to this machine")
}

/// The provider is a service that sends mail.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_bad_domain() -> Message<'static> {
    Message::plain("mail.vendors.kind.bad_domain", "the sending domain is not labels of ASCII letters, digits and hyphens joined by single dots")
}

/// The provider is a service that sends mail.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_bad_user() -> Message<'static> {
    Message::plain("mail.vendors.kind.bad_user", "the sending user is empty, . or ..")
}

/// The provider is a service that sends mail.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_ascii_only() -> Message<'static> {
    Message::plain("mail.vendors.kind.ascii_only", "the provider takes addresses of ASCII alone")
}

/// The provider is a service that sends mail. A blind copy goes to somebody the others do not see. `Bcc` is the field that names them.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_blind_unwritten() -> Message<'static> {
    Message::plain("mail.vendors.kind.blind_unwritten", "the provider reads the recipients from the message's fields alone, and the message has blind copies and no Bcc field: write it with its Bcc field, or send each blind copy a message of its own")
}

/// The provider is a service that sends mail.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_too_many_recipients() -> Message<'static> {
    Message::plain("mail.vendors.kind.too_many_recipients", "the message names more recipients than the provider takes")
}

/// The provider is a service that sends mail.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_too_large() -> Message<'static> {
    Message::plain("mail.vendors.kind.too_large", "the message is larger than the provider takes")
}

/// The provider is a service that sends mail. A tag and a metadata entry are texts that go with a mail for whoever sends it.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_bad_tag() -> Message<'static> {
    Message::plain("mail.vendors.kind.bad_tag", "a tag or a metadata entry holds characters the provider does not take, is longer than it takes or names a key twice, or there are more of them than it takes")
}

/// The provider is a service that sends mail. A thread is a row of mails that answer each other.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_bad_thread() -> Message<'static> {
    Message::plain("mail.vendors.kind.bad_thread", "the thread is not an id the provider gives")
}

/// The provider is a service that sends mail.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_bad_id() -> Message<'static> {
    Message::plain("mail.vendors.kind.bad_id", "the message's id is not one the provider gives")
}

/// The provider is a service that sends mail. The boundary is a line that parts a form.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_holds_boundary() -> Message<'static> {
    Message::plain("mail.vendors.kind.holds_boundary", "the message holds the boundary of the form it is sent in")
}

/// The provider is a service that sends mail.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_unsupported() -> Message<'static> {
    Message::plain("mail.vendors.kind.unsupported", "the provider takes nothing of what is asked")
}

/// The provider is a service that sends mail.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_rejected_recipient() -> Message<'static> {
    Message::plain("mail.vendors.kind.rejected_recipient", "the provider refused a recipient")
}

/// The provider is a service that sends mail.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_rate_limited() -> Message<'static> {
    Message::plain("mail.vendors.kind.rate_limited", "the provider refused for its rate limit or its quota")
}

/// The provider is a service that sends mail. A credential is what the application proves itself by.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_auth_failed() -> Message<'static> {
    Message::plain("mail.vendors.kind.auth_failed", "the provider did not take the credential, or it may not send")
}

/// The provider is a service that sends mail.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_provider_down() -> Message<'static> {
    Message::plain("mail.vendors.kind.provider_down", "the provider failed on its side")
}

/// The provider is a service that sends mail.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_transient() -> Message<'static> {
    Message::plain("mail.vendors.kind.transient", "the provider asked to be asked again later")
}

/// The provider is a service that sends mail.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_refused() -> Message<'static> {
    Message::plain("mail.vendors.kind.refused", "the provider refused the request")
}

/// The provider is a service that sends mail. The reference is the provider's own description.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_bad_answer() -> Message<'static> {
    Message::plain("mail.vendors.kind.bad_answer", "the provider answered with what its reference does not write")
}

/// The provider is a service that sends mail.
#[cfg(feature = "vendors")]
pub(crate) const fn vendors_kind_unanswered() -> Message<'static> {
    Message::plain("mail.vendors.kind.unanswered", "the request got no answer")
}

/// It is said of a mail that is to be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsent() -> Sentence<'static> {
    Sentence::plain("mail.explained.unsent", "Nothing was sent.")
}

/// It is said of a mail that is to be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_undelivered() -> Sentence<'static> {
    Sentence::plain("mail.explained.undelivered", "The message reached no one.")
}

/// It is said of a mail that is to be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwritten_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.unwritten.what", "An address, a name or a part of the message is not one that is written.")
}

/// It is said of an e-mail address, written as `local@domain` or with a name before it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwritten_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.unwritten.todo", "Write each address as local@domain or Name <local@domain>, and name each recipient once.")
}

/// It is said of a mail that is to be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_large_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.too_large.what", "The message is larger than it may be.")
}

/// It is said of a mail that is to be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_large_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.too_large.todo", "Send a smaller message, or raise the bound where it is the caller's own.")
}

/// It is said of a mail that is to be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_transient_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.transient.what", "The mail server asked to be tried again later.")
}

/// It is said of a mail that is to be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_transient_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.transient.todo", "Send the message again later.")
}

/// It is said of a mail that is to be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.refused.what", "The mail server refused the message or the sign-in.")
}

/// It is said of a mail that is to be sent. A credential is what the application signs in with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.refused.todo", "Check the credentials and every recipient's address, by the stage and the codes the error names.")
}

/// It is said of a mail that is to be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsecured_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.unsecured.what", "The connection to the mail server could not be secured.")
}

/// It is said of a mail that is to be sent. TLS secures a connection.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsecured_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.unsecured.todo", "Reach the server on its TLS port, or check what stands between this host and it.")
}

/// It is said of a mail that is to be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_perhaps_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.perhaps.what", "The mail server said nothing after the whole message was written.")
}

/// It is said of a mail that is to be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_perhaps_means() -> Sentence<'static> {
    Sentence::plain("mail.explained.perhaps.means", "The message may have reached its recipients.")
}

/// It is said of a mail that is to be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_perhaps_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.perhaps.todo", "Check whether it arrived before sending it again, so that no one receives it twice.")
}

/// It is said of a mail that is to be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.unanswered.what", "The mail server could not be reached, or stopped answering.")
}

/// It is said of a mail that is to be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.unanswered.todo", "Check that the host and port are a mail server's and reachable from here, then try again.")
}

/// It is said of a mail that is to be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unoffered_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.unoffered.what", "The mail server does not offer what the message needs.")
}

/// It is said of a mail that is to be sent. SMTPUTF8 is what a server calls it to take an address beyond ASCII.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unoffered_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.unoffered.todo", "Sign in by a mechanism the server offers, or send through a server that offers SMTPUTF8.")
}

/// An SMTP server is the server a mail is handed to, and the dialogue is what the two say to each other.
#[cfg(feature = "problem")]
pub(crate) const fn explained_undialogued_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.undialogued.what", "The mail server answered what is no SMTP dialogue.")
}

/// It is said of a mail that is to be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_undialogued_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.undialogued.todo", "Check that the host and port are a mail server's, then try again.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_unasked() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.unasked", "Nothing was sent to the provider.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_untaken() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.untaken", "The provider did not take the message, which reached no one.")
}

/// The provider is a service that sends mail. A Message-ID is a text by which a mail is known.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_read_back() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.read_back", "The message was sent all the same; only the Message-ID it went out with is unknown.")
}

/// The provider is a service that sends mail. A Message-ID is a text by which a mail is known.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_unsaid_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.unsaid.what", "The provider does not say which Message-ID it wrote into a message it sent.")
}

/// The provider is a service that sends mail. To thread a mail is to send it as an answer to one before.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_unsaid_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.unsaid.todo", "Thread the next message on the id this one was written with, or send through a provider that says it.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_bad_id_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.bad_id.what", "The id of the message is not one the provider gives.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_bad_id_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.bad_id.todo", "Ask with the id the provider's answer gave when it took the message.")
}

/// The provider is a service that sends mail. A Message-ID is a text by which a mail is known.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_bad_answer_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.bad_answer.what", "The provider's answer names no Message-ID that can be read.")
}

/// The provider is a service that sends mail. To thread a mail is to send it as an answer to one before.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_bad_answer_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.bad_answer.todo", "Thread the next message without it, or ask again later.")
}

/// The provider is a service that sends mail. A Message-ID is a text by which a mail is known.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_not_read_back_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.not_read_back.what", "The provider did not say which Message-ID it wrote into a message it sent.")
}

/// The provider is a service that sends mail. The key is the one the provider gave the application.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_not_read_back_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.not_read_back.todo", "Read the provider's code for the refusal: ask again once a wait it asked for has passed, and with a key that may read what was sent where it refused the key.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_unaddressed_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.unaddressed.what", "The provider's address, its sending domain or its sending user is not one a request is sent to.")
}

/// The provider is a service that sends mail. Mailgun, Graph and Gmail are such services.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_unaddressed_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.unaddressed.todo", "Name the provider by its HTTPS URL, Mailgun's domain by its host name, Graph's user by its id or its user principal name, and Gmail's by its address.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_beyond_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.beyond.what", "The message, or what is sent beside it, is not one the provider takes.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_beyond_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.beyond.todo", "Send it through a provider that takes it, or keep it within what this one takes, by the kind the error names.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_too_large_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.too_large.what", "The provider answered that the message is larger than it takes.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_too_large_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.too_large.todo", "Send a smaller message, with fewer or smaller attachments.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_rejected_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.rejected.what", "The provider refused a recipient of the message.")
}

/// The provider is a service that sends mail. It holds an address as inactive once mail to it came back.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_rejected_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.rejected.todo", "Check the recipients' addresses, and whether the provider holds one as inactive.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_later_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.later.what", "The provider asks to be asked again later.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_later_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.later.todo", "Send the message again once the wait it asked for has passed.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_perhaps_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.perhaps.what", "The provider took the request and gave no answer.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_perhaps_means() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.perhaps.means", "The message may have been taken, and may reach its recipients.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_perhaps_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.perhaps.todo", "Check whether it arrived before it is sent again, through this provider or another.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_unreached_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.unreached.what", "The provider could not be reached.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_unreached_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.unreached.todo", "Send it again once the provider can be reached, or through another provider.")
}

/// The provider is a service that sends mail. A credential is what the application proves itself by.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_auth_failed_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.auth_failed.what", "The provider did not take the credential, or it may not send.")
}

/// The provider is a service that sends mail. A credential is what the application proves itself by.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_auth_failed_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.auth_failed.todo", "Give a credential the provider issued, allowed to send from this address.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_refused_what() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.refused.what", "The provider refused the request.")
}

/// The provider is a service that sends mail.
#[cfg(all(feature = "problem", feature = "vendors"))]
pub(crate) const fn explained_vendors_refused_todo() -> Sentence<'static> {
    Sentence::plain("mail.explained.vendors.refused.todo", "Read the provider's code for the refusal, such as an unverified sender, and change the request.")
}
