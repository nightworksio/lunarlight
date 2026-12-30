//! A subscription's endpoint: the push service's URL a browser handed out.

use std::fmt;

use lunarlight_http::base::led;
use lunarlight_http::{Base, Plain};
use lunarlight_secret::{REDACTED, SecretText};

use crate::error::{Error, Kind};
use crate::service::PushService;

/// What the path of an endpoint is named where it is redacted: a browser
/// handed it over, and it names that browser to its push service.
pub(crate) const SHOWN: &str = "a push endpoint's path";

/// The most bytes of an endpoint. The push services' endpoints are well
/// under a thousand bytes, Windows' the longest; an endpoint is what a
/// browser, or whoever stands in for one, sends the application, so one
/// that is longer is refused before it is read or stored.
pub const MOST_ENDPOINT_BYTES: usize = 2048;

/// The URL a push service gave a browser for one subscription, which the
/// application posts each push to.
///
/// It comes from a stranger, and the application posts to it on its own,
/// so it is taken only where it is an `https` URL with a host, without a
/// login, which a client would send on as a credential, and without a
/// fragment, which no server is sent, of at most [`MOST_ENDPOINT_BYTES`]
/// printable ASCII characters, as `http`'s [`Base`] reads an endpoint.
/// [`service`](Self::service) says which of the push services browsers
/// subscribe through it is at, if any, and
/// [`Subscription::known`](crate::Subscription::known) refuses one at none
/// of them, so that a stranger cannot have the application post to a host
/// of their choosing; what a request may reach on the network is the
/// egress policy's.
///
/// Anyone who holds an endpoint that is not restricted to a VAPID key can
/// push to that browser, and every endpoint tells one person's browser from
/// another's, so its `Debug` shows its origin and not the rest, and its
/// text is read through [`expose`](Self::expose).
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Endpoint(Base);

impl Endpoint {
    /// The endpoint `text`, as a browser's `PushSubscription` writes it.
    ///
    /// # Errors
    ///
    /// [`Kind::Endpoint`] where it is longer than [`MOST_ENDPOINT_BYTES`],
    /// or is not an `https` URL with a host, without a login or a fragment,
    /// of printable ASCII.
    pub fn new(text: &str) -> Result<Self, Error> {
        if text.len() > MOST_ENDPOINT_BYTES {
            return Err(Error::new(Kind::Endpoint));
        }
        Base::endpoint(text, Plain::Refused)
            .map(Self)
            .map_err(|_| Error::new(Kind::Endpoint))
    }

    /// The push service's origin, which a VAPID token names as its `aud`:
    /// the scheme and the host in lower case, and the port where it is not
    /// 443.
    #[must_use]
    pub fn origin(&self) -> String {
        self.0.origin()
    }

    /// The push service's host, in lower case, for the application that
    /// posts to the services it knows alone.
    #[must_use]
    pub fn host(&self) -> String {
        let origin = self.origin();
        let authority = origin.trim_start_matches("https://");
        // An IPv6 literal is in brackets, and its colons are no port's.
        match authority.split_once(']') {
            Some((literal, _)) => format!("{literal}]"),
            None => authority.split(':').next().unwrap_or(authority).to_owned(),
        }
    }

    /// The push service it is at, by its host, at the port of `https`: one
    /// of [`PUSH_SERVICES`](crate::PUSH_SERVICES), or none.
    #[must_use]
    pub fn service(&self) -> Option<PushService> {
        let host = self.host();
        let origin = self.origin();
        // A service's endpoint names no port of its own.
        let unported = origin.strip_prefix("https://") == Some(host.as_str());
        unported.then(|| PushService::at(&host)).flatten()
    }

    /// The endpoint as it was given, to store or to send to.
    #[must_use]
    pub fn expose(&self) -> &str {
        self.0.as_str()
    }

    /// The endpoint as the URL of a request, which shows its origin and
    /// holds the rest as a secret, named [`SHOWN`].
    pub(crate) fn url(&self) -> SecretText {
        led(self.expose(), SHOWN)
    }
}

/// Shows the push service's origin, and not the path that names the
/// browser.
impl fmt::Debug for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Endpoint")
            .field("origin", &self.origin())
            .field("path", &format_args!("{REDACTED}"))
            .finish()
    }
}

#[cfg(test)]
mod tests;
