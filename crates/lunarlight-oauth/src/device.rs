//! The device authorization grant (RFC 8628): a device that has no browser,
//! or no keyboard to type into one, asks for a code its user enters on
//! another device, and asks for its token until the user has.

use std::time::Duration;

use lunarlight_http::{Plain, Request, Response};
use lunarlight_secret::Secret;

use crate::address::{Tail, secure};
use crate::answer::{self, seconds, text};
use crate::client::Client;
use crate::error::{Error, Reason};
use crate::form::{Added, Encoding, Secrets};
use crate::grant::Grant;
use crate::preview::Preview;
use crate::sending::Sending;
use crate::token::Token;

/// The error a token endpoint answers while the user has not yet approved
/// or denied the device (RFC 8628, section 3.5).
const PENDING: &str = "authorization_pending";

/// The error a token endpoint answers to a device that asks too often
/// (RFC 8628, section 3.5).
const SLOW_DOWN: &str = "slow_down";

/// The request a device makes at the device authorization endpoint for its
/// codes (RFC 8628, section 3.1).
///
/// Its body is the client's parameters and then the `scope`, in the order
/// RFC 8628 lists them, and any other parameter after them, as the URL
/// Standard writes a form. The client proves itself as it does at the
/// token endpoint; a device's client is most often public (section 5.6),
/// and names itself by its id alone. It is written as a
/// [`Grant`] is, and takes the same settings.
///
/// ```
/// use lunarlight_oauth::{Client, DeviceAuthorization};
///
/// // RFC 8628, section 3.1.
/// let request = DeviceAuthorization::new()
///     .scope("example_scope")
///     .request("https://server.example.com/device_authorization", &Client::public("1406020730"))?;
/// assert_eq!(request.body, b"client_id=1406020730&scope=example_scope");
/// # Ok::<(), lunarlight_oauth::Error>(())
/// ```
#[derive(Debug, Clone)]
pub struct DeviceAuthorization {
    added: Added,
    sending: Sending,
}

impl DeviceAuthorization {
    /// A request that asks for no scope: the service's default.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            added: Added::new(),
            sending: Sending::new(),
        }
    }

    /// It, asking for `scope`: the scopes, joined by spaces.
    #[must_use]
    pub fn scope(self, scope: &str) -> Self {
        self.added("scope", scope)
    }

    /// It, with the parameter `name` set to `value`: one a service asks
    /// for that RFC 8628 does not define, such as the `audience` or the
    /// `resource` a token is for.
    #[must_use]
    pub fn with(self, name: &str, value: &str) -> Self {
        self.added(name, value)
    }

    /// It, written for an endpoint that may be plain `http` to any host, as
    /// [`Grant::allowing_http`](crate::Grant::allowing_http) says.
    #[must_use]
    pub fn allowing_http(self) -> Self {
        Self {
            sending: self.sending.allowing_http(),
            ..self
        }
    }

    /// It, writing its body's parameters in `names`' order, as
    /// [`Grant::order`](crate::Grant::order) says.
    #[must_use]
    pub fn order(self, names: &[&str]) -> Self {
        Self {
            sending: self.sending.order(names),
            ..self
        }
    }

    /// It, writing its body, and the client's id and secret where it sends
    /// them in HTTP Basic, in `encoding`.
    #[must_use]
    pub fn encoding(self, encoding: Encoding) -> Self {
        Self {
            sending: self.sending.encoding(encoding),
            ..self
        }
    }

    /// It, reading no more than `bytes` of the answer, nor more than
    /// [`MOST_ANSWER_BYTES`](crate::MOST_ANSWER_BYTES), which
    /// [`Device::read`] reads at most.
    #[must_use]
    pub fn within(self, bytes: usize) -> Self {
        Self {
            sending: self.sending.within(bytes),
            ..self
        }
    }

    /// It, saying who sends it by its `User-Agent`, `agent`, as
    /// [`Grant::identified`](crate::Grant::identified) says.
    #[must_use]
    pub fn identified(self, agent: &str) -> Self {
        Self {
            sending: self.sending.identified(agent),
            ..self
        }
    }

    /// It, with `name` set to `value` once.
    fn added(self, name: &str, value: &str) -> Self {
        Self {
            added: self.added.plain(name, value),
            ..self
        }
    }

    /// The request that asks the device authorization endpoint `endpoint`
    /// for a device's codes as `client`, which [`Device::read`] reads the
    /// answer to. It is written as [`Grant::request`] writes a token
    /// request: a sealed `POST` of a form that asks for JSON.
    ///
    /// # Errors
    ///
    /// [`Reason::Url`] where `endpoint` is not one a credential may be sent
    /// to, and [`Reason::Setting`] where a value is empty, a parameter is
    /// named twice, its own and the client's together, the order names one
    /// twice, or the agent cannot be sent.
    pub fn request(&self, endpoint: &str, client: &Client) -> Result<Request, Error> {
        self.written(endpoint, client, Secrets::Sent)
    }

    /// The request [`request`](Self::request) writes, with the client's
    /// secret or assertion left empty, as a [`Preview`], as
    /// [`Grant::preview`] writes one.
    ///
    /// # Errors
    ///
    /// As [`request`](Self::request), but for an empty credential.
    pub fn preview(&self, endpoint: &str, client: &Client) -> Result<Preview, Error> {
        let written = self.written(endpoint, client, Secrets::Emptied)?;
        Ok(Preview::of(&written))
    }

    /// The request that asks at `endpoint` as `client`, its credentials as
    /// `secrets` says.
    fn written(&self, endpoint: &str, client: &Client, secrets: Secrets) -> Result<Request, Error> {
        self.sending.written(endpoint, client, secrets, || {
            let mut form = client.form()?;
            form.then(self.added.form()?)?;
            Ok(form)
        })
    }
}

impl Default for DeviceAuthorization {
    fn default() -> Self {
        Self::new()
    }
}

/// What a device authorization endpoint answered (RFC 8628, section 3.2):
/// the code the device presents, the code its user enters, and where.
///
/// Each code is a [`Secret`]: the device code is presented for the user's
/// token, and whoever enters the user code first approves the device as
/// themselves (section 5.5). So is the verification URI that carries the
/// user code. The device shows the user code and the verification URI to
/// its user alone, and never the device code (section 3.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    code: Secret<String>,
    user: Secret<String>,
    uri: String,
    complete: Option<Secret<String>>,
    lasts: Duration,
    interval: Duration,
}

impl Device {
    /// How long a device waits between two requests for its token where
    /// the service did not say (RFC 8628, section 3.2).
    pub const INTERVAL: Duration = Duration::from_secs(5);

    /// The codes `response` gives, its body wiped once it is read.
    ///
    /// A success that holds an `error` and no `device_code` is a refusal,
    /// as a token endpoint's is. A member whose value is `null` is read as
    /// absent. A `verification_url` is read where there is no
    /// `verification_uri`, as some services name it so.
    ///
    /// # Errors
    ///
    /// [`Reason::RateLimited`], [`Reason::Busy`], [`Reason::Refused`] and
    /// [`Reason::TooLarge`] as [`Token::read`](crate::Token::read) answers them, since the endpoint
    /// refuses as a token endpoint does (section 3.2);
    /// [`Reason::Tokenless`] where it holds no `device_code`, or an empty
    /// one; [`Reason::Malformed`] where it is not one JSON object, each
    /// member once, with an empty or no `user_code`, no verification URI or
    /// no `expires_in`, or with a member of another type than RFC 8628
    /// gives it; and [`Reason::Url`] where a verification URI is not one a
    /// user may be sent to sign in at: `https`, or `http` to this machine.
    pub fn read(response: Response) -> Result<Self, Error> {
        Self::read_over(response, Plain::Loopback)
    }

    /// The same, taking verification URIs that are plain `http` to any
    /// host, for a service on a network the caller trusts that serves no
    /// TLS, as [`Grant::allowing_http`](crate::Grant::allowing_http) says.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read) says, but for plain `http`.
    pub fn read_allowing_http(response: Response) -> Result<Self, Error> {
        Self::read_over(response, Plain::Allowed)
    }

    /// The codes `response` gives, its URIs plain `http` where `http` says.
    fn read_over(response: Response, http: Plain) -> Result<Self, Error> {
        answer::wiped(response, |response| {
            let body = answer::body(response)?;
            Self::from_body(response.status, body, http)
        })
    }

    /// The codes `body`, answered with the success `status`, holds.
    fn from_body(status: u16, body: &[u8], http: Plain) -> Result<Self, Error> {
        let malformed = || Error::new(Reason::Malformed);
        let document = answer::object(body)?;
        let root = document.root();
        let Some(device_code) = text(&root, "device_code")? else {
            return Err(answer::missing(&root, status));
        };
        if device_code.is_empty() {
            return Err(Error::new(Reason::Tokenless));
        }
        let user_code = text(&root, "user_code")?
            .filter(|code| !code.is_empty())
            .ok_or_else(malformed)?;
        let uri = match text(&root, "verification_uri")? {
            Some(uri) => uri,
            None => text(&root, "verification_url")?.ok_or_else(malformed)?,
        };
        let uri = secure(uri, Tail::Query, http)?;
        let complete = text(&root, "verification_uri_complete")?
            .map(|complete| secure(complete, Tail::Query, http))
            .transpose()?;
        let lasts = seconds(&root, "expires_in")?.ok_or_else(malformed)?;
        let interval = seconds(&root, "interval")?
            .unwrap_or(Self::INTERVAL)
            .max(Polling::SHORTEST);
        Ok(Self {
            code: Secret::named("device_code", device_code),
            user: Secret::named("user_code", user_code),
            uri: uri.to_owned(),
            complete: complete.map(|uri| Secret::named("verification_uri_complete", uri)),
            lasts,
            interval,
        })
    }

    /// The code the device presents for its token, which its user never
    /// sees.
    #[must_use]
    pub const fn device_code(&self) -> &Secret<String> {
        &self.code
    }

    /// The code the user enters at the verification URI.
    #[must_use]
    pub const fn user_code(&self) -> &Secret<String> {
        &self.user
    }

    /// Where the user enters the user code: short, for a person to type.
    #[must_use]
    pub fn verification_uri(&self) -> &str {
        &self.uri
    }

    /// Where the user goes with the user code already in it, such as by a
    /// QR code, where the service gives one (section 3.3.1). The user code
    /// is shown beside it all the same, for the user to check against what
    /// the service shows.
    #[must_use]
    pub const fn verification_uri_complete(&self) -> Option<&Secret<String>> {
        self.complete.as_ref()
    }

    /// How long both codes last from when they were answered. A negative
    /// lifetime is none.
    #[must_use]
    pub const fn expires_in(&self) -> Duration {
        self.lasts
    }

    /// How long the device waits at least between two requests for its
    /// token: as the service said, or [`INTERVAL`](Self::INTERVAL), and
    /// [`Polling::SHORTEST`] at least.
    #[must_use]
    pub const fn interval(&self) -> Duration {
        self.interval
    }

    /// The grant that presents its device code at the token endpoint.
    #[must_use]
    pub fn grant(&self) -> Grant {
        Grant::device_code(self.code.clone())
    }

    /// The polling for its token, starting at its interval.
    #[must_use]
    pub const fn polling(&self) -> Polling {
        Polling::every(self.interval)
    }
}

/// A device asking for its token until its user has answered (RFC 8628,
/// section 3.5): how long it waits before it asks again, and how that
/// grows.
///
/// Each answer of the token endpoint is read through
/// [`read`](Self::read). One that says the user has not yet answered gives
/// no token, and the device waits its [`interval`](Self::interval) before
/// it asks again; one that says the device asks too often lengthens that
/// wait, and every one after it, by five seconds, or to the interval the
/// answer states where that is longer, as some services state one. Every other
/// refusal ends the polling, the user's denial (`access_denied`) and the
/// codes' end (`expired_token`) among them, as the RFC asks: the error
/// names its code. It reads no clock: the caller waits, and stops at the
/// codes' end, [`Device::expires_in`] after they were answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Polling {
    interval: Duration,
}

impl Polling {
    /// How much longer every wait is once the service has said the device
    /// asks too often (RFC 8628, section 3.5).
    pub const SLOWER: Duration = Duration::from_secs(5);

    /// The shortest wait between two requests, whatever the service says:
    /// an interval of none would have the device ask again at once, and
    /// on, until its codes end.
    pub const SHORTEST: Duration = Duration::from_secs(1);

    /// The polling that waits `interval` between two requests, and
    /// [`SHORTEST`](Self::SHORTEST) at least.
    #[must_use]
    pub const fn every(interval: Duration) -> Self {
        // Under a second is less than the shortest wait, which is a second.
        let interval = if interval.as_secs() == 0 {
            Self::SHORTEST
        } else {
            interval
        };
        Self { interval }
    }

    /// How long it waits between two requests now.
    #[must_use]
    pub const fn interval(&self) -> Duration {
        self.interval
    }

    /// The token `response`, the token endpoint's answer to the device's
    /// grant, gives; or none, where the user has not yet answered, and the
    /// device waits its [`interval`](Self::interval) before it asks again.
    /// Its body is wiped once it is read.
    ///
    /// # Errors
    ///
    /// As [`Token::read`](crate::Token::read) answers, but for a refusal
    /// named `authorization_pending` or `slow_down`, which are waits.
    /// [`Reason::RateLimited`] and [`Reason::Busy`] are waits the caller
    /// chooses, by [`Error::retry_after`] where the service said.
    pub fn read(&mut self, response: Response) -> Result<Option<Token>, Error> {
        answer::wiped(response, |response| {
            let error = match Token::answered(response) {
                Ok(token) => return Ok(Some(token)),
                Err(error) => error,
            };
            match error.code() {
                Some(PENDING) => {}
                Some(SLOW_DOWN) => {
                    let slower = self.interval.saturating_add(Self::SLOWER);
                    self.interval = stated(response).map_or(slower, |stated| stated.max(slower));
                }
                _ => return Err(error),
            }
            Ok(None)
        })
    }

    /// It, after a request that had no answer for the time the caller
    /// allowed, which the device asks less often after (RFC 8628, section
    /// 3.5): every wait is twice as long. How long it waits now.
    pub fn timed_out(&mut self) -> Duration {
        self.interval = self.interval.saturating_mul(2);
        self.interval
    }
}

/// The interval the refusal `response` states, where it states one as a
/// whole number of seconds.
fn stated(response: &Response) -> Option<Duration> {
    let body = response.body.as_deref()?;
    let document = answer::object(body).ok()?;
    seconds(&document.root(), "interval").ok().flatten()
}

#[cfg(test)]
mod tests;
