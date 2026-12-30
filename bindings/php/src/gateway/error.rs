//! `Lunarlight\Gateway\GatewayError` and its `Reason`. It holds numbers,
//! and of what a platform said only an error code that is a short word: it
//! never holds a frame or a token, so any of it may be printed.

use std::convert::identity;

use ext_php_rs::convert::IntoZval as _;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_gateway::Error;

use super::ms;
use crate::entries::runtime_exception;
use crate::failure;
use crate::http::answered_number;
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{Made, thrown_by_factories};

/// Why a frame was not read, a frame not sent, or a session stopped, by the
/// name each has in every language.
#[php_enum]
#[php(name = "Lunarlight\\Gateway\\Reason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The frame is not JSON.
    #[default]
    #[php(value = "unreadable")]
    Unreadable,
    /// The frame is longer than the session reads.
    #[php(value = "too_large")]
    TooLarge,
    /// The frame nests deeper than the session reads.
    #[php(value = "too_deep")]
    TooDeep,
    /// The frame names a member twice, which two readers could each read
    /// as another.
    #[php(value = "repeated")]
    Repeated,
    /// The frame is not written as the platform writes one.
    #[php(value = "malformed")]
    Malformed,
    /// The platform closed the connection with a code reconnecting cannot
    /// help, as `$closeCode` says.
    #[php(value = "closed")]
    Closed,
    /// Socket Mode is turned off for the app.
    #[php(value = "disabled")]
    Disabled,
    /// The platform refused the token or the request for a connection, as
    /// `$status` and `$said` say.
    #[php(value = "refused")]
    Refused,
    /// The request for a connection may not reach its host.
    #[php(value = "unreachable")]
    Unreachable,
    /// The platform named an address outside the domains the session may
    /// connect to.
    #[php(value = "outside")]
    Outside,
    /// A URL is not a `wss` address with a host and no login.
    #[php(value = "bad_url")]
    BadUrl,
    /// The token was refused.
    #[php(value = "bad_token")]
    BadToken,
    /// The `User-Agent` is empty, or holds a byte its header cannot carry.
    #[php(value = "bad_agent")]
    BadAgent,
    /// There is no connection ready to send on.
    #[php(value = "not_ready")]
    NotReady,
    /// What was to be sent is not JSON.
    #[php(value = "bad_payload")]
    BadPayload,
    /// What was to be sent is longer than the platform takes.
    #[php(value = "oversized")]
    Oversized,
    /// The session sends that itself.
    #[php(value = "reserved")]
    Reserved,
    /// Sending more now would pass the platform's rate limit, for as long
    /// as `$retryAfter` says.
    #[php(value = "limited")]
    Limited,
}

/// Why a frame was not read, a frame not sent, or a session stopped: its
/// reason, with the byte of the frame, the close code, the status, the
/// error code or the wait each is part of.
#[php_class]
#[php(name = "Lunarlight\\Gateway\\GatewayError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct GatewayError {
    reason: Reason,
    kind: &'static str,
    /// None where PHP made it with no constructor, which it never does of a
    /// final class of an extension.
    refusal: Option<Error>,
}

#[php_impl]
impl GatewayError {
    /// What went wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// The byte of the frame where it is wrong, where a frame was read.
    #[php(getter)]
    pub fn get_offset(&self) -> Option<i64> {
        self.refusal.as_ref()?.offset().map(whole)
    }

    /// The close code the platform ended the connection with, where that
    /// is the reason.
    #[php(getter)]
    pub fn get_close_code(&self) -> Option<i64> {
        answered_number(self.refusal.as_ref()?.code())
    }

    /// The status the platform answered with, where it refused.
    #[php(getter)]
    pub fn get_status(&self) -> Option<i64> {
        answered_number(self.refusal.as_ref()?.status())
    }

    /// The error code the platform named a refusal by, where it is a short
    /// word, which holds nothing of what was sent.
    #[php(getter)]
    pub fn get_said(&self) -> Option<String> {
        let said = self.refusal.as_ref()?.said()?;
        Some(said.as_str().to_owned())
    }

    /// How many milliseconds until the rate limit lets one more through,
    /// rounded up, so a caller that waits as long is let through.
    #[php(getter)]
    pub fn get_retry_after(&self) -> Option<i64> {
        let wait = self.refusal.as_ref()?.retry_after()?;
        let whole_ms = ms(wait);
        // A wait of a part of a millisecond more is waited as one more.
        let part = wait.subsec_nanos() % 1_000_000 != 0;
        Some(whole_ms.saturating_add(i64::from(part)))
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

impl GatewayError {
    /// The crate's refusal, to be thrown, with `previous` before it: what
    /// the randomizer threw while the session drew, where it threw.
    pub(super) fn thrown(refusal: Error, previous: Option<Zval>) -> PhpException {
        Self::made(refusal, previous).map_or_else(identity, Made::thrown)
    }

    /// The crate's refusal as an object, not thrown: why a session stopped,
    /// which an effect hands over.
    ///
    /// # Errors
    ///
    /// As `made`, and memory for the object.
    pub(super) fn object(refusal: Error) -> Result<Zval, PhpException> {
        Ok(Self::made(refusal, None)?.object()?.into_zval(false)?)
    }

    /// The crate's refusal as an exception.
    ///
    /// # Errors
    ///
    /// An `Error` that names a reason PHP has no case for yet, which no
    /// build of the extension's own crate makes: it is made before it is
    /// known to be needed, as a closure for it would be code no refusal
    /// runs.
    fn made(refusal: Error, previous: Option<Zval>) -> Result<Made<Self>, PhpException> {
        let name = refusal.kind();
        let unknown = failure::uncased(name);
        let reason = Reason::try_from(name).or(Err(unknown))?;
        Ok(Made {
            message: refusal.to_string(),
            fields: Self {
                reason,
                kind: name,
                refusal: Some(refusal),
            },
            said: None,
            previous,
        })
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for GatewayError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
    }
}
