//! The guards an application declares, which hold each request before any
//! route sees it: where it was sent, what a page of another origin may
//! read of its answer, and how many a client may send.

use http::HeaderMap;
use http::request::Parts;
use lunarlight_http::{Headers, Listening, NotHereKind};

use crate::cors::{Cors, Crossing};
#[cfg(feature = "limit")]
use crate::ids::RequestId;
#[cfg(feature = "limit")]
use crate::limit::{Asked, RateLimits};
#[cfg(feature = "limit")]
use crate::log::Logs;
use crate::refusal::Refusal;

/// The guards of an application, each off until it declares it.
#[derive(Default)]
pub(crate) struct Guards {
    /// Where it listens: the names a request's `Host` and `Origin` may
    /// name.
    pub(crate) listening: Option<Listening>,
    /// Which pages of other origins may read its answers.
    pub(crate) cors: Option<Cors>,
    /// The limits a request is held to.
    #[cfg(feature = "limit")]
    pub(crate) limits: Option<RateLimits>,
}

impl Guards {
    /// Whether a request with `headers` was sent to where the application
    /// listens, from its own pages or from a page its CORS lets past, as
    /// [`Cors`] says.
    ///
    /// # Errors
    ///
    /// [`Refusal::Misdirected`] where its `Host` names elsewhere, and
    /// [`Refusal::CrossOrigin`] where its `Origin` does.
    pub(crate) fn here(&self, headers: &HeaderMap) -> Result<(), Refusal> {
        let Some(listening) = &self.listening else {
            return Ok(());
        };
        let Err(elsewhere) = listening.admits(&Headers::from(headers)) else {
            return Ok(());
        };
        match elsewhere.reason() {
            NotHereKind::Host => Err(Refusal::Misdirected),
            _ if self.cors.as_ref().is_some_and(|cors| cors.lets_past(headers)) => Ok(()),
            _ => Err(Refusal::CrossOrigin),
        }
    }

    /// What its CORS makes of `request`, where it has one.
    pub(crate) fn crossing(&self, request: &Parts) -> Option<Crossing> {
        self.cors.as_ref().map(|cors| cors.crossing(request))
    }

    /// The subjects `request` is to its rate limits.
    #[cfg(feature = "limit")]
    pub(crate) fn asked(&self, request: &Parts) -> Asked {
        self.limits
            .as_ref()
            .map(|limits| limits.asked(request))
            .unwrap_or_default()
    }

    /// Holds the request that `asked` says is each subject to the rate
    /// limits, as [`RateLimits`] says.
    ///
    /// # Errors
    ///
    /// The refusal of a limit that refused it, or that could not be kept.
    #[cfg(feature = "limit")]
    pub(crate) async fn limit(
        &self,
        asked: &Asked,
        logs: &Logs,
        id: Option<&RequestId>,
    ) -> Result<(), Refusal> {
        match &self.limits {
            Some(limits) => limits.admit(asked, logs, id).await,
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
