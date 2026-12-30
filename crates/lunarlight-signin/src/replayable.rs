//! Sign-in at a provider with nothing kept in a store: what waits for the
//! browser to come back is sealed in the browser's own cookie.
//!
//! What makes a sign-in safe in a store makes it safe here. The state the
//! browser comes back with is held to the one in its cookie, so a sign-in
//! begun in another browser is not finished in this one; the code is redeemed
//! with the PKCE verifier only that cookie holds; and the ID token carries
//! that cookie's nonce. What a store adds is that a flow is taken once, and
//! no cookie can be: the type says so where it is named.

use std::fmt;
use std::ops::ControlFlow;
use std::time::Duration;

use http::HeaderMap;
use lunarlight_clock::{Clock, whole_second};
use lunarlight_crypto::{JwkSet, Sealer, Verifier};
use lunarlight_http::{Http, SetCookie};
use lunarlight_json::New;
use lunarlight_oauth as oauth;
use lunarlight_rand::Random;

use crate::device::{Asking, DeviceBegun};
use crate::flow::Flow;
use crate::provider::{Callback, Provider, Redirect, SignedIn};
use crate::refused::SignInRefusal;
use crate::sealed::{CookieKeys, Seal};

/// What a browser's sign-in is sealed for.
const SIGN_IN: &str = "lunarlight-signin.cookie-sign-in.v1";

/// What a device's sign-in is sealed for.
const DEVICE: &str = "lunarlight-signin.cookie-device.v1";

/// What a refusal of either cookie names.
const FLOW: &str = "flow's cookie";

/// A [`Provider`] whose sign-ins are held by the browser's own cookie, sealed
/// under the application's key: for an application that has no store that is
/// [`Current`](lunarlight_store::Current), where [`Provider::begin`] cannot
/// be used.
///
/// **A sign-in of it can be answered more than once while it lasts.** Nothing
/// here knows that it was:
///
/// - The browser's answer may be sent again with the cookie it was sent with.
///   The provider redeems a code once and has to refuse it after (RFC 6749,
///   section 4.1.2), so nobody is signed in twice by it, but each time it is
///   asked.
/// - A device's page is told how long to wait, and its cookie says when the
///   provider may be asked next. A page that sends an older cookie again is
///   not held to that. Hold the route to a rate limit where the provider's
///   own `slow_down` is not enough.
///
/// So a sign-in lasts no longer than it has to, ten minutes unless
/// [`Provider::lasts`] says, and [`SignedIn::cleared`] takes its cookie away
/// from the browser once it was answered.
///
/// The cookie opens for the provider it was sealed for alone, by its
/// endpoints, the client and where it sends the browser back to: a sign-in
/// begun at one provider is not finished at another of the application's.
#[derive(Debug, Clone)]
pub struct ReplayableProvider {
    provider: Provider,
    keys: CookieKeys,
}

impl ReplayableProvider {
    /// `provider`, its sign-ins sealed under `keys`.
    ///
    /// Its cookies are the ones the provider names, and its settings are
    /// what they are; a [`prefix`](Provider::prefix) in a store is of no use.
    #[must_use]
    pub const fn new(provider: Provider, keys: CookieKeys) -> Self {
        Self { provider, keys }
    }

    /// The provider: to revoke a token at, which asks no store.
    #[must_use]
    pub const fn provider(&self) -> &Provider {
        &self.provider
    }

    /// A sign-in begun, as [`Provider::begin`] begins one: its state, its
    /// PKCE verifier and its nonce drawn from `random`, and sealed through
    /// `sealer` in the cookie of the answer that sends the browser on.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where the client has no id or the
    /// authorization endpoint is not one a credential is sent to, and
    /// [`SignInRefusal::Unrandom`] where nothing could be drawn or sealed.
    pub async fn begin<S, R, C>(
        &self,
        sealer: &S,
        random: &R,
        clock: &C,
    ) -> Result<Redirect, SignInRefusal>
    where
        S: Sealer + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let asking = self.provider.asking(random)?;
        let flow = &self.provider.flow;
        let seal = self.seal(SIGN_IN, flow);
        let cookie = flow.begin_sealed(&seal, sealer, clock, asking.kept(), None);
        let cookie = cookie.await?;
        Ok(Redirect {
            url: asking.url,
            cookie,
        })
    }

    /// The sign-in the browser came back to, finished as
    /// [`Provider::finish`] finishes one.
    ///
    /// # Errors
    ///
    /// As [`Provider::finish`] says, but for a store's:
    /// [`SignInRefusal::NoFlow`] where the browser carries no sign-in sealed
    /// for this provider under the application's keys. A code that was
    /// redeemed before is [`SignInRefusal::Exchange`], as the provider
    /// refuses it.
    pub async fn finish<S, H, V, C>(
        &self,
        sealer: &S,
        http: &H,
        verifier: &V,
        clock: &C,
        callback: &Callback,
        keys: &JwkSet,
    ) -> Result<SignedIn, SignInRefusal>
    where
        S: Sealer + ?Sized,
        H: Http + ?Sized,
        V: Verifier,
        C: Clock,
    {
        let provider = &self.provider;
        let (token, issued) = self.redeemed(sealer, http, clock, callback).await?;
        let id_token = provider.identified(verifier, clock, keys, &token, issued);
        let id_token = id_token.await?;
        let user_info = provider.informed(http, &token, id_token.as_ref()).await?;
        Ok(SignedIn {
            id_token,
            token,
            user_info,
            cleared: provider.flow.cleared()?,
        })
    }

    /// The same, for an `OpenID` provider whose published keys `keys`
    /// fetches and keeps, as [`Provider::finish_kept`] does.
    ///
    /// # Errors
    ///
    /// As [`finish`](Self::finish) says, and for the keys as
    /// [`Provider::finish_kept`] does.
    pub async fn finish_kept<S, H, V, C>(
        &self,
        sealer: &S,
        http: &H,
        verifier: &V,
        clock: &C,
        callback: &Callback,
        keys: &oauth::ProviderKeys,
    ) -> Result<SignedIn, SignInRefusal>
    where
        S: Sealer + ?Sized,
        H: Http + ?Sized,
        V: Verifier,
        C: Clock,
    {
        let provider = &self.provider;
        let (token, issued) = self.redeemed(sealer, http, clock, callback).await?;
        let published = provider.published(http, clock, &token, keys).await?;
        let id_token = provider.identified(verifier, clock, &published, &token, issued);
        let id_token = id_token.await?;
        let user_info = provider.informed(http, &token, id_token.as_ref()).await?;
        Ok(SignedIn {
            id_token,
            token,
            user_info,
            cleared: provider.flow.cleared()?,
        })
    }

    /// A device's sign-in begun, as [`Provider::begin_device`] begins one:
    /// the device code sealed through `sealer` in the page's cookie until the
    /// codes' end.
    ///
    /// # Errors
    ///
    /// As [`Provider::begin_device`] says, but for a store's;
    /// [`SignInRefusal::Unrandom`] where nothing could be sealed; and
    /// [`SignInRefusal::Overfull`] where the provider's device code is longer
    /// than a cookie holds.
    pub async fn begin_device<S, H, C>(
        &self,
        sealer: &S,
        http: &H,
        clock: &C,
    ) -> Result<DeviceBegun, SignInRefusal>
    where
        S: Sealer + ?Sized,
        H: Http + ?Sized,
        C: Clock + ?Sized,
    {
        let (device, asking) = self.provider.asked_device(http, clock).await?;
        let flow = &self.provider.device_flow;
        let seal = self.seal(DEVICE, flow);
        let (kept, lasts) = (asking.kept(), Some(device.expires_in()));
        let cookie = flow.begin_sealed(&seal, sealer, clock, kept.members(), lasts);
        Ok(DeviceBegun::of(&device, cookie.await?))
    }

    /// Whether the person has answered the device's sign-in the page's
    /// `headers` carry, asked as [`Provider::poll_device`] asks it.
    ///
    /// # Errors
    ///
    /// As [`Provider::poll_device`] says, but for a store's:
    /// [`SignInRefusal::NoFlow`] where the page carries no device's sign-in
    /// sealed for this provider. A device code that was redeemed or refused
    /// before is refused by the provider, as [`SignInRefusal::Denied`].
    pub async fn poll_device<S, H, V, C>(
        &self,
        sealer: &S,
        http: &H,
        verifier: &V,
        clock: &C,
        headers: &HeaderMap,
        keys: &JwkSet,
    ) -> Result<ReplayablePolled, SignInRefusal>
    where
        S: Sealer + ?Sized,
        H: Http + ?Sized,
        V: Verifier,
        C: Clock,
    {
        match self.turned(sealer, http, clock, headers).await? {
            ControlFlow::Continue(pending) => Ok(pending),
            ControlFlow::Break(token) => {
                let signed_in = self.provider.on_device(http, verifier, clock, keys, token);
                Ok(ReplayablePolled::SignedIn(Box::new(signed_in.await?)))
            }
        }
    }

    /// The same, for an `OpenID` provider whose published keys `keys`
    /// fetches and keeps, as [`Provider::poll_device_kept`] does.
    ///
    /// # Errors
    ///
    /// As [`poll_device`](Self::poll_device) says, and for the keys as
    /// [`Provider::finish_kept`] does.
    pub async fn poll_device_kept<S, H, V, C>(
        &self,
        sealer: &S,
        http: &H,
        verifier: &V,
        clock: &C,
        headers: &HeaderMap,
        keys: &oauth::ProviderKeys,
    ) -> Result<ReplayablePolled, SignInRefusal>
    where
        S: Sealer + ?Sized,
        H: Http + ?Sized,
        V: Verifier,
        C: Clock,
    {
        match self.turned(sealer, http, clock, headers).await? {
            ControlFlow::Continue(pending) => Ok(pending),
            ControlFlow::Break(token) => {
                let provider = &self.provider;
                let published = provider.published(http, clock, &token, keys).await?;
                let signed_in = provider.on_device(http, verifier, clock, &published, token);
                Ok(ReplayablePolled::SignedIn(Box::new(signed_in.await?)))
            }
        }
    }

    /// The token the browser's answer is redeemed for, its state held to the
    /// one its cookie holds; and what its ID token was issued with.
    async fn redeemed<S, H, C>(
        &self,
        sealer: &S,
        http: &H,
        clock: &C,
        callback: &Callback,
    ) -> Result<(oauth::Token, crate::provider::Issued), SignInRefusal>
    where
        S: Sealer + ?Sized,
        H: Http + ?Sized,
        C: Clock,
    {
        let flow = &self.provider.flow;
        let seal = self.seal(SIGN_IN, flow);
        let record = flow.unsealed(&seal, sealer, clock, &callback.headers);
        let record = record.await?;
        self.provider.answered(http, callback, &record).await
    }

    /// The token endpoint asked for the page, where its cookie says it may
    /// be: the token it answered, or how long the page waits.
    async fn turned<S, H, C>(
        &self,
        sealer: &S,
        http: &H,
        clock: &C,
        headers: &HeaderMap,
    ) -> Result<ControlFlow<oauth::Token, ReplayablePolled>, SignInRefusal>
    where
        S: Sealer + ?Sized,
        H: Http + ?Sized,
        C: Clock,
    {
        let flow = &self.provider.device_flow;
        let seal = self.seal(DEVICE, flow);
        let record = flow.unsealed(&seal, sealer, clock, headers).await?;
        let asking = Asking::read(record.expose())?;
        let now = whole_second(clock.now());
        if let Some(interval) = asking.left(now) {
            // The cookie stands as it is. One written here could take the
            // place of a later one, which another page of the browser was
            // answered with.
            let cookie = None;
            return Ok(ControlFlow::Continue(ReplayablePolled::Pending {
                interval,
                cookie,
            }));
        }
        match self.provider.asked_whether(http, &asking, now).await? {
            ControlFlow::Break(token) => Ok(ControlFlow::Break(token)),
            ControlFlow::Continue((interval, later)) => {
                let kept = later.kept();
                let cookie = flow.reseal(&seal, sealer, clock, kept.members(), &record);
                Ok(ControlFlow::Continue(ReplayablePolled::Pending {
                    interval,
                    cookie: Some(cookie.await?),
                }))
            }
        }
    }

    /// How the cookie of `flow` is sealed for `purpose`: bound to its name
    /// and to the provider, as a list in which no two providers read alike.
    fn seal(&self, purpose: &'static str, flow: &Flow) -> Seal<'_> {
        let provider = &self.provider;
        let bound = New::Array(vec![
            New::String(flow.cookie_name()),
            New::String(provider.client.id().unwrap_or_default()),
            New::String(&provider.authorization_endpoint),
            New::String(&provider.token_endpoint),
            New::String(&provider.redirect_uri),
        ]);
        Seal {
            keys: &self.keys,
            purpose,
            bound: bound.compact(),
            what: FLOW,
        }
    }
}

/// What a device's sign-in its page's cookie holds has come to.
#[derive(Clone)]
pub enum ReplayablePolled {
    /// The person has not answered yet: the page asks again after
    /// `interval`, the provider's interval or what is left of it.
    Pending {
        /// How long the page waits before it asks again.
        interval: Duration,
        /// The cookie the answer sets, which holds when the provider may be
        /// asked next; none where it was not asked, as the page came too
        /// soon.
        cookie: Option<SetCookie>,
    },
    /// The person answered, and is signed in. Boxed, as a sign-in holds its
    /// tokens and is far larger than a wait.
    SignedIn(Box<SignedIn>),
}

/// How long the page waits, and the cookie and the sign-in as each shows
/// itself, their values redacted.
impl fmt::Debug for ReplayablePolled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pending { interval, cookie } => f
                .debug_struct("Pending")
                .field("interval", interval)
                .field("cookie", cookie)
                .finish(),
            Self::SignedIn(signed_in) => f.debug_tuple("SignedIn").field(signed_in).finish(),
        }
    }
}

#[cfg(test)]
mod tests;
