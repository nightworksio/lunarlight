//! The webhooks an application is sent: a route whose request is verified
//! by its vendor's scheme, of `lunarlight-webhook`'s, before its handler
//! runs.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_clock::Clock;
use lunarlight_crypto::{DynVerifier, Verifier};
use lunarlight_http::Headers;
use lunarlight_moth::{Answer, Answering, Extract, Handler, Incoming, Need, Refusal, Wiring};
use lunarlight_webhook::{DynSeen, Keys, Refused, Scheme, Seen, Sent, Verified};

use crate::refused::Unverified;

/// How the deliveries of one vendor to one route are verified: the
/// vendor's [`Scheme`], the [`Keys`] that are active now, the `crypto`
/// port that checks a signature, and the clock a signed time is judged by.
///
/// [`AppWebhooks::webhook`](crate::AppWebhooks::webhook) routes a `POST`
/// through it. The
/// body is checked as it was received, byte for byte, before any
/// extractor reads it, and a delivery that fails reaches no handler: it is
/// answered as [`Unverified`], whose answer says that it was
/// refused and never why, since what it would say to correct helps
/// whoever forged it. Why is in the application's log.
///
/// A delivery verified once may be sent again by whoever saw it, and
/// [`once`](Self::once) refuses it the second time: each delivery that is
/// verified is remembered through a [`Seen`] store, under the id its
/// vendor signed or else a digest of all it signed, before its handler
/// runs. A vendor that signs nothing that tells one delivery from another
/// cannot be held to once, and every delivery of it is refused where
/// `once` is asked; a vendor that signs a time is refused a replay after
/// that time by its scheme's tolerance alone.
///
/// Neither the keys nor the ports are shown by its `Debug`.
pub struct Webhook {
    scheme: Scheme<'static>,
    keys: Keys,
    verifier: Box<dyn DynVerifier + Send>,
    clock: Box<dyn Clock + Send>,
    origin: Option<String>,
    once: Option<Remembered>,
}

/// Where the deliveries that were verified are remembered, and for how
/// long at least.
struct Remembered {
    seen: Box<dyn DynSeen + Send>,
    kept: Duration,
}

impl Webhook {
    /// The deliveries signed under `scheme` with one of `keys`, each
    /// signature checked through `verifier`, and a signed time judged by
    /// `clock`'s now.
    ///
    /// `scheme` is one of `lunarlight_webhook::vendors`, or one made for a
    /// vendor that has none. `verifier` is the implementation of `crypto`'s
    /// port the host chose; the pure one, `lunarlight-crypto-rustcrypto`,
    /// answers every scheme.
    #[must_use]
    pub fn new(
        scheme: Scheme<'static>,
        keys: Keys,
        verifier: impl Verifier + Send + 'static,
        clock: impl Clock + Send + 'static,
    ) -> Self {
        Self {
            scheme,
            keys,
            verifier: Box::new(verifier),
            clock: Box::new(clock),
            origin: None,
            once: None,
        }
    }

    /// The same, for a vendor that signs the address it sends to as well,
    /// sending to `origin`, such as `https://hooks.example`: the address
    /// verified is it, the request's path and its query.
    ///
    /// The origin is the one the vendor was given, and not one read from
    /// the request, whose `Host` whoever sends it writes.
    #[must_use]
    pub fn sent_to(mut self, origin: impl Into<String>) -> Self {
        self.origin = Some(origin.into());
        self
    }

    /// The same, refusing a delivery that `seen` was told of before as
    /// [`Refused::Replayed`]: each delivery verified is remembered through
    /// it, for `kept` at least and never for less long than its signed time
    /// is accepted, before its handler runs.
    ///
    /// A handler that fails has to try again on its own: the vendor's next
    /// attempt of the same delivery is refused, as `Verified::once` says.
    #[must_use]
    pub fn once(mut self, seen: impl Seen + Send + 'static, kept: Duration) -> Self {
        self.once = Some(Remembered {
            seen: Box::new(seen),
            kept,
        });
        self
    }

    /// What was proven of `incoming`, or why it was refused.
    pub(crate) async fn check(&self, incoming: &Incoming) -> Result<Verified, Refused> {
        let headers = Headers::from(incoming.headers());
        let body = incoming.body();
        let verified = if let Some(origin) = &self.origin {
            let target = incoming
                .uri()
                .path_and_query()
                .map_or_else(|| incoming.uri().path(), |target| target.as_str());
            let url = format!("{}{target}", origin.trim_end_matches('/'));
            let sent = Sent::new(incoming.method().as_str(), &url);
            let checked = lunarlight_webhook::verify_sent(
                &self.verifier,
                &self.scheme,
                sent,
                &headers,
                body,
                &self.keys,
                &self.clock,
            );
            checked.await?
        } else {
            let checked = lunarlight_webhook::verify(
                &self.verifier,
                &self.scheme,
                &headers,
                body,
                &self.keys,
                &self.clock,
            );
            checked.await?
        };
        match &self.once {
            Some(remembered) => {
                let now = self.clock.now();
                let until = now.saturating_add(remembered.kept).unwrap_or(now);
                verified.once(&remembered.seen, until).await
            }
            None => Ok(verified),
        }
    }
}

/// Its vendor, whether it signs the address, and whether it remembers
/// what it verified: neither a key nor a port, and not the origin, which a
/// caller may write with a credential or a path in it by mistake.
impl fmt::Debug for Webhook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Webhook")
            .field("scheme", &self.scheme.name())
            .field("sent_to", &self.origin.is_some())
            .field(
                "once",
                &self.once.as_ref().map(|remembered| remembered.kept),
            )
            .finish_non_exhaustive()
    }
}

/// What a delivery's check proved, beside the request it was made of:
/// a type of this module's own, so that no host and no other part of the
/// application can put one beside a request that was not verified.
#[derive(Clone)]
struct Hooked(Verified);

/// What was proven of a webhook's delivery, as the handler of a route
/// [`AppWebhooks::webhook`](crate::AppWebhooks::webhook) verifies takes
/// it: by whom it was signed, when, and its id where its vendor signs one.
///
/// An application one of whose other routes takes one does not start.
#[derive(Debug, Clone)]
pub struct Delivery(pub Verified);

impl Delivery {
    /// What gives a request a verified delivery.
    fn need() -> Need {
        Need::given::<Hooked>("a webhook's verified delivery", "`AppWebhooks::webhook`")
    }
}

impl<C> Extract<C> for Delivery {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::of(Self::need())
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        let hooked = incoming.given::<Hooked>(Self::need)?;
        Ok(Self(hooked.0))
    }
}

/// The handler of a route of a webhook: `handler`, which it hands a
/// delivery `hook` verified, and none other.
pub(crate) struct Verifying<H> {
    hook: Arc<Webhook>,
    handler: Arc<H>,
}

impl<H> Verifying<H> {
    /// `handler`, behind `hook`.
    pub(crate) fn new(hook: Webhook, handler: H) -> Self {
        Self {
            hook: Arc::new(hook),
            handler: Arc::new(handler),
        }
    }
}

impl<C, Args, H> Handler<C, Args> for Verifying<H>
where
    C: Send + Sync + 'static,
    H: Handler<C, Args>,
{
    /// What `handler` takes, but the delivery it is given here, with the
    /// body whole, which the signature is checked over.
    fn wiring() -> Wiring {
        let signed = Wiring::whole_body("a webhook's signature");
        H::wiring().and(signed).giving::<Hooked>()
    }

    fn call(&self, incoming: Incoming, context: &Arc<C>) -> Answering {
        let hook = Arc::clone(&self.hook);
        let handler = Arc::clone(&self.handler);
        let context = Arc::clone(context);
        Answering::new(async move {
            match hook.check(&incoming).await {
                Ok(verified) => {
                    handler
                        .call(incoming.beside(Hooked(verified)), &context)
                        .await
                }
                Err(refused) => Refusal::from(Unverified::from(refused)).answer(),
            }
        })
    }
}

#[cfg(test)]
mod tests;
