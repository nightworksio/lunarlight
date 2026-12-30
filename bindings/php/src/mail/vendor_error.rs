//! `Lunarlight\Mail\Vendors\VendorError`, its `Reason` and the `Provider`
//! it names. It holds the provider, the status, the provider's own code for
//! a refusal, the wait it asked for and the sizes that did not fit; what
//! the provider said leaves through `answered()` alone, every credential
//! withheld.

use std::convert::identity;

use ext_php_rs::convert::IntoZval as _;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_mail::vendors::Error;
use lunarlight_said::Says;

use super::{counted, most};
use crate::entries::runtime_exception;
use crate::failure;
use crate::http::{HttpError, answered_number, answered_said, answered_text};
use crate::number::ms;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{Made, thrown_by_factories};

/// A mail provider whose HTTP API a message is sent through, by the name
/// each has in every language.
#[php_enum]
#[php(name = "Lunarlight\\Mail\\Vendors\\Provider")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Provider {
    /// Postmark, which takes the message's parts as JSON.
    #[default]
    #[php(value = "postmark")]
    Postmark,
    /// Resend, which takes the message's parts as JSON.
    #[php(value = "resend")]
    Resend,
    /// Mailgun, which takes the message whole as a file of a form.
    #[php(value = "mailgun")]
    Mailgun,
    /// Microsoft Graph's `sendMail`, which takes the message whole in
    /// base64.
    #[php(value = "graph")]
    Graph,
    /// Gmail's `users.messages.send`, which takes the message whole as an
    /// upload.
    #[php(value = "gmail")]
    Gmail,
    /// Amazon SES's API version 2, which takes the message whole in a JSON
    /// request the caller signs.
    #[php(value = "ses")]
    Ses,
}

impl Provider {
    /// `provider`, as PHP names it.
    ///
    /// # Errors
    ///
    /// An `Error` that names a provider PHP has no case for yet, which no
    /// build of the extension's own crate makes: it is made before it is
    /// known to be needed, as a closure for it would be code no provider
    /// runs.
    pub(super) fn of(provider: lunarlight_mail::vendors::Provider) -> Result<Self, PhpException> {
        failure::cased(provider.name())
    }
}

/// What went wrong, before a request was sent or in what the provider
/// answered, by the name each has in every language.
#[php_enum]
#[php(name = "Lunarlight\\Mail\\Vendors\\Reason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The base a request is sent below is not `https`, or plain `http` to
    /// this machine.
    #[default]
    #[php(value = "bad_url")]
    BadUrl,
    /// The domain a Mailgun request sends as is not a host name.
    #[php(value = "bad_domain")]
    BadDomain,
    /// The user a request sends as is empty, `.` or `..`.
    #[php(value = "bad_user")]
    BadUser,
    /// A credential holds a character the header it is sent in cannot
    /// carry.
    #[php(value = "bad_credentials")]
    BadCredentials,
    /// An address is beyond ASCII, which the provider does not say it
    /// takes.
    #[php(value = "ascii_only")]
    AsciiOnly,
    /// The message has blind copies and no `Bcc` field, and the provider
    /// reads its recipients from the message's fields alone.
    #[php(value = "blind_unwritten")]
    BlindUnwritten,
    /// The message names more recipients than the provider takes.
    #[php(value = "too_many_recipients")]
    TooManyRecipients,
    /// The message is larger than the provider takes, or the provider
    /// answered that it is.
    #[php(value = "too_large")]
    TooLarge,
    /// The message carries an inline part and no HTML to show it.
    #[php(value = "inline_without_html")]
    InlineWithoutHtml,
    /// A tag or a metadata entry is one the provider does not take.
    #[php(value = "bad_tag")]
    BadTag,
    /// The thread a message is sent into is not an id the provider gives.
    #[php(value = "bad_thread")]
    BadThread,
    /// The id of a message sent, asked about, is not one the provider
    /// gives.
    #[php(value = "bad_id")]
    BadId,
    /// The message holds the boundary of the form it is sent in.
    #[php(value = "holds_boundary")]
    HoldsBoundary,
    /// The request asks for what the provider does not take.
    #[php(value = "unsupported")]
    Unsupported,
    /// The provider refused a recipient of the message.
    #[php(value = "rejected_recipient")]
    RejectedRecipient,
    /// The provider refused for its rate limit or its quota.
    #[php(value = "rate_limited")]
    RateLimited,
    /// The provider did not take the credential, or the credential may not
    /// send.
    #[php(value = "auth_failed")]
    AuthFailed,
    /// The provider answered that it is down or failed on its side.
    #[php(value = "provider_down")]
    ProviderDown,
    /// The provider asked to be asked again later.
    #[php(value = "transient")]
    Transient,
    /// The provider refused the request.
    #[php(value = "refused")]
    Refused,
    /// The provider answered with a success that is not what its reference
    /// writes.
    #[php(value = "bad_answer")]
    BadAnswer,
    /// The request got no answer, as `$unanswered` says.
    #[php(value = "unanswered")]
    Unanswered,
}

/// Why a provider's request was not written, or its answer did not take the
/// message: its reason and provider, and what of the answer is part of it.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Vendors\\VendorError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct VendorError {
    reason: Reason,
    kind: &'static str,
    provider: Provider,
    /// None where PHP made it with no constructor, which it never does of a
    /// final class of an extension.
    refusal: Option<Error>,
}

#[php_impl]
impl VendorError {
    /// What went wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// The provider the request was for.
    #[php(getter)]
    pub fn get_provider(&self) -> Provider {
        self.provider
    }

    /// The status the provider answered with, where it answered.
    #[php(getter)]
    pub fn get_status(&self) -> Option<i64> {
        answered_number(self.refusal.as_ref()?.status())
    }

    /// The provider's own name for the refusal, such as Postmark's `406`,
    /// Resend's `validation_error` or Amazon SES's `MessageRejected`, where
    /// it named one of ASCII letters, digits and `_`.
    #[php(getter)]
    pub fn get_code(&self) -> Option<String> {
        answered_text(self.refusal.as_ref()?.code())
    }

    /// How many milliseconds the provider asked to be left alone, by its
    /// `Retry-After`, where it asked.
    #[php(getter)]
    pub fn get_retry_after(&self) -> Option<i64> {
        self.refusal.as_ref()?.retry_after().map(ms)
    }

    /// How many bytes the message is, or how many recipients it names,
    /// where its size is the reason.
    #[php(getter)]
    pub fn get_count(&self) -> Option<i64> {
        counted(self.refusal.as_ref()?.sizes())
    }

    /// How many bytes or recipients it may be, where its size is the
    /// reason.
    #[php(getter)]
    pub fn get_most(&self) -> Option<i64> {
        most(self.refusal.as_ref()?.sizes())
    }

    /// The client's account of the request nothing answered, its URL
    /// without any credential, where nothing did.
    ///
    /// # Errors
    ///
    /// Memory for the object.
    #[php(getter)]
    pub fn get_unanswered(&self) -> Result<Option<Zval>, PhpException> {
        let unanswered = self.refusal.as_ref().and_then(Error::unanswered_by);
        unanswered.cloned().map(HttpError::object).transpose()
    }

    /// Whether it is about a message sent before, whose `Message-ID` was
    /// asked for: that message went out all the same, and only its field
    /// is unknown.
    #[php(getter)]
    pub fn get_read_back(&self) -> bool {
        self.refusal.as_ref().is_some_and(Error::read_back)
    }

    /// Whether the same request may pass if it is sent again later.
    #[php(getter)]
    pub fn get_transient(&self) -> bool {
        self.refusal.as_ref().is_some_and(Error::transient)
    }

    /// Whether another provider may take the message this one did not:
    /// every reason is this provider's own but a recipient it refused and
    /// an inline part with no HTML to show it.
    #[php(getter)]
    pub fn get_elsewhere(&self) -> bool {
        self.refusal.as_ref().is_some_and(Error::elsewhere)
    }

    /// Whether the message may have reached the provider all the same: the
    /// request went unanswered after its connection was made.
    #[php(getter)]
    pub fn get_perhaps_taken(&self) -> bool {
        self.refusal.as_ref().is_some_and(Error::perhaps_taken)
    }

    /// At most a few hundred characters of what the provider said, where it
    /// answered with a body that was read, with anything that reads as a
    /// credential withheld. It may name a recipient's address, so it is no
    /// part of the message and no printing shows it.
    pub fn answered(&self) -> Option<String> {
        answered_said(self.refusal.as_ref()?.said())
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

impl VendorError {
    /// The crate's refusal, to be thrown, with the client's account of a
    /// request nothing answered before it.
    pub(super) fn thrown(refusal: Error) -> PhpException {
        Self::made(refusal).map_or_else(identity, Made::thrown)
    }

    /// The crate's refusal as an object, not thrown: why a provider in turn
    /// did not take the message.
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
    /// An `Error` that names a reason or a provider PHP has no case for
    /// yet, which no build of the extension's own crate makes: it is made
    /// before it is known to be needed, as a closure for it would be code
    /// no refusal runs.
    fn made(refusal: Error) -> Result<Made<Self>, PhpException> {
        let name = refusal.kind();
        let unknown = failure::uncased(name);
        let reason = Reason::try_from(name).or(Err(unknown))?;
        let provider = Provider::of(refusal.provider())?;
        let before = refusal.unanswered_by().cloned();
        let previous = before.map(HttpError::object).transpose()?;
        let message = refusal.to_string();
        // The error has a `said` of its own, what the answer said; this is
        // what the error says, in no language.
        let said = Some(Says::said(&refusal).into_owned());
        let fields = Self {
            reason,
            kind: name,
            provider,
            refusal: Some(refusal),
        };
        Ok(Made {
            fields,
            message,
            said,
            previous,
        })
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for VendorError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
    }
}
