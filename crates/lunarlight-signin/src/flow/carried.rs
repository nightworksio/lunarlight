//! A flow its own cookie holds, sealed, where no store keeps it.

use std::time::Duration;

use http::HeaderMap;
use lunarlight_clock::{Clock, whole_second, whole_seconds};
use lunarlight_crypto::Sealer;
use lunarlight_http::SetCookie;
use lunarlight_json::New;
use lunarlight_secret::Secret;

use super::Flow;
use crate::cookie::Presented;
use crate::link::Link;
use crate::refused::SignInRefusal;
use crate::sealed::Seal;

impl Flow {
    /// A flow begun as [`begin`](Self::begin) begins one, its record sealed
    /// into the cookie itself.
    ///
    /// # Errors
    ///
    /// As [`Seal::cookie`] says.
    pub(crate) async fn begin_sealed<S, C>(
        &self,
        seal: &Seal<'_>,
        sealer: &S,
        clock: &C,
        members: Vec<(&str, New<'_>)>,
        lasts: Option<Duration>,
    ) -> Result<SetCookie, SignInRefusal>
    where
        S: Sealer + ?Sized,
        C: Clock + ?Sized,
    {
        let lasts = lasts.unwrap_or(self.link.lasts());
        let expires = whole_second(clock.now()).saturating_add(whole_seconds(lasts));
        let record = Secret::new(Link::ending(members, expires));
        seal.cookie(sealer, &self.jar, &record, lasts).await
    }

    /// The flow whose record was `before`, sealed again with `members` in
    /// place of what it held: its end stays as it was, so that however often
    /// it is written it lasts no longer.
    ///
    /// # Errors
    ///
    /// As [`Seal::cookie`] says, and [`SignInRefusal::NoFlow`] where
    /// `before` holds no end.
    pub(crate) async fn reseal<S, C>(
        &self,
        seal: &Seal<'_>,
        sealer: &S,
        clock: &C,
        members: Vec<(&str, New<'_>)>,
        before: &Secret<String>,
    ) -> Result<SetCookie, SignInRefusal>
    where
        S: Sealer + ?Sized,
        C: Clock + ?Sized,
    {
        let expires = Link::ends(before.expose()).ok_or_else(|| self.link.missing())?;
        let left = expires.saturating_sub(whole_second(clock.now()));
        let left = Duration::from_secs(u64::try_from(left).unwrap_or_default());
        let record = Secret::new(Link::ending(members, expires));
        seal.cookie(sealer, &self.jar, &record, left).await
    }

    /// The record of the flow the browser's `headers` carry, sealed as
    /// `seal` seals one. It is read and stays: whoever sends the cookie again
    /// is answered alike until its time is up.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoFlow`] where the headers carry none, two, or one
    /// that was not sealed as this one is; and
    /// [`SignInRefusal::FlowExpired`] where its time is up.
    pub(crate) async fn unsealed<S, C>(
        &self,
        seal: &Seal<'_>,
        sealer: &S,
        clock: &C,
        headers: &HeaderMap,
    ) -> Result<Secret<String>, SignInRefusal>
    where
        S: Sealer + ?Sized,
        C: Clock + ?Sized,
    {
        let Presented::One(value) = self.jar.presented(headers) else {
            return Err(self.link.missing());
        };
        let record = seal.opened(sealer, &value).await;
        let record = record.ok_or_else(|| self.link.missing())?;
        self.link.standing(record.expose(), clock)?;
        Ok(record)
    }

    /// The name of its cookie.
    pub(crate) fn cookie_name(&self) -> &str {
        self.jar.name()
    }
}
