//! Why an address, a message or an SMTP dialogue was refused.

use std::fmt;

use lunarlight_http::{HttpError, UnansweredKind};

use crate::address::{MOST_ADDRESS, MOST_LABEL, MOST_LOCAL, MOST_NAME};
use crate::attachment::{MOST_ATTACHMENTS, MOST_FILENAME, MOST_MEDIA_TYPE};
use crate::message::{MOST_MESSAGE_ID, MOST_RECIPIENTS};

/// What went wrong.
///
/// None of them holds what was refused. An address or a name may be
/// anything whoever typed it put there, and an SMTP server's words may
/// repeat a user name or worse, so an error says what kind of thing was
/// wrong, and the server's codes, the stage of the dialogue, the place of a
/// recipient or a length where that helps. No `AUTH` line is ever part of
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The text holds nothing.
    Empty,
    /// The text holds a control character, a line break among them.
    Control,
    /// The text has no `@`, or text around its angle brackets.
    Unaddressed,
    /// The local part is not a dot-atom of at most [`MOST_LOCAL`] bytes.
    BadLocal,
    /// The domain is not ASCII labels of letters, digits and hyphens.
    BadDomain,
    /// The address is longer than [`MOST_ADDRESS`] bytes.
    TooLong,
    /// The display name holds a character that is not written in one, or
    /// is longer than [`MOST_NAME`] bytes.
    BadName,
    /// A message id is not a dot-atom, `@` and a domain.
    BadMessageId,
    /// A message names no recipient.
    NoRecipient,
    /// A message names more than [`MOST_RECIPIENTS`] recipients.
    TooManyRecipients,
    /// A message names one address twice.
    RepeatedRecipient,
    /// A header field's name is not printable ASCII without a colon, or is
    /// longer than a field's name is written.
    BadFieldName,
    /// A header field is one the writer writes itself, from the message's
    /// own parts, so that it stands once.
    ReservedField,
    /// An attachment's name is not one a file is saved by, or is longer
    /// than [`MOST_FILENAME`] bytes.
    BadFilename,
    /// An attachment's media type is not a type and a subtype, is a
    /// composite one, or is longer than [`MOST_MEDIA_TYPE`] bytes.
    BadMediaType,
    /// A message carries more than [`MOST_ATTACHMENTS`] attachments.
    TooManyAttachments,
    /// An inline part's content id is not a dot-atom, `@` and a domain, or
    /// is longer than [`MOST_MESSAGE_ID`] bytes.
    BadContentId,
    /// A message carries two inline parts of one content id.
    RepeatedContentId,
    /// A message carries an inline part and no HTML to show it.
    InlineWithoutHtml,
    /// A message is longer than its bound, or than the SMTP server takes.
    TooLarge,
    /// A message holds a carriage return or a line feed that is not part of
    /// a CRLF pair, which a server may read as a line's end and a client
    /// does not (RFC 5321 §2.3.8).
    BareLineEnd,
    /// A message holds a line longer than RFC 5322 §2.1.1 allows.
    LineTooLong,
    /// The server answered with something that is no SMTP reply.
    UnreadableReply,
    /// The server answered with a reply longer than is read.
    ReplyTooLong,
    /// The name the client greets the server with is neither a host name
    /// nor an address literal.
    BadHello,
    /// A user name or a password cannot be carried by its mechanism.
    BadCredentials,
    /// The server refused what was asked, with a reply that is not
    /// transient.
    Refused,
    /// The server answered with a transient failure (a `4xx` reply): the
    /// same may pass later.
    Transient,
    /// The server does not offer STARTTLS, which the dialogue requires.
    NoStartTls,
    /// The server sent more after its answer to STARTTLS, before TLS began.
    Injected,
    /// The server sent a reply nothing asked for.
    OutOfTurn,
    /// The server does not offer the mechanism the dialogue signs in by.
    NoMechanism,
    /// The dialogue would send a credential over a connection that is not
    /// secured.
    Cleartext,
    /// The server does not offer SMTPUTF8, which an address beyond ASCII
    /// needs.
    NoSmtpUtf8,
    /// The dialogue was handed what it did not ask for: bytes while it
    /// waits for TLS, or after it ended, or a TLS it did not ask for.
    Unasked,
    /// The connection to the server could not be made, broke off, or the
    /// server said nothing within the wait for its reply, as
    /// [`Error::unanswered`] says. Only [`deliver`](crate::deliver), which
    /// carries a dialogue over a connection, fails so.
    Unanswered,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Control => "control",
            Self::Unaddressed => "unaddressed",
            Self::BadLocal => "bad_local",
            Self::BadDomain => "bad_domain",
            Self::TooLong => "too_long",
            Self::BadName => "bad_name",
            Self::BadMessageId => "bad_message_id",
            Self::NoRecipient => "no_recipient",
            Self::TooManyRecipients => "too_many_recipients",
            Self::RepeatedRecipient => "repeated_recipient",
            Self::BadFieldName => "bad_field_name",
            Self::ReservedField => "reserved_field",
            Self::BadFilename => "bad_filename",
            Self::BadMediaType => "bad_media_type",
            Self::TooManyAttachments => "too_many_attachments",
            Self::BadContentId => "bad_content_id",
            Self::RepeatedContentId => "repeated_content_id",
            Self::InlineWithoutHtml => "inline_without_html",
            Self::TooLarge => "too_large",
            Self::BareLineEnd => "bare_line_end",
            Self::LineTooLong => "line_too_long",
            Self::UnreadableReply => "unreadable_reply",
            Self::ReplyTooLong => "reply_too_long",
            Self::BadHello => "bad_hello",
            Self::BadCredentials => "bad_credentials",
            Self::Refused => "refused",
            Self::Transient => "transient",
            Self::NoStartTls => "no_starttls",
            Self::Injected => "injected",
            Self::OutOfTurn => "out_of_turn",
            Self::NoMechanism => "no_mechanism",
            Self::Cleartext => "cleartext",
            Self::NoSmtpUtf8 => "no_smtputf8",
            Self::Unasked => "unasked",
            Self::Unanswered => "unanswered",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("it is empty"),
            Self::Control => f.write_str("it holds a control character, such as a line break"),
            Self::Unaddressed => {
                f.write_str("it is no address: write it as local@domain or as Name <local@domain>")
            }
            Self::BadLocal => write!(
                f,
                "its local part is not letters, digits and !#$%&'*+-/=?^_`{{|}}~ in runs joined by \
                 single dots, at most {MOST_LOCAL} bytes"
            ),
            Self::BadDomain => write!(
                f,
                "its domain is not labels of ASCII letters, digits and hyphens joined by single \
                 dots, each at most {MOST_LABEL} bytes and starting and ending with a letter or \
                 digit, the last no number; write an international domain in its xn-- form and \
                 an address in brackets"
            ),
            Self::TooLong => write!(
                f,
                "it is longer than the {MOST_ADDRESS} bytes an address holds"
            ),
            Self::BadName => write!(
                f,
                "its display name is longer than {MOST_NAME} bytes, or holds a control \
                 character, a line separator, a quote, a backslash, < or >"
            ),
            Self::BadMessageId => f.write_str("the message id is not a dot-atom, @ and a domain"),
            Self::NoRecipient => f.write_str("the message names no recipient"),
            Self::TooManyRecipients => write!(
                f,
                "the message names more than the {MOST_RECIPIENTS} recipients every mail server \
                 takes in one message"
            ),
            Self::RepeatedRecipient => f.write_str("the message names one address twice"),
            Self::BadFieldName => f.write_str(
                "the header field's name is not printable ASCII without a colon, of a length a \
                 line holds",
            ),
            Self::ReservedField => {
                f.write_str("the header field is one the message writes itself from its own parts")
            }
            Self::BadFilename => write!(
                f,
                "the attachment's name is empty, . or .., longer than {MOST_FILENAME} bytes, or \
                 holds a control character, a line separator, a quote, a slash, a backslash or a \
                 character that hides or reorders text"
            ),
            Self::BadMediaType => write!(
                f,
                "the attachment's media type is not a type and a subtype of letters, digits and \
                 !#$&-^_.+ of at most {MOST_MEDIA_TYPE} bytes, or is a multipart or message type"
            ),
            Self::TooManyAttachments => write!(
                f,
                "the message carries more than the {MOST_ATTACHMENTS} attachments it may"
            ),
            Self::BadContentId => write!(
                f,
                "the inline part's content id is not a dot-atom, @ and a domain of at most \
                 {MOST_MESSAGE_ID} bytes"
            ),
            Self::RepeatedContentId => {
                f.write_str("the message carries two inline parts of one content id")
            }
            Self::InlineWithoutHtml => {
                f.write_str("the message carries an inline part and no HTML to show it")
            }
            Self::TooLarge => f.write_str("the message is larger than it may be"),
            Self::BareLineEnd => f.write_str(
                "the message holds a carriage return or a line feed outside a CRLF pair",
            ),
            Self::LineTooLong => {
                f.write_str("the message holds a line longer than the 998 bytes a line holds")
            }
            dialogue => dialogue.dialogue(f),
        }
    }
}

impl Kind {
    /// The sentence of a kind of the SMTP dialogue, kept apart from those of
    /// what the caller hands over so that each list stays one a reader
    /// takes in whole. Its last arm is [`Kind::Unasked`]'s.
    fn dialogue(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnreadableReply => {
                f.write_str("the SMTP server answered with something that is no SMTP reply")
            }
            Self::ReplyTooLong => {
                f.write_str("the SMTP server answered with a reply longer than is read")
            }
            Self::BadHello => f.write_str(
                "the name the client greets with is neither a host name nor an address literal",
            ),
            Self::BadCredentials => f.write_str(
                "the user name or the password holds a character its mechanism cannot carry",
            ),
            Self::Refused => f.write_str("the SMTP server refused"),
            Self::Transient => f.write_str("the SMTP server asked to be tried again later"),
            Self::NoStartTls => f.write_str(
                "the SMTP server does not offer STARTTLS, which the dialogue requires; someone \
                 between may have removed it, or the server takes TLS on another port",
            ),
            Self::Injected => f.write_str(
                "the SMTP server sent more after its answer to STARTTLS, before TLS began, which \
                 someone between may have added",
            ),
            Self::OutOfTurn => f.write_str("the SMTP server sent a reply nothing asked for"),
            Self::NoMechanism => {
                f.write_str("the SMTP server does not offer the mechanism the dialogue signs in by")
            }
            Self::Cleartext => {
                f.write_str("the connection is not secured, and a credential is not sent over it")
            }
            Self::NoSmtpUtf8 => f.write_str(
                "the SMTP server does not offer SMTPUTF8, which an address beyond ASCII needs \
                 (RFC 6531)",
            ),
            Self::Unanswered => f.write_str(
                "the connection to the SMTP server could not be made or broke off, or the server \
                 said nothing in time",
            ),
            _ => f.write_str("the dialogue was handed what it did not ask for"),
        }
    }
}

/// Where in a dialogue a server answered, as an error names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Stage {
    /// The server's greeting, before anything was said.
    Greeting,
    /// `EHLO`.
    Hello,
    /// `STARTTLS`.
    StartTls,
    /// `AUTH`, and each step of it.
    Auth,
    /// `MAIL FROM`.
    Mail,
    /// `RCPT TO`.
    Recipient,
    /// `DATA`.
    Data,
    /// The message, after `DATA`.
    Message,
}

impl Stage {
    /// The stage's name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Greeting => "greeting",
            Self::Hello => "hello",
            Self::StartTls => "starttls",
            Self::Auth => "auth",
            Self::Mail => "mail",
            Self::Recipient => "recipient",
            Self::Data => "data",
            Self::Message => "message",
        }
    }

    /// What was waited for, as a sentence names it.
    const fn awaited(self) -> &'static str {
        match self {
            Self::Greeting => "its greeting",
            Self::Hello => "its answer to EHLO",
            Self::StartTls => "its answer to STARTTLS, or TLS",
            Self::Auth => "its answer to AUTH",
            Self::Mail => "its answer to MAIL FROM",
            Self::Recipient => "its answer to RCPT TO",
            Self::Data => "its answer to DATA",
            Self::Message => "the message to be written, or its answer to it",
        }
    }

    /// What was said, as a sentence names it.
    const fn said(self) -> &'static str {
        match self {
            Self::Greeting => "in its greeting",
            Self::Hello => "in its answer to EHLO",
            Self::StartTls => "in its answer to STARTTLS",
            Self::Auth => "in its answer to AUTH",
            Self::Mail => "in its answer to MAIL FROM",
            Self::Recipient => "in its answer to RCPT TO",
            Self::Data => "in its answer to DATA",
            Self::Message => "in its answer to the message",
        }
    }
}

/// Why something was refused, with what of the dialogue is part of the
/// reason: the stage, the server's codes, the recipient's place in the
/// envelope, and the lengths that did not fit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    stage: Option<Stage>,
    code: Option<u16>,
    enhanced: Option<String>,
    recipient: Option<usize>,
    sizes: Option<(usize, usize)>,
    /// Boxed, so that every other error, which has none, stays small.
    connection: Option<Box<HttpError>>,
    written: bool,
}

impl Error {
    /// An error of `kind` alone.
    pub(crate) const fn new(kind: Kind) -> Self {
        Self {
            kind,
            stage: None,
            code: None,
            enhanced: None,
            recipient: None,
            sizes: None,
            connection: None,
            written: false,
        }
    }

    /// An error of `kind`, at `stage` of a dialogue.
    pub(crate) fn at(kind: Kind, stage: Stage) -> Self {
        Self {
            stage: Some(stage),
            ..Self::new(kind)
        }
    }

    /// The same error, the server having answered `code` and `enhanced`.
    pub(crate) fn answered(self, code: u16, enhanced: Option<&str>) -> Self {
        Self {
            code: Some(code),
            enhanced: enhanced.map(str::to_owned),
            ..self
        }
    }

    /// The same error, about the recipient at `index` of the envelope.
    pub(crate) fn recipient_at(self, index: usize) -> Self {
        Self {
            recipient: Some(index),
            ..self
        }
    }

    /// An error of [`Kind::TooLarge`]: `bytes` where `most` may be.
    pub(crate) fn too_large(bytes: usize, most: usize) -> Self {
        Self {
            sizes: Some((bytes, most)),
            ..Self::new(Kind::TooLarge)
        }
    }

    /// An error of [`Kind::Unanswered`] at `stage`: the connection failed
    /// as `connection` says, after the whole message was written where
    /// `written` is true.
    pub(crate) fn unanswered_at(
        stage: Option<Stage>,
        connection: HttpError,
        written: bool,
    ) -> Self {
        Self {
            stage,
            connection: Some(Box::new(connection)),
            written,
            ..Self::new(Kind::Unanswered)
        }
    }

    /// What went wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// What went wrong, in `snake_case`: the [`name`](Kind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// Where in the dialogue it went wrong, where it was in one.
    #[must_use]
    pub const fn stage(&self) -> Option<Stage> {
        self.stage
    }

    /// The server's three-digit code, where its reply is the reason.
    #[must_use]
    pub const fn code(&self) -> Option<u16> {
        self.code
    }

    /// The server's enhanced status code (RFC 3463), such as `5.7.8`,
    /// where its reply gave one.
    #[must_use]
    pub fn enhanced(&self) -> Option<&str> {
        self.enhanced.as_deref()
    }

    /// The place of the recipient the server refused, in the envelope's
    /// order from 0, never its address.
    #[must_use]
    pub const fn recipient(&self) -> Option<usize> {
        self.recipient
    }

    /// How many bytes the message is, and how many it may be, where its
    /// size is the reason.
    #[must_use]
    pub const fn sizes(&self) -> Option<(usize, usize)> {
        self.sizes
    }

    /// Whether the same may pass if it is tried again later: the server
    /// answered with a transient failure.
    #[must_use]
    pub const fn transient(&self) -> bool {
        matches!(self.kind, Kind::Transient)
    }

    /// How far the connection got, where it failed: [`Kind::Unanswered`].
    #[must_use]
    pub fn unanswered(&self) -> Option<UnansweredKind> {
        self.connection.as_deref().map(HttpError::unanswered)
    }

    /// The connection's own account of how it failed, where it did, its
    /// place the server's host and port, and without any credential.
    #[must_use]
    pub fn connection(&self) -> Option<&HttpError> {
        self.connection.as_deref()
    }

    /// Whether the message may have reached its recipients all the same:
    /// the connection failed after the whole of it was written, its last
    /// line among it, and before the server's answer to it was read.
    ///
    /// The server may have taken it and not said so, so a caller that sends
    /// it again may deliver it twice. RFC 5321 §4.5.3.2.6 asks a client to
    /// wait ten minutes for that answer for this reason.
    #[must_use]
    pub const fn perhaps_delivered(&self) -> bool {
        self.written
    }
}

/// What a refused recipient's place is said with: one refusal stops the
/// whole message.
const NO_ONE: &str = "counted from 0, so the message went to no one";

/// The reason, then the stage, the recipient's place, the server's codes
/// and the sizes, where there are any; never the server's words.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.kind, f)?;
        match (self.stage, &self.connection) {
            (Some(stage), Some(_)) => write!(f, ", waiting for {}", stage.awaited())?,
            (Some(stage), None) => write!(f, " {}", stage.said())?,
            (None, _) => {}
        }
        if let Some(index) = self.recipient {
            write!(f, ", for the envelope's recipient {index} {NO_ONE}")?;
        }
        if let Some(code) = self.code {
            match &self.enhanced {
                Some(enhanced) => write!(f, " ({code} {enhanced})")?,
                None => write!(f, " ({code})")?,
            }
        }
        if let Some((bytes, most)) = self.sizes {
            write!(f, ": it is {bytes} bytes, and may be {most}")?;
        }
        if self.written {
            f.write_str(", after the whole message was written, so it may have been delivered")?;
        }
        if let Some(connection) = &self.connection {
            write!(f, ": {connection}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
pub(crate) mod tests;
