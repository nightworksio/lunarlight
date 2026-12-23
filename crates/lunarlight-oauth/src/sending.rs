//! How a form is sent to an endpoint of the service: what every request
//! that carries a client's proof shares, whatever it asks for.
//!
//! A request a client makes of the service, a token request among them, is
//! a form posted to one of its endpoints, and the client proves itself the
//! same way at each (RFC 6749, section 2.3). So how it is sent is written
//! here once: the endpoint held to the rule a credential is sent by, the
//! body in an order and an encoding, the bound its answer is read within,
//! and the `User-Agent` it names.

use lunarlight_http::{Headers, Method, Plain, Request, media};
use lunarlight_secret::SecretText;

use crate::address::{Tail, secure};
use crate::client::Client;
use crate::error::{Error, Reason};
use crate::form::{Encoding, Form, Secrets, order};
use crate::token::MOST_ANSWER_BYTES;

/// How a form is sent: where its endpoint may be, the order and the
/// encoding its body is written in, the bound its answer is read within,
/// and the agent it names, with the first of these that cannot be sent.
#[derive(Debug, Clone)]
pub(crate) struct Sending {
    http: Plain,
    order: Vec<String>,
    encoding: Encoding,
    most: usize,
    agent: Option<String>,
    result: Result<(), Error>,
}

impl Sending {
    /// To an endpoint that is `https` or on this machine, in the order its
    /// parameters are given, as the URL Standard writes a form, read within
    /// [`MOST_ANSWER_BYTES`], naming no agent.
    pub(crate) const fn new() -> Self {
        Self {
            http: Plain::Loopback,
            order: Vec::new(),
            encoding: Encoding::Form,
            most: MOST_ANSWER_BYTES,
            agent: None,
            result: Ok(()),
        }
    }

    /// It, to an endpoint that may be plain `http` to any host.
    pub(crate) const fn allowing_http(mut self) -> Self {
        self.http = Plain::Allowed;
        self
    }

    /// It, writing the parameters `names` names first, in its order; or
    /// refused, where it names one twice.
    pub(crate) fn order(mut self, names: &[&str]) -> Self {
        match order(names) {
            Ok(order) => self.order = order,
            Err(error) => self.result = self.result.and(Err(error)),
        }
        self
    }

    /// It, written in `encoding`.
    pub(crate) const fn encoding(mut self, encoding: Encoding) -> Self {
        self.encoding = encoding;
        self
    }

    /// It, reading no more than `bytes` of the answer.
    pub(crate) fn within(mut self, bytes: usize) -> Self {
        self.most = self.most.min(bytes);
        self
    }

    /// It, naming `agent` as its `User-Agent`; or refused, where `http`'s
    /// [`Headers::unwritable`] refuses it or it is empty, since a
    /// `User-Agent` names at least one product (RFC 9110, section 10.1.5).
    pub(crate) fn identified(mut self, agent: &str) -> Self {
        if agent.is_empty() || Headers::unwritable("User-Agent", agent).is_some() {
            self.result = self.result.and(Err(Error::new(Reason::Setting)));
        }
        self.agent = Some(agent.to_owned());
        self
    }

    /// The request that posts the form `form` makes to `endpoint` as
    /// `client`, with its credentials as `secrets` says: sealed, since it
    /// carries credentials, asking for JSON, and with the `User-Agent`
    /// where it names one, the `Content-Type`, the `Accept` and the
    /// client's `Authorization` where it sends one, in that order. The
    /// endpoint is read first, then what cannot be sent, then the form.
    ///
    /// # Errors
    ///
    /// [`Reason::Url`] where `endpoint` is not one a credential may be sent
    /// to, and [`Reason::Setting`] where the form, the order or the agent
    /// cannot be sent, or a credential to be sent is empty.
    pub(crate) fn written(
        &self,
        endpoint: &str,
        client: &Client,
        secrets: Secrets,
        form: impl FnOnce() -> Result<Form, Error>,
    ) -> Result<Request, Error> {
        let endpoint = secure(endpoint, Tail::Query, self.http)?;
        self.result.clone()?;
        let form = form()?.with(secrets)?;
        let body = form.ordered(&self.order).written(self.encoding);
        // The credentials in the body hold the request to the hosts they
        // are bound to, as the one in its `Authorization` does itself.
        let carries = form.carried();
        let mut request = Request::new(Method::Post, SecretText::plain(endpoint));
        if let Some(agent) = &self.agent {
            request = request.identified(agent);
        }
        request = request
            .header(
                "Content-Type",
                SecretText::plain("application/x-www-form-urlencoded"),
            )
            .accepting(media::JSON)
            .at_most(self.most)
            .sealed_body(body);
        request.carries = carries;
        if let Some(authorization) = client.authorization(self.encoding, secrets)? {
            request = request.header("Authorization", authorization);
        }
        Ok(request)
    }
}
