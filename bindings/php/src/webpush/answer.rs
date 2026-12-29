//! `Lunarlight\WebPush\Answer`, what a push service answered a push, and
//! its `AnswerKind`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::failure;
use crate::http::{Response, held};
use crate::number::whole;
use crate::thrown::never_made;

/// What a push service's answer says of a push, by the name each has in
/// every language.
#[php_enum]
#[php(name = "Lunarlight\\WebPush\\AnswerKind")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerKind {
    /// The push service took the message: any `2xx`.
    #[php(value = "created")]
    Created,
    /// The subscription is no more, `404` or `410`, and is to be dropped.
    #[php(value = "gone")]
    Gone,
    /// The message is larger than the push service takes, `413`.
    #[php(value = "too_large")]
    TooLarge,
    /// The push service asks the sender to slow down, `429`.
    #[php(value = "rate_limited")]
    RateLimited,
    /// The push service refused the VAPID authorization, `401` or `403`.
    #[php(value = "unauthorized")]
    Unauthorized,
    /// Any other status.
    #[php(value = "other")]
    Other,
}

/// A push service's answer to a push, read from its status and headers
/// (RFC 8030, RFC 8292). A push service says why it refused in a body of
/// its own making, so the body is not read.
#[php_class]
#[php(name = "Lunarlight\\WebPush\\Answer")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Answer {
    kind: AnswerKind,
    status: u16,
    read: lunarlight_webpush::Answer,
}

#[php_impl]
impl Answer {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The answer `response` is.
    ///
    /// # Errors
    ///
    /// An `Error` where the response was made with no constructor, which PHP
    /// never does, or the crate reads an answer PHP has no case for yet,
    /// which no build of the extension's own crate does: it is made before
    /// it is known to be needed, as a closure for it would be code no answer
    /// runs.
    pub fn read(response: &Response) -> Result<Self, PhpException> {
        let response = held(response.0.as_ref())?;
        let read = lunarlight_webpush::Answer::read(response);
        let unknown = failure::uncased(read.name());
        let kind = AnswerKind::try_from(read.name()).or(Err(unknown))?;
        Ok(Self {
            kind,
            status: response.status,
            read,
        })
    }

    /// What it says.
    #[php(getter)]
    pub fn get_kind(&self) -> AnswerKind {
        self.kind
    }

    /// The status it was answered with.
    #[php(getter)]
    pub fn get_status(&self) -> i64 {
        i64::from(self.status)
    }

    /// How long the push service asked to be left alone, in milliseconds,
    /// where it is rate limited or answered another status and said.
    #[php(getter)]
    pub fn get_retry_after(&self) -> Option<i64> {
        self.read.retry_after().map(|wait| whole(wait.as_millis()))
    }

    /// Whether the subscription is to be dropped: the push service said it
    /// is gone.
    pub fn is_gone(&self) -> bool {
        self.read.is_gone()
    }
}
