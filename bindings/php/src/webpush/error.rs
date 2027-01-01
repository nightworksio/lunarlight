//! `Lunarlight\WebPush\WebPushError` and its `Reason`. It holds no part of a
//! subscription, a payload or a key.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_webpush::Error;

use crate::crypto::{Failure, Reason as KeyReason};
use crate::entries::invalid_argument_exception;
use crate::failure;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::refused::refused_after;
use crate::thrown::thrown_by_factories;

/// Why a request to a push service was not written, by the name each has
/// in every language.
#[php_enum]
#[php(name = "Lunarlight\\WebPush\\Reason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The endpoint is not an `https` URL with a host, without a login or a
    /// fragment, of at most `Endpoint::MOST_BYTES` printable ASCII
    /// characters, or its origin is longer than a token names.
    #[default]
    #[php(value = "endpoint")]
    Endpoint,
    /// The endpoint is at no push service browsers subscribe through.
    #[php(value = "service")]
    Service,
    /// The subscription's JSON is longer than `Subscription::MOST_BYTES`, is
    /// not an object, or lacks its `endpoint` or one of its `keys` as text.
    #[php(value = "subscription")]
    Subscription,
    /// The browser's `p256dh` or `auth` cannot be read, as `$keyReason`
    /// says.
    #[php(value = "keys")]
    Keys,
    /// A topic is not 1 to `Topic::MOST_CHARS` characters of base64url's
    /// alphabet.
    #[php(value = "topic")]
    Topic,
    /// The time to keep the message is below zero or longer than
    /// `Message::MOST_TTL` seconds.
    #[php(value = "ttl")]
    Ttl,
    /// The payload and its padding are longer than a push message holds, or
    /// the padding is below zero.
    #[php(value = "too_long")]
    TooLong,
    /// The VAPID token is asked to last less than a second or longer than a
    /// day.
    #[php(value = "lifetime")]
    Lifetime,
    /// The payload could not be sealed for the browser, as `$failure` says:
    /// its key is not a point on the curve, or no random bytes were drawn.
    #[php(value = "sealing")]
    Sealing,
    /// The VAPID key could not sign, as `$failure` says: its public half is
    /// not its own.
    #[php(value = "signing")]
    Signing,
}

/// Why a request to a push service was not written. Where the source of
/// random bytes threw, what it threw is the throwable before it.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\WebPush\\WebPushError")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct WebPushError {
    reason: Reason,
    /// None where PHP made it with no constructor, which it never does of a
    /// final class of an extension.
    refusal: Option<Error>,
}

#[php_impl]
impl WebPushError {
    /// What was wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// Why the browser's key could not be read, where that is what was
    /// wrong.
    #[php(getter)]
    pub fn get_key_reason(&self) -> Option<KeyReason> {
        let key = self.refusal.as_ref()?.key()?;
        KeyReason::try_from(key.kind()).ok()
    }

    /// Why the sealer or the signer refused, where that is what was wrong.
    #[php(getter)]
    pub fn get_failure(&self) -> Option<Failure> {
        Failure::of(self.refusal.as_ref()?.crypto()?)
    }

    /// What was wrong.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// What was wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl WebPushError {
    /// The crate's refusal, to be thrown, with `previous` before it: what the
    /// source of random bytes threw. A future of the ports that waits is
    /// `None`: the native ports answer at once, so it is an `Error` no call
    /// makes.
    pub(super) fn after(refusal: Option<Error>, previous: Option<Zval>) -> PhpException {
        refusal
            .map(|refusal| Self::made(refusal, previous))
            .ok_or(("the push is not written", "a port did not answer at once"))
            .unwrap_or_else(failure::unmet)
    }

    /// The same, with nothing before it.
    pub(super) fn thrown(refusal: Error) -> PhpException {
        Self::made(refusal, None)
    }

    /// The crate's refusal as an exception, as `refused_after` makes one.
    fn made(refusal: Error, previous: Option<Zval>) -> PhpException {
        refused_after(refusal, previous, |reason, refusal| Self {
            reason,
            refusal: Some(refusal),
        })
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for WebPushError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
    }
}
