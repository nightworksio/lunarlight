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

enumeration::enumeration!(
    /// What went wrong with an address, a message or a dialogue, by the name
    /// each has in every language. An object PHP makes with no constructor
    /// holds the first, which PHP never makes of a final class of an
    /// extension. Its case `Empty` is named as one of PHP's words, which
    /// `#[php_enum]` refuses, so it is made by `enumeration!`.
    Reason = "Lunarlight\\Mail\\Reason", default Empty, [
        /// The text holds nothing.
        Empty = "Empty": "empty",
        /// The text holds a control character, a line break among them.
        Control = "Control": "control",
        /// The text has no `@`, or text around its angle brackets.
        Unaddressed = "Unaddressed": "unaddressed",
        /// The local part is not a dot-atom of at most `Address::MOST_LOCAL`
        /// bytes.
        BadLocal = "BadLocal": "bad_local",
        /// The domain is not ASCII labels of letters, digits and hyphens.
        BadDomain = "BadDomain": "bad_domain",
        /// The address is longer than `Address::MOST_ADDRESS` bytes.
        TooLong = "TooLong": "too_long",
        /// The display name holds a character that is not written in one, or
        /// is longer than `Mailbox::MOST_NAME` bytes.
        BadName = "BadName": "bad_name",
        /// A message id is not a dot-atom, `@` and a domain.
        BadMessageId = "BadMessageId": "bad_message_id",
        /// A message names no recipient.
        NoRecipient = "NoRecipient": "no_recipient",
        /// A message names more than `Recipients::MOST_RECIPIENTS` recipients.
        TooManyRecipients = "TooManyRecipients": "too_many_recipients",
        /// A message names one address twice.
        RepeatedRecipient = "RepeatedRecipient": "repeated_recipient",
        /// A header field's name is not printable ASCII without a colon, or is
        /// longer than a field's name is written.
        BadFieldName = "BadFieldName": "bad_field_name",
        /// A header field is one the message writes itself, from its own
        /// parts, so that it stands once.
        ReservedField = "ReservedField": "reserved_field",
        /// An attachment's name is not one a file is saved by.
        BadFilename = "BadFilename": "bad_filename",
        /// An attachment's media type is not a type and a subtype, or is a
        /// composite one.
        BadMediaType = "BadMediaType": "bad_media_type",
        /// A message carries more than `Attachment::MOST_ATTACHMENTS`
        /// attachments.
        TooManyAttachments = "TooManyAttachments": "too_many_attachments",
        /// An inline part's content id is not a dot-atom, `@` and a domain.
        BadContentId = "BadContentId": "bad_content_id",
        /// A message carries two inline parts of one content id.
        RepeatedContentId = "RepeatedContentId": "repeated_content_id",
        /// A message carries an inline part and no HTML to show it.
        InlineWithoutHtml = "InlineWithoutHtml": "inline_without_html",
        /// A message is longer than its bound, or than the server takes, as
        /// `$bytes` and `$most` say.
        TooLarge = "TooLarge": "too_large",
        /// A message holds a carriage return or a line feed outside a CRLF
        /// pair.
        BareLineEnd = "BareLineEnd": "bare_line_end",
        /// A message holds a line longer than 998 bytes.
        LineTooLong = "LineTooLong": "line_too_long",
        /// The server answered with something that is no SMTP reply.
        UnreadableReply = "UnreadableReply": "unreadable_reply",
        /// The server answered with a reply longer than is read.
        ReplyTooLong = "ReplyTooLong": "reply_too_long",
        /// The name the client greets with is neither a host name nor an
        /// address literal.
        BadHello = "BadHello": "bad_hello",
        /// A user name or a password cannot be carried by its mechanism.
        BadCredentials = "BadCredentials": "bad_credentials",
        /// The server refused what was asked, with a reply that is not
        /// transient.
        Refused = "Refused": "refused",
        /// The server answered with a transient failure: the same may pass
        /// later.
        Transient = "Transient": "transient",
        /// The server does not offer STARTTLS, which the dialogue requires.
        NoStartTls = "NoStartTls": "no_starttls",
        /// The server sent more after its answer to STARTTLS, before TLS began.
        Injected = "Injected": "injected",
        /// The server sent a reply nothing asked for.
        OutOfTurn = "OutOfTurn": "out_of_turn",
        /// The server does not offer the mechanism the dialogue signs in by.
        NoMechanism = "NoMechanism": "no_mechanism",
        /// The dialogue would send a credential over a connection that is not
        /// secured.
        Cleartext = "Cleartext": "cleartext",
        /// The server does not offer SMTPUTF8, which an address beyond ASCII
        /// needs.
        NoSmtpUtf8 = "NoSmtpUtf8": "no_smtputf8",
        /// The dialogue was handed what it did not ask for.
        Unasked = "Unasked": "unasked",
        /// The connection to the server failed or fell silent: only Rust's
        /// driver over a connection fails so.
        Unanswered = "Unanswered": "unanswered",
    ]
);

impl Reason {
    /// The case of the crate's kind, by the name the crate gives it, which
    /// is the value of its case here; or none where the crate refuses for a
    /// reason PHP has no case for yet: its kinds may grow.
    fn of(kind: Kind) -> Option<Self> {
        Self::try_from(kind.name()).ok()
    }
}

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
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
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
    /// which no build of the extension's own crate makes.
    fn made(refusal: Error) -> Result<Made<Self>, PhpException> {
        let name = refusal.kind();
        let reason = Reason::of(refusal.reason())
            .ok_or(name)
            .map_err(failure::uncased)?;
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
    failure::cased(stage.name())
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
