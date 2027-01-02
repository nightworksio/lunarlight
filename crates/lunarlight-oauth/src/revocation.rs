//! A token revoked at the service that issued it (RFC 7009).

use lunarlight_http::{Request, Response};
use lunarlight_secret::Secret;

use crate::answer;
use crate::client::Client;
use crate::error::Error;
use crate::form::{Added, Encoding, Secrets, Value};
use crate::preview::Preview;
use crate::sending::Sending;

/// The request that revokes a token at a revocation endpoint (RFC 7009,
/// section 2.1): a refresh token, an access token, or one of a type an
/// extension defines.
///
/// A client revokes the tokens it was given once it has no more use for
/// them, as when its user signs out, so that none is left to be stolen.
/// Its body is the `token`, its `token_type_hint` where it gives one, any
/// other parameter, and the client's parameters last, as the URL Standard
/// writes a form; the client proves itself as it does at the token
/// endpoint. It is written as a [`Grant`](crate::Grant) is, and takes the
/// same settings. The legacy way of revoking by `GET`, for a callback a
/// browser runs (section 2.3), is not written: it sends the token in a URL.
///
/// ```
/// use lunarlight_oauth::{Client, Revocation};
/// use lunarlight_secret::Secret;
///
/// // RFC 7009, section 2.1.
/// let client = Client::basic("s6BhdRkqt3", Secret::new("gX1fBat3bV".to_owned()));
/// let request = Revocation::new(Secret::new("45ghiukldjahdnhzdauz".to_owned()))
///     .token_type_hint("refresh_token")
///     .request("https://server.example.com/revoke", &client)?;
/// assert_eq!(request.body, b"token=45ghiukldjahdnhzdauz&token_type_hint=refresh_token");
/// # Ok::<(), lunarlight_oauth::Error>(())
/// ```
#[derive(Debug, Clone)]
pub struct Revocation {
    form: Added,
    added: Added,
    sending: Sending,
}

impl Revocation {
    /// The revocation of `token`.
    #[must_use]
    pub fn new(token: Secret<String>) -> Self {
        Self {
            form: Added::new().add("token", Value::Secret(token)),
            added: Added::new(),
            sending: Sending::new(),
        }
    }

    /// It, saying what type of token it revokes, `hint`: `access_token` or
    /// `refresh_token`, or one an extension registers. The service looks
    /// for the token among every type where the hint is wrong, and may
    /// ignore it (RFC 7009, section 2.1).
    #[must_use]
    pub fn token_type_hint(self, hint: &str) -> Self {
        self.added("token_type_hint", hint)
    }

    /// It, with the parameter `name` set to `value`: one a service asks
    /// for that RFC 7009 does not define.
    #[must_use]
    pub fn with(self, name: &str, value: &str) -> Self {
        self.added(name, value)
    }

    /// It, written for an endpoint that may be plain `http` to any host, as
    /// [`Grant::allowing_http`](crate::Grant::allowing_http) says. A
    /// revocation endpoint is `https` (RFC 7009, section 2), so this is for
    /// a service on a network the caller trusts that serves no TLS.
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
    /// [`MOST_ANSWER_BYTES`](crate::MOST_ANSWER_BYTES): a refusal's body is
    /// read for its code, and a success's not at all.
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

    /// The request that revokes it at the revocation endpoint `endpoint` as
    /// `client`, whose answer [`read`](Self::read) reads. It is written as
    /// [`Grant::request`](crate::Grant::request) writes a token request: a
    /// sealed `POST` of a form that asks for JSON.
    ///
    /// # Errors
    ///
    /// [`Reason::Url`](crate::Reason::Url) where `endpoint` is not one a
    /// credential may be sent to, and
    /// [`Reason::Setting`](crate::Reason::Setting) where the token or a
    /// value is empty, a parameter is named twice, its own and the
    /// client's together, the order names one twice, or the agent cannot
    /// be sent.
    pub fn request(&self, endpoint: &str, client: &Client) -> Result<Request, Error> {
        self.written(endpoint, client, Secrets::Sent)
    }

    /// The request [`request`](Self::request) writes, with the token and
    /// the client's secret or assertion left empty, as a [`Preview`], as
    /// [`Grant::preview`](crate::Grant::preview) writes one.
    ///
    /// # Errors
    ///
    /// As [`request`](Self::request), but for an empty credential.
    pub fn preview(&self, endpoint: &str, client: &Client) -> Result<Preview, Error> {
        let written = self.written(endpoint, client, Secrets::Emptied)?;
        Ok(Preview::of(&written))
    }

    /// The request that revokes it at `endpoint` as `client`, its
    /// credentials as `secrets` says.
    fn written(&self, endpoint: &str, client: &Client, secrets: Secrets) -> Result<Request, Error> {
        self.sending.written(endpoint, client, secrets, || {
            let mut form = self.form.form()?.clone();
            form.then(self.added.form()?)?;
            form.then(&client.form()?)?;
            Ok(form)
        })
    }

    /// Whether `response` says the token is revoked, its body wiped once it
    /// is read.
    ///
    /// Any success is: the service answers `200` both for a token it
    /// revoked and for one it did not know, whose revocation is done all
    /// the same, and what the body says is not read (RFC 7009, section
    /// 2.2). Once it is, the token is never sent again.
    ///
    /// # Errors
    ///
    /// [`Reason::RateLimited`](crate::Reason::RateLimited) for `429` and
    /// [`Reason::Busy`](crate::Reason::Busy) for `503`, after which the token is still to be taken as valid and its revocation
    /// asked again (section 2.2.1); and
    /// [`Reason::Refused`](crate::Reason::Refused) for any other status
    /// that is no success, named by its code, such as
    /// `unsupported_token_type` for a service that does not revoke access
    /// tokens or `invalid_client`.
    pub fn read(response: Response) -> Result<(), Error> {
        answer::wiped(response, |response| {
            answer::failure(response).map_or(Ok(()), Err)
        })
    }
}

#[cfg(test)]
mod tests;
