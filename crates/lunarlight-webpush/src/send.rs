//! The request that pushes a message to a subscription.

use std::time::Duration;

use lunarlight_clock::Clock;
use lunarlight_crypto::vapid::{self, Claims, Subject, VapidError, VapidKey};
use lunarlight_crypto::{MOST_PUSH_BYTES, PushSealer, Signer};
use lunarlight_http::{Method, Request};
use lunarlight_secret::SecretText;

use crate::error::{Error, Kind};
use crate::message::Message;
use crate::subscription::Subscription;

/// The most bytes of a push service's answer that are read. Its status and
/// headers say all there is to know; a body, where there is one, is a line
/// of explanation, and a longer one is no answer a push service gives.
pub const MOST_ANSWER_BYTES: usize = 16 * 1024;

/// What sends pushes for one application server: its VAPID key and
/// contact, how long each token lasts, and the ports that sign each token,
/// seal each payload and tell the time each token is made at.
///
/// Its `Debug` shows the key's public half and the contact, never the
/// private key.
#[derive(Debug, Clone)]
pub struct Sender<S, P, C> {
    signer: S,
    sealer: P,
    clock: C,
    key: VapidKey,
    subject: Subject,
    lifetime: Duration,
}

impl<S: Signer, P: PushSealer, C: Clock> Sender<S, P, C> {
    /// A sender that signs with `key` through `signer`, names `subject` as
    /// who to contact, seals through `sealer` and reads the time from
    /// `clock`. Each token lasts [`vapid::LIFETIME`].
    #[must_use]
    pub const fn new(signer: S, sealer: P, clock: C, key: VapidKey, subject: Subject) -> Self {
        Self {
            signer,
            sealer,
            clock,
            key,
            subject,
            lifetime: vapid::LIFETIME,
        }
    }

    /// The sender, its tokens lasting `lifetime`: from a second to a day,
    /// which [`request`](Self::request) holds it to.
    #[must_use]
    pub const fn lasting(mut self, lifetime: Duration) -> Self {
        self.lifetime = lifetime;
        self
    }

    /// The key it signs with, whose public half a browser subscribes with.
    #[must_use]
    pub const fn key(&self) -> &VapidKey {
        &self.key
    }

    /// The request that pushes `message` to `to`: a `POST` to the
    /// endpoint with `TTL`, `Urgency`, `Topic` where the message has one,
    /// `Content-Encoding: aes128gcm` and `Content-Type:
    /// application/octet-stream` with a payload, and the VAPID
    /// `Authorization`, in that order, and the payload sealed for the
    /// browser as its body. It reads at most [`MOST_ANSWER_BYTES`] of the
    /// answer, and is not said to be repeatable: a push sent again may be
    /// shown twice.
    ///
    /// What is asked of the caller is checked before anything is sealed or
    /// signed: the time to keep the message, the length of the payload and
    /// its padding, and how long the token lasts. Then the payload is
    /// sealed, and then the token signed.
    ///
    /// # Errors
    ///
    /// [`Kind::Ttl`] past [`MOST_TTL`](crate::MOST_TTL),
    /// [`Kind::TooLong`] for a payload and padding past
    /// [`MOST_PUSH_BYTES`], [`Kind::Lifetime`] for a token asked to last
    /// less than a second or more than a day, [`Kind::Endpoint`] for an
    /// origin longer than a token names, [`Kind::Sealing`] where the sealer
    /// refuses, and [`Kind::Signing`] where the signer does.
    pub fn request<'a>(
        &'a self,
        to: &'a Subscription,
        message: &'a Message<'a>,
    ) -> impl Future<Output = Result<Request, Error>> + Send + 'a {
        self.written(to, message)
    }

    /// What [`request`](Self::request) answers, as a future of a type
    /// nobody names, which `request` promises is `Send`.
    async fn written(&self, to: &Subscription, message: &Message<'_>) -> Result<Request, Error> {
        let seconds = message.seconds()?;
        let payload = message.payload();
        let padding = message.padding();
        if payload.is_some_and(|payload| {
            payload
                .len()
                .checked_add(padding)
                .is_none_or(|length| length > MOST_PUSH_BYTES)
        }) {
            return Err(Error::new(Kind::TooLong));
        }
        let claims = Claims::new(
            &to.endpoint().origin(),
            &self.subject,
            self.clock.now(),
            self.lifetime,
        )
        .map_err(|error| match error {
            VapidError::Lifetime => Error::new(Kind::Lifetime),
            _ => Error::new(Kind::Endpoint),
        })?;
        let body = match payload {
            Some(payload) => Some(
                self.sealer
                    .seal_push(to.keys(), payload, padding)
                    .await
                    .map_err(|error| Error::refused(Kind::Sealing, error))?,
            ),
            None => None,
        };
        let token = vapid::token(&self.signer, &self.key, &claims)
            .await
            .map_err(|error| Error::refused(Kind::Signing, error))?;
        let mut request = Request::new(Method::Post, to.endpoint().url())
            .header("TTL", SecretText::plain(seconds.to_string()))
            .header("Urgency", SecretText::plain(message.urgency().name()));
        if let Some(topic) = message.topic() {
            request = request.header("Topic", SecretText::plain(topic.as_str()));
        }
        if let Some(body) = body {
            request = request
                .header("Content-Encoding", SecretText::plain("aes128gcm"))
                .header(
                    "Content-Type",
                    SecretText::plain("application/octet-stream"),
                )
                .body(body);
        }
        Ok(request
            .header(
                "Authorization",
                SecretText::secret(vapid::authorization(&token, &self.key)),
            )
            .at_most(MOST_ANSWER_BYTES))
    }
}

#[cfg(test)]
mod tests;
