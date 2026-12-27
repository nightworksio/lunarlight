//! Sign-in on a device that has no browser of its own (RFC 8628), through
//! `lunarlight-oauth`.
//!
//! A television's page, a kiosk or a terminal shows a short code, and the
//! person enters it at the provider on their phone. The application asks
//! the provider for the codes, keeps the device code in the store under a
//! token the page's cookie names, and shows the page the user code alone.
//! The page then asks the application, again and again, whether the
//! person has answered; the application asks the provider no more often
//! than the provider allows, however often the page asks, and takes the
//! flow once the provider answers with a token or a refusal, so that a
//! device code is exchanged once.

use std::fmt;
use std::ops::ControlFlow;
use std::time::Duration;

use http::HeaderMap;
use lunarlight_clock::{Clock, whole_second, whole_seconds};
use lunarlight_crypto::{JwkSet, Verifier};
use lunarlight_http::{Http, SetCookie};
use lunarlight_json::New;
use lunarlight_oauth as oauth;
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use lunarlight_store::{Current, Kv};

use crate::flow::Flow;
use crate::kept::Record;
use crate::provider::{Provider, SignedIn};
use crate::refused::SignInRefusal;

/// The cookie that names a device's sign-in in its page unless the
/// application names another.
pub const DEVICE_COOKIE: &str = "__Host-device";

impl Provider {
    /// It, naming a device's sign-in in its page by the cookie `name`.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `name` is not a token.
    pub fn device_cookie(mut self, name: &str) -> Result<Self, SignInRefusal> {
        self.device_flow = self.device_flow.cookie(name)?;
        Ok(self)
    }

    /// A device's sign-in begun: its codes asked of the provider's device
    /// authorization endpoint through `http`, the device code kept in
    /// `kv` until the codes' end under a token drawn from `random`, and
    /// what the page shows, with the cookie that names the sign-in.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where no device authorization endpoint is
    /// named or it is not one a credential is sent to;
    /// [`SignInRefusal::Unreachable`] and [`SignInRefusal::Exchange`] where it
    /// answered with no codes; [`SignInRefusal::Unrandom`] where no token
    /// could be drawn; and [`SignInRefusal::Store`] where the store did not
    /// answer.
    pub async fn begin_device<K, H, R, C>(
        &self,
        kv: &K,
        http: &H,
        random: &R,
        clock: &C,
    ) -> Result<DeviceBegun, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        H: Http + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let setting = || SignInRefusal::Setting {
            what: "provider's device authorization endpoint",
        };
        let endpoint = self.device_endpoint.as_deref().ok_or_else(setting)?;
        let mut asked = oauth::DeviceAuthorization::new();
        if let Some(scope) = self.asked_scope() {
            asked = asked.scope(&scope);
        }
        let request = asked
            .request(endpoint, &self.client)
            .map_err(|_| setting())?;
        let response = http
            .send(request)
            .await
            .map_err(|_| SignInRefusal::Unreachable)?;
        let device = oauth::Device::read(response).map_err(|error| SignInRefusal::Exchange {
            reason: error.reason(),
        })?;
        let now = whole_second(clock.now());
        let interval = whole_seconds(device.interval());
        let (every, next) = (
            interval.to_string(),
            now.saturating_add(interval).to_string(),
        );
        let members = record(device.device_code(), &every, &next);
        let cookie = self
            .device_flow
            .begin(kv, random, clock, members, Some(device.expires_in()))
            .await?;
        Ok(DeviceBegun {
            user_code: device.user_code().clone(),
            verification_uri: device.verification_uri().to_owned(),
            verification_uri_complete: device.verification_uri_complete().cloned(),
            interval: device.interval(),
            cookie,
        })
    }

    /// Whether the person has answered the device's sign-in the page's
    /// `headers` name: the provider's token endpoint asked through `http`,
    /// unless the provider's interval has not passed since it was last
    /// asked, or another page took this turn to ask it, and, once it
    /// answers with a token, the ID token checked
    /// against `keys` through `verifier` at the time `clock` reads, as a
    /// sign-in through the browser's is, but for its nonce, which a device
    /// has none of.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoFlow`] and [`SignInRefusal::FlowExpired`] where the
    /// page names no device's sign-in that stands, answered already among
    /// them; [`SignInRefusal::Denied`] where the person refused or the codes
    /// ran out; [`SignInRefusal::Unreachable`] and [`SignInRefusal::Exchange`]
    /// where the token endpoint answered with neither a token nor a wait;
    /// [`SignInRefusal::NoIdToken`] and [`SignInRefusal::IdToken`] as
    /// [`Provider::finish`] says; and [`SignInRefusal::Store`] where the
    /// store did not answer.
    pub async fn poll_device<K, H, V, C>(
        &self,
        kv: &K,
        http: &H,
        verifier: &V,
        clock: &C,
        headers: &HeaderMap,
        keys: &JwkSet,
    ) -> Result<Polled, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        H: Http + ?Sized,
        V: Verifier,
        C: Clock,
    {
        match self.turned(kv, http, clock, headers).await? {
            ControlFlow::Continue(interval) => Ok(Polled::Pending { interval }),
            ControlFlow::Break(token) => self.on_device(verifier, clock, keys, token).await,
        }
    }

    /// The same, for an `OpenID` provider whose published keys `keys`
    /// fetches and keeps, as [`finish_kept`](Self::finish_kept) finishes a
    /// browser's sign-in.
    ///
    /// # Errors
    ///
    /// As [`poll_device`](Self::poll_device) says, and for the keys as
    /// [`finish_kept`](Self::finish_kept) does.
    pub async fn poll_device_kept<K, H, V, C>(
        &self,
        kv: &K,
        http: &H,
        verifier: &V,
        clock: &C,
        headers: &HeaderMap,
        keys: &oauth::ProviderKeys,
    ) -> Result<Polled, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        H: Http + ?Sized,
        V: Verifier,
        C: Clock,
    {
        match self.turned(kv, http, clock, headers).await? {
            ControlFlow::Continue(interval) => Ok(Polled::Pending { interval }),
            ControlFlow::Break(token) => {
                let published = self.published(http, clock, &token, keys).await?;
                self.on_device(verifier, clock, &published, token).await
            }
        }
    }

    /// A device's sign-in finished with `token`, its ID token checked
    /// against `keys`.
    async fn on_device<V: Verifier, C: Clock>(
        &self,
        verifier: &V,
        clock: &C,
        keys: &JwkSet,
        token: oauth::Token,
    ) -> Result<Polled, SignInRefusal> {
        let id_token = self
            .identified(verifier, clock, keys, &token, (None, None))
            .await?;
        Ok(Polled::SignedIn(Box::new(SignedIn {
            token,
            id_token,
            cleared: self.device_flow.cleared()?,
        })))
    }

    /// The page's turn to ask the token endpoint: the token it answered,
    /// which ends the flow, or how long the page waits before it asks
    /// again.
    async fn turned<K, H, C>(
        &self,
        kv: &K,
        http: &H,
        clock: &C,
        headers: &HeaderMap,
    ) -> Result<ControlFlow<oauth::Token, Duration>, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        H: Http + ?Sized,
        C: Clock,
    {
        let held = self.device_flow.hold(kv, clock, headers).await?;
        let (code, interval, next) = {
            let record = Record::read(held.record()).ok_or(SignInRefusal::NoFlow)?;
            (
                Secret::new(
                    record
                        .text("device_code")
                        .ok_or(SignInRefusal::NoFlow)?
                        .to_owned(),
                ),
                record.number("interval").ok_or(SignInRefusal::NoFlow)?,
                record.number("next").ok_or(SignInRefusal::NoFlow)?,
            )
        };
        let seconds =
            |seconds: i64| Duration::from_secs(u64::try_from(seconds).unwrap_or_default());
        let now = whole_second(clock.now());
        // A page that asks before the provider's interval has passed is
        // told how much of it is left, and the provider is not asked.
        if now < next {
            return Ok(ControlFlow::Continue(seconds(next.saturating_sub(now))));
        }
        // The turn is claimed before the provider is asked: the next time
        // it may be asked is written first, against the flow as it was
        // read. Of two pages that ask at once, one claims it and asks, and
        // the other is told to wait the interval out, so the provider is
        // asked no more often than it allows and the token it answers the
        // one with is not lost to the other's write.
        let every = interval.to_string();
        let claimed = now.saturating_add(interval).to_string();
        let Some(held) = Flow::rewrite(kv, held, record(&code, &every, &claimed)).await? else {
            return Ok(ControlFlow::Continue(seconds(interval)));
        };
        let mut polling = oauth::Polling::every(seconds(interval));
        let response = self
            .sent(http, &oauth::Grant::device_code(code.clone()))
            .await?;
        let wait = match polling.read(response) {
            Ok(None) => polling.interval(),
            Err(error) if error.reason() == oauth::Reason::Busy => {
                let waited = polling.timed_out();
                error
                    .retry_after()
                    .map_or(waited, |asked| asked.max(waited))
            }
            Ok(Some(token)) => {
                Flow::end(kv, &held).await?;
                return Ok(ControlFlow::Break(token));
            }
            Err(error) => {
                Flow::end(kv, &held).await?;
                return Err(match error.reason() {
                    oauth::Reason::Refused => SignInRefusal::Denied {
                        code: error.code().map(str::to_owned),
                    },
                    reason => SignInRefusal::Exchange { reason },
                });
            }
        };
        let (every, next) = (
            whole_seconds(polling.interval()).to_string(),
            now.saturating_add(whole_seconds(wait)).to_string(),
        );
        // Written against what the claim wrote, which no other page passes
        // before the claim's interval is out. One that did, asking after it
        // as this one waited on the provider, holds the turn, and what it
        // wrote stands.
        Flow::rewrite(kv, held, record(&code, &every, &next)).await?;
        Ok(ControlFlow::Continue(wait))
    }
}

/// What a device's sign-in keeps: its device code, the provider's interval
/// and the instant it may next be asked, each in whole seconds.
fn record<'a>(code: &'a Secret<String>, every: &'a str, next: &'a str) -> Vec<(&'a str, New<'a>)> {
    vec![
        ("device_code", New::String(code.expose())),
        ("interval", New::Number(every)),
        ("next", New::Number(next)),
    ]
}

/// A device's sign-in begun: what its page shows the person, and the
/// cookie that names the sign-in.
///
/// The device code is not here: it is kept in the store, and nobody sees
/// it. The user code is a secret, as whoever enters it first signs the
/// device in as themselves, and is shown to the person at the device
/// alone.
#[derive(Clone)]
pub struct DeviceBegun {
    user_code: Secret<String>,
    verification_uri: String,
    verification_uri_complete: Option<Secret<String>>,
    interval: Duration,
    cookie: SetCookie,
}

/// Where the person enters the code, how often the page asks, and the
/// cookie as it shows itself, its value redacted; neither code.
impl fmt::Debug for DeviceBegun {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceBegun")
            .field("verification_uri", &self.verification_uri)
            .field("interval", &self.interval)
            .field("cookie", &self.cookie)
            .finish_non_exhaustive()
    }
}

impl DeviceBegun {
    /// The code the person enters at the verification URI.
    #[must_use]
    pub const fn user_code(&self) -> &Secret<String> {
        &self.user_code
    }

    /// Where the person enters the code.
    #[must_use]
    pub fn verification_uri(&self) -> &str {
        &self.verification_uri
    }

    /// Where the person goes with the code already in it, such as by a QR
    /// code, where the provider gives one.
    #[must_use]
    pub const fn verification_uri_complete(&self) -> Option<&Secret<String>> {
        self.verification_uri_complete.as_ref()
    }

    /// How long the page waits between two questions whether the person
    /// has answered.
    #[must_use]
    pub const fn interval(&self) -> Duration {
        self.interval
    }

    /// The cookie that names the sign-in in the page.
    #[must_use]
    pub const fn cookie(&self) -> &SetCookie {
        &self.cookie
    }
}

/// What a device's sign-in has come to.
#[derive(Debug, Clone)]
pub enum Polled {
    /// The person has not answered yet: the page asks again after
    /// `interval`, the provider's interval or what is left of it.
    Pending {
        /// How long the page waits before it asks again.
        interval: Duration,
    },
    /// The person answered, and is signed in. Boxed, as a sign-in holds
    /// its tokens and is far larger than a wait.
    SignedIn(Box<SignedIn>),
}

#[cfg(test)]
mod tests;
