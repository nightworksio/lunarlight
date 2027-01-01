//! `Lunarlight\WebPush\Sender`, which writes the request that pushes a
//! message to a subscription.

use std::time::Duration;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_crypto::vapid;
use lunarlight_crypto_native::AwsLc;
use lunarlight_crypto_rustcrypto::RustCrypto;

use super::{Message, Subscription, WebPushError};
use crate::at::At;
use crate::crypto::{Subject, VapidKey, drawing_or};
use crate::http::Request;
use crate::number::whole;
use crate::polled::at_once;
use crate::time::told;

/// What sends pushes for one application server: its VAPID key, its
/// contact, and how long each token lasts. It holds the private key, so the
/// key is reached through `key()` alone, and a dump shows how long a token
/// lasts.
#[php_class]
#[php(name = "Lunarlight\\WebPush\\Sender")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Sender {
    key: vapid::VapidKey,
    subject: vapid::Subject,
    lifetime: Duration,
}

#[php_impl]
impl Sender {
    /// The most bytes of a push service's answer that a request reads.
    const MOST_ANSWER_BYTES: usize = lunarlight_webpush::MOST_ANSWER_BYTES;

    /// A sender that signs with `key` and names `subject` as who to contact,
    /// each token lasting `Vapid::LIFETIME` seconds.
    ///
    /// # Errors
    ///
    /// An `Error` where the key or the contact was not made by the
    /// extension, which PHP never makes of a final class of it.
    #[php(sensitive(key))]
    pub fn __construct(key: &VapidKey, subject: &Subject) -> Result<Self, PhpException> {
        Ok(Self {
            key: key.held()?.clone(),
            subject: subject.held()?.clone(),
            lifetime: vapid::LIFETIME,
        })
    }

    /// The same sender, its tokens lasting `seconds`: from a second to
    /// `Vapid::MOST_LIFETIME`, which a request is held to when it is written.
    pub fn lasting(&self, seconds: i64) -> Self {
        // Fewer than none is none, which lasts less than a second.
        let seconds = u64::try_from(seconds).unwrap_or_default();
        Self {
            lifetime: Duration::from_secs(seconds),
            ..self.clone()
        }
    }

    /// How many seconds each token lasts.
    #[php(getter)]
    pub fn get_lifetime(&self) -> i64 {
        whole(self.lifetime.as_secs())
    }

    /// The key it signs with, whose public half a browser subscribes with.
    pub fn key(&self) -> VapidKey {
        VapidKey(Some(self.key.clone()))
    }

    /// The request that pushes `message` to `to`, which the caller's own
    /// client sends: a `POST` to the endpoint, all of it but its origin held
    /// as a secret, with `TTL`, `Urgency`, `Topic` where the message has one,
    /// and with a payload `Content-Encoding: aes128gcm`, `Content-Type:
    /// application/octet-stream` and the payload sealed for the browser as
    /// its body, then the VAPID `Authorization`. It reads at most
    /// `Sender::MOST_ANSWER_BYTES` of the answer.
    ///
    /// What is asked is checked before anything is sealed or signed. The
    /// payload is sealed under a key pair drawn from `random`, a
    /// `Random\Randomizer`, or from `random_bytes()` where it is left out,
    /// then the token is signed with aws-lc, made at the second `clock`
    /// tells, or PHP's own clock.
    ///
    /// # Errors
    ///
    /// A `WebPushError` of `Reason::Ttl`, `Reason::TooLong`,
    /// `Reason::Lifetime`, `Reason::Endpoint` for an origin longer than a
    /// token names, `Reason::Sealing` and `Reason::Signing`, and a
    /// `TypeError` for a randomizer or a clock of another type.
    pub fn request(
        &self,
        to: &Subscription,
        message: &Message,
        random: Option<&Zval>,
        clock: Option<&Zval>,
    ) -> Result<Request, PhpException> {
        let (clock, asked) = (At(told(clock)?), message.asked());
        let written = drawing_or(
            random,
            |drawn| {
                let (key, subject) = (self.key.clone(), self.subject.clone());
                let (signer, sealer) = (AwsLc::new(drawn), RustCrypto::new(drawn));
                let sender = lunarlight_webpush::Sender::new(signer, sealer, clock, key, subject)
                    .lasting(self.lifetime);
                // A refusal is `Some`, and a future that waits is `None`.
                let written = async { sender.request(&to.0, &asked).await.map_err(Some) };
                at_once(written, None)
            },
            WebPushError::after,
        );
        written.map(|request| Request(Some(request)))
    }
}
