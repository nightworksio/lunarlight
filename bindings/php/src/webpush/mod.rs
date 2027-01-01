//! `Lunarlight\WebPush\…`: a Web Push message as the whole request a push
//! service takes, and the push service's answer read, over the crate.
//!
//! An endpoint is a capability to push to one person's browser, and the
//! `auth` secret and the VAPID key are credentials, so each is reached
//! through a method alone, a dump shows none of them, and every parameter
//! that takes one as a string is a `SensitiveParameter`. The payload may
//! say anything, so it is held the same way. A request is `http`'s, which
//! holds the endpoint's path and the `Authorization` as secrets, and the
//! caller's own client sends it; an answer is read from `http`'s response.
//!
//! The token is signed with aws-lc, which answers at once, and the payload
//! sealed with `RustCrypto` under a key pair drawn from the
//! `Random\Randomizer` the caller hands over, or from PHP's own
//! `random_bytes()`. The token is made at the time the clock the caller
//! hands over tells, or PHP's own.

mod answer;
mod endpoint;
mod error;
mod message;
mod send;
mod service;

use ext_php_rs::builders::ModuleBuilder;

use crate::identity::Classes;

pub(crate) use answer::{Answer, AnswerKind};
pub(crate) use endpoint::{Endpoint, Subscription};
pub(crate) use error::{Reason, WebPushError};
pub(crate) use message::{Message, Topic, Urgency};
pub(crate) use send::Sender;
pub(crate) use service::PushService;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Reason>()
        .enumeration::<Urgency>()
        .enumeration::<AnswerKind>()
        .enumeration::<PushService>()
        .identity_class::<WebPushError>()
        .identity_class::<Endpoint>()
        .identity_class::<Subscription>()
        .identity_class::<Topic>()
        .identity_class::<Message>()
        .identity_class::<Sender>()
        .identity_class::<Answer>()
}
