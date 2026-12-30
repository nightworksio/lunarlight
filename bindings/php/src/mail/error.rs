//! `Lunarlight\Mail\MailError`, its `Reason` and the `Stage` of a dialogue
//! it names. It holds the kind, the stage, the server's codes, a
//! recipient's place and the sizes that did not fit: never an address, a
//! name or the server's words, so any of it may be printed.

use std::convert::identity;

use ext_php_rs::convert::IntoZval as _;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_mail::{Error, Kind};
use lunarlight_said::Says as _;

use super::{counted, most};
use crate::entries::runtime_exception;
use crate::enumeration;
use crate::failure;
use crate::http::answered_number;
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{Made, thrown_by_factories};

/// What went wrong with an address, a message or a dialogue, by the name
/// each has in every language. An object PHP makes with no constructor
/// holds the first, which PHP never makes of a final class of an
/// extension. Its case `Empty` is named as one of PHP's words, which
/// `#[php_enum]` refuses, so it is made by `enumeration!`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The text holds nothing.
    #[default]
    Empty,
    /// The text holds a control character, a line break among them.
    Control,
    /// The text has no `@`, or text around its angle brackets.
    Unaddressed,
    /// The local part is not a dot-atom of at most `Address::MOST_LOCAL`
    /// bytes.
    BadLocal,
    /// The domain is not ASCII labels of letters, digits and hyphens.
    BadDomain,
    /// The address is longer than `Address::MOST_ADDRESS` bytes.
    TooLong,
    /// The display name holds a character that is not written in one, or
    /// is longer than `Mailbox::MOST_NAME` bytes.
    BadName,
    /// A message id is not a dot-atom, `@` and a domain.
    BadMessageId,
    /// A message names no recipient.
    NoRecipient,
    /// A message names more than `Recipients::MOST_RECIPIENTS` recipients.
    TooManyRecipients,
    /// A message names one address twice.
    RepeatedRecipient,
    /// A header field's name is not printable ASCII without a colon, or is
    /// longer than a field's name is written.
    BadFieldName,
    /// A header field is one the message writes itself, from its own
    /// parts, so that it stands once.
    ReservedField,
    /// An attachment's name is not one a file is saved by.
    BadFilename,
    /// An attachment's media type is not a type and a subtype, or is a
    /// composite one.
    BadMediaType,
    /// A message carries more than `Attachment::MOST_ATTACHMENTS`
    /// attachments.
    TooManyAttachments,
    /// An inline part's content id is not a dot-atom, `@` and a domain.
    BadContentId,
    /// A message carries two inline parts of one content id.
    RepeatedContentId,
    /// A message carries an inline part and no HTML to show it.
    InlineWithoutHtml,
    /// A message is longer than its bound, or than the server takes, as
    /// `$bytes` and `$most` say.
    TooLarge,
    /// A message holds a carriage return or a line feed outside a CRLF
    /// pair.
    BareLineEnd,
    /// A message holds a line longer than 998 bytes.
    LineTooLong,
    /// The server answered with something that is no SMTP reply.
    UnreadableReply,
    /// The server answered with a reply longer than is read.
    ReplyTooLong,
    /// The name the client greets with is neither a host name nor an
    /// address literal.
    BadHello,
    /// A user name or a password cannot be carried by its mechanism.
    BadCredentials,
    /// The server refused what was asked, with a reply that is not
    /// transient.
    Refused,
    /// The server answered with a transient failure: the same may pass
    /// later.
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
    /// The dialogue was handed what it did not ask for.
    Unasked,
    /// The connection to the server failed or fell silent: only Rust's
    /// driver over a connection fails so.
    Unanswered,
}

impl Reason {
    /// Every case, in the order they are declared.
    const ALL: [Self; 36] = [
        Self::Empty,
        Self::Control,
        Self::Unaddressed,
        Self::BadLocal,
        Self::BadDomain,
        Self::TooLong,
        Self::BadName,
        Self::BadMessageId,
        Self::NoRecipient,
        Self::TooManyRecipients,
        Self::RepeatedRecipient,
        Self::BadFieldName,
        Self::ReservedField,
        Self::BadFilename,
        Self::BadMediaType,
        Self::TooManyAttachments,
        Self::BadContentId,
        Self::RepeatedContentId,
        Self::InlineWithoutHtml,
        Self::TooLarge,
        Self::BareLineEnd,
        Self::LineTooLong,
        Self::UnreadableReply,
        Self::ReplyTooLong,
        Self::BadHello,
        Self::BadCredentials,
        Self::Refused,
        Self::Transient,
        Self::NoStartTls,
        Self::Injected,
        Self::OutOfTurn,
        Self::NoMechanism,
        Self::Cleartext,
        Self::NoSmtpUtf8,
        Self::Unasked,
        Self::Unanswered,
    ];

    /// The crate's kind this case is.
    const fn read(self) -> Kind {
        match self {
            Self::Empty => Kind::Empty,
            Self::Control => Kind::Control,
            Self::Unaddressed => Kind::Unaddressed,
            Self::BadLocal => Kind::BadLocal,
            Self::BadDomain => Kind::BadDomain,
            Self::TooLong => Kind::TooLong,
            Self::BadName => Kind::BadName,
            Self::BadMessageId => Kind::BadMessageId,
            Self::NoRecipient => Kind::NoRecipient,
            Self::TooManyRecipients => Kind::TooManyRecipients,
            Self::RepeatedRecipient => Kind::RepeatedRecipient,
            Self::BadFieldName => Kind::BadFieldName,
            Self::ReservedField => Kind::ReservedField,
            Self::BadFilename => Kind::BadFilename,
            Self::BadMediaType => Kind::BadMediaType,
            Self::TooManyAttachments => Kind::TooManyAttachments,
            Self::BadContentId => Kind::BadContentId,
            Self::RepeatedContentId => Kind::RepeatedContentId,
            Self::InlineWithoutHtml => Kind::InlineWithoutHtml,
            Self::TooLarge => Kind::TooLarge,
            Self::BareLineEnd => Kind::BareLineEnd,
            Self::LineTooLong => Kind::LineTooLong,
            Self::UnreadableReply => Kind::UnreadableReply,
            Self::ReplyTooLong => Kind::ReplyTooLong,
            Self::BadHello => Kind::BadHello,
            Self::BadCredentials => Kind::BadCredentials,
            Self::Refused => Kind::Refused,
            Self::Transient => Kind::Transient,
            Self::NoStartTls => Kind::NoStartTls,
            Self::Injected => Kind::Injected,
            Self::OutOfTurn => Kind::OutOfTurn,
            Self::NoMechanism => Kind::NoMechanism,
            Self::Cleartext => Kind::Cleartext,
            Self::NoSmtpUtf8 => Kind::NoSmtpUtf8,
            Self::Unasked => Kind::Unasked,
            Self::Unanswered => Kind::Unanswered,
        }
    }

    /// The case of the crate's kind, or none where the crate refuses for a
    /// reason PHP has no case for yet: its kinds may grow.
    fn of(kind: Kind) -> Option<Self> {
        enumeration::case_of(&Self::ALL, Self::read, &kind)
    }
}

enumeration::enumeration!(Reason, "Lunarlight\\Mail\\Reason", [
    Empty = "Empty": "empty",
    Control = "Control": "control",
    Unaddressed = "Unaddressed": "unaddressed",
    BadLocal = "BadLocal": "bad_local",
    BadDomain = "BadDomain": "bad_domain",
    TooLong = "TooLong": "too_long",
    BadName = "BadName": "bad_name",
    BadMessageId = "BadMessageId": "bad_message_id",
    NoRecipient = "NoRecipient": "no_recipient",
    TooManyRecipients = "TooManyRecipients": "too_many_recipients",
    RepeatedRecipient = "RepeatedRecipient": "repeated_recipient",
    BadFieldName = "BadFieldName": "bad_field_name",
    ReservedField = "ReservedField": "reserved_field",
    BadFilename = "BadFilename": "bad_filename",
    BadMediaType = "BadMediaType": "bad_media_type",
    TooManyAttachments = "TooManyAttachments": "too_many_attachments",
    BadContentId = "BadContentId": "bad_content_id",
    RepeatedContentId = "RepeatedContentId": "repeated_content_id",
    InlineWithoutHtml = "InlineWithoutHtml": "inline_without_html",
    TooLarge = "TooLarge": "too_large",
    BareLineEnd = "BareLineEnd": "bare_line_end",
    LineTooLong = "LineTooLong": "line_too_long",
    UnreadableReply = "UnreadableReply": "unreadable_reply",
    ReplyTooLong = "ReplyTooLong": "reply_too_long",
    BadHello = "BadHello": "bad_hello",
    BadCredentials = "BadCredentials": "bad_credentials",
    Refused = "Refused": "refused",
    Transient = "Transient": "transient",
    NoStartTls = "NoStartTls": "no_starttls",
    Injected = "Injected": "injected",
    OutOfTurn = "OutOfTurn": "out_of_turn",
    NoMechanism = "NoMechanism": "no_mechanism",
    Cleartext = "Cleartext": "cleartext",
    NoSmtpUtf8 = "NoSmtpUtf8": "no_smtputf8",
    Unasked = "Unasked": "unasked",
    Unanswered = "Unanswered": "unanswered",
]);

/// Where in a dialogue a server answered, by the name each has in every
/// language.
#[php_enum]
#[php(name = "Lunarlight\\Mail\\Stage")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The server's greeting, before anything was said.
    #[php(value = "greeting")]
    Greeting,
    /// `EHLO`.
    #[php(value = "hello")]
    Hello,
    /// `STARTTLS`.
    #[php(value = "starttls")]
    StartTls,
    /// `AUTH`, and each step of it.
    #[php(value = "auth")]
    Auth,
    /// `MAIL FROM`.
    #[php(value = "mail")]
    Mail,
    /// `RCPT TO`.
    #[php(value = "recipient")]
    Recipient,
    /// `DATA`.
    #[php(value = "data")]
    Data,
    /// The message, after `DATA`.
    #[php(value = "message")]
    Message,
}

/// Why an address, a message or a dialogue was refused: its reason, with
/// the stage, the server's codes, the recipient's place and the sizes that
/// did not fit where they are part of it; never the server's words, which
/// may repeat what the client said.
#[php_class]
#[php(name = "Lunarlight\\Mail\\MailError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct MailError {
    reason: Reason,
    kind: &'static str,
    stage: Option<Stage>,
    /// None where PHP made it with no constructor, which it never does of a
    /// final class of an extension.
    refusal: Option<Error>,
}

#[php_impl]
impl MailError {
    /// What went wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// Where in the dialogue it went wrong, where it was in one.
    #[php(getter)]
    pub fn get_stage(&self) -> Option<Stage> {
        self.stage
    }

    /// The server's three-digit code, where its reply is the reason.
    #[php(getter)]
    pub fn get_code(&self) -> Option<i64> {
        answered_number(self.refusal.as_ref()?.code())
    }

    /// The server's enhanced status code (RFC 3463), such as `5.7.8`,
    /// where its reply gave one.
    #[php(getter)]
    pub fn get_enhanced(&self) -> Option<String> {
        self.refusal.as_ref()?.enhanced().map(str::to_owned)
    }

    /// The place of the recipient the server refused, in the envelope's
    /// order from 0, never its address.
    #[php(getter)]
    pub fn get_recipient(&self) -> Option<i64> {
        self.refusal.as_ref()?.recipient().map(whole)
    }

    /// How many bytes the message is, where its size is the reason.
    #[php(getter)]
    pub fn get_bytes(&self) -> Option<i64> {
        counted(self.refusal.as_ref()?.sizes())
    }

    /// How many bytes the message may be, where its size is the reason.
    #[php(getter)]
    pub fn get_most(&self) -> Option<i64> {
        most(self.refusal.as_ref()?.sizes())
    }

    /// Whether the same may pass if it is tried again later: the server
    /// answered with a transient failure.
    #[php(getter)]
    pub fn get_transient(&self) -> bool {
        self.refusal.as_ref().is_some_and(Error::transient)
    }

    /// What went wrong.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// What went wrong, in `snake_case`, the same in every language.
    pub fn kind(&self) -> &'static str {
        self.kind
    }
}

impl MailError {
    /// The crate's refusal, to be thrown.
    pub(crate) fn thrown(refusal: Error) -> PhpException {
        Self::made(refusal).map_or_else(identity, Made::thrown)
    }

    /// The crate's refusal as an object, not thrown: why a dialogue ended,
    /// which a step hands over.
    ///
    /// # Errors
    ///
    /// As `made`, and memory for the object.
    pub(super) fn object(refusal: Error) -> Result<Zval, PhpException> {
        Ok(Self::made(refusal)?.object()?.into_zval(false)?)
    }

    /// The crate's refusal as an exception.
    ///
    /// # Errors
    ///
    /// An `Error` that names a reason or a stage PHP has no case for yet,
    /// which no build of the extension's own crate makes: each is made
    /// before it is known to be needed, as a closure for it would be code
    /// no refusal runs.
    fn made(refusal: Error) -> Result<Made<Self>, PhpException> {
        let name = refusal.kind();
        let unknown = failure::uncased(name);
        let reason = Reason::of(refusal.reason()).ok_or(unknown)?;
        let stage = refusal.stage().map(staged).transpose()?;
        let message = refusal.to_string();
        let said = Some(refusal.said().into_owned());
        let fields = Self {
            reason,
            kind: name,
            stage,
            refusal: Some(refusal),
        };
        Ok(Made {
            said,
            ..Made::new(fields, message)
        })
    }
}

/// `stage`, as PHP names it.
///
/// # Errors
///
/// An `Error` that names a stage PHP has no case for yet, as `made` says.
fn staged(stage: lunarlight_mail::Stage) -> Result<Stage, PhpException> {
    let unknown = failure::uncased(stage.name());
    Stage::try_from(stage.name()).or(Err(unknown))
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for MailError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
    }
}
