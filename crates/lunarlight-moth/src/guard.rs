//! The guards an application declares, which hold each request before any
//! route sees it: where it was sent, what a page of another origin may
//! read of its answer, and how many a client may send.

use http::header::HOST;
use http::request::Parts;
use http::uri::Authority;
use http::{HeaderMap, Uri};
use lunarlight_http::{Headers, Listening, NotHereKind};

#[cfg(feature = "limit")]
use crate::carried::Carried;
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
    /// Whether `request` was sent to where the application
    /// listens, from its own pages or from a page its CORS lets past, as
    /// [`Cors`] says.
    ///
    /// An `Origin: null` is refused, whatever `Sec-Fetch-Site` says beside
    /// it. The application's own form sends one only from a page whose
    /// `Referrer-Policy` is `no-referrer`, which no answer has unless the
    /// application chooses it. Asking `Sec-Fetch-Site` would let that form
    /// past over TLS and on this machine, and refuse it over plain HTTP to
    /// anywhere else, where no browser sends the header: one rule, of what
    /// the `Origin` names, holds everywhere alike. A session's own check in
    /// `lunarlight-session` asks it, as that one has a form's token to fall
    /// back on where the browser says nothing.
    ///
    /// # Errors
    ///
    /// [`Refusal::Misdirected`] where its `Host` names elsewhere, or
    /// another than the authority its target names, and
    /// [`Refusal::CrossOrigin`] where its `Origin` names elsewhere.
    pub(crate) fn here(&self, request: &Parts) -> Result<(), Refusal> {
        let Some(listening) = &self.listening else {
            return Ok(());
        };
        let headers = &request.headers;
        if !agrees(headers, &request.uri) {
            return Err(Refusal::Misdirected);
        }
        let Err(elsewhere) = listening.admits(&Headers::from(headers)) else {
            return Ok(());
        };
        match elsewhere.reason() {
            NotHereKind::Host => Err(Refusal::Misdirected),
            _ if self
                .cors
                .as_ref()
                .is_some_and(|cors| cors.lets_past(headers)) =>
            {
                Ok(())
            }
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
    /// limits, as [`RateLimits`] says, what is left of them held in
    /// `carried`.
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
        carried: &Carried,
    ) -> Result<(), Refusal> {
        match &self.limits {
            Some(limits) => limits.admit(asked, logs, id, Some(carried)).await,
            None => Ok(()),
        }
    }
}

/// Whether the one `Host` of `headers` names what the authority of `uri`
/// does, where it names one: the same host, in any case, and the same
/// port, the scheme's own where either names none. A request in HTTP/2
/// names where it was sent in its `:authority`, and one in HTTP/1.1 may in
/// an absolute target; a `Host` that names another is a request that says
/// two things of where it was sent, which RFC 9113 calls malformed and
/// RFC 9112 settles for the target, so it is answered as sent elsewhere.
/// A `Host` missing or sent twice is the guard of where a request was
/// sent's to refuse.
fn agrees(headers: &HeaderMap, uri: &Uri) -> bool {
    let Some(target) = uri.authority() else {
        return true;
    };
    let mut hosts = headers.get_all(HOST).iter();
    let (Some(host), None) = (hosts.next(), hosts.next()) else {
        return true;
    };
    let Some(host) = host
        .to_str()
        .ok()
        .and_then(|host| host.parse::<Authority>().ok())
    else {
        return false;
    };
    let default = match uri.scheme_str() {
        Some("https") => Some(443),
        Some("http") => Some(80),
        _ => None,
    };
    let port = |authority: &Authority| authority.port_u16().or(default);
    host.host().eq_ignore_ascii_case(target.host()) && port(&host) == port(target)
}

#[cfg(test)]
mod tests;
