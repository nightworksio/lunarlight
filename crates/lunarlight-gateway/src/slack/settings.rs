//! What a Slack session is told of how it goes on.

use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_http::{Headers, HostName};
// Where Slack's Web API is, with no `/` at its end, which the request for a
// connection goes to where the session is told nowhere else.
use lunarlight_slack::API;

use super::{DOMAIN, HELLO_WITHIN, LONGEST_LIFETIME, RENEW_BEFORE};
use crate::error::{Error, Reason};
use crate::frame::Limits;

/// Where a session asks for a connection, who it says asks, where it
/// connects, how long it waits before it asks again, and how much of a
/// frame it reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub(super) api: String,
    pub(super) agent: Option<String>,
    pub(super) domains: Vec<HostName>,
    pub(super) backoff: Backoff,
    pub(super) hello: Duration,
    pub(super) renew: Duration,
    pub(super) lasts: Duration,
    pub(super) limits: Limits,
}

impl Settings {
    /// Slack's own [`API`], asked with no `User-Agent`, connecting only under
    /// [`DOMAIN`], waiting as
    /// [`Backoff::STANDARD`], greeted within [`HELLO_WITHIN`], renewing
    /// [`RENEW_BEFORE`] a connection ends, [`LONGEST_LIFETIME`] after it began
    /// at the latest, and reading within the default
    /// [`Limits`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            api: base(API),
            agent: None,
            domains: HostName::new(DOMAIN).into_iter().collect(),
            backoff: Backoff::STANDARD,
            hello: HELLO_WITHIN,
            renew: RENEW_BEFORE,
            lasts: LONGEST_LIFETIME,
            limits: Limits::default(),
        }
    }

    /// The same, asking for a connection of the Web API at `api`, as where a
    /// proxy or a test server stands in for Slack's.
    #[must_use]
    pub fn api(self, api: &str) -> Self {
        Self {
            api: base(api),
            ..self
        }
    }

    /// The same, the request for a connection saying it is sent by `agent`
    /// in its `User-Agent`, as an app names itself in each request it sends
    /// Slack's Web API, so that Slack can tell its requests apart from
    /// others' when it looks into them.
    ///
    /// # Errors
    ///
    /// [`Reason::BadAgent`] where `agent` is empty, or holds a byte that is
    /// not printable ASCII, a space or a tab, or a space or a tab at an end:
    /// the header would not carry it as it is written.
    pub fn agent(self, agent: &str) -> Result<Self, Error> {
        if agent.is_empty() || Headers::unwritable("User-Agent", agent).is_some() {
            return Err(Error::new(Reason::BadAgent));
        }
        Ok(Self {
            agent: Some(agent.to_owned()),
            ..self
        })
    }

    /// The same, connecting under `domains` alone.
    #[must_use]
    pub fn domains(self, domains: Vec<HostName>) -> Self {
        Self { domains, ..self }
    }

    /// The same, waiting before it asks again as `backoff` says.
    #[must_use]
    pub fn backoff(self, backoff: Backoff) -> Self {
        Self { backoff, ..self }
    }

    /// The same, closing a connection Slack has not greeted within `hello`
    /// of the session connecting, and asking for another after a wait.
    #[must_use]
    pub fn hello_within(self, hello: Duration) -> Self {
        Self { hello, ..self }
    }

    /// The same, asking for the connection that is to take over `renew`
    /// before the one held ends, and never sooner than halfway through its
    /// lifetime.
    #[must_use]
    pub fn renew_before(self, renew: Duration) -> Self {
        Self { renew, ..self }
    }

    /// The same, holding a connection for `lasts` at most, however much
    /// longer Slack said it lasts, and for that long where Slack did not say:
    /// the next is asked for as before an end Slack named. Less than the
    /// shortest lifetime a session renews, ten minutes, is those ten.
    ///
    /// A host whose sockets cannot ping finds a connection that died without
    /// a word by this alone, so an app there that cannot miss an hour asks
    /// for less.
    #[must_use]
    pub fn lasts_at_most(self, lasts: Duration) -> Self {
        Self { lasts, ..self }
    }

    /// The same, reading each frame within `limits`.
    #[must_use]
    pub fn limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::new()
    }
}

/// `api` as the base a method's name is written after: with one `/` at its
/// end, whether it was written with one or not.
fn base(api: &str) -> String {
    if api.ends_with('/') {
        api.to_owned()
    } else {
        format!("{api}/")
    }
}
