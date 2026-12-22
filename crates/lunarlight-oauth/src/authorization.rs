//! The authorization code: the URL a browser is sent to, and the code it
//! comes back with (RFC 6749, section 4.1; RFC 7636).

use lunarlight_http::Plain;
use lunarlight_http::form::{Form, Limits};
use lunarlight_secret::Secret;

use crate::address::{Tail, secure, with_query};
use crate::answer::is_code;
use crate::error::{Error, Reason};
use crate::form::{Added, Encoding, Value};
use crate::pkce::{State, Verifier};

/// What a browser is sent to the authorization endpoint with.
///
/// Its parameters are written in one order: `response_type`, `client_id`,
/// `state`, `redirect_uri`, `scope`, `code_challenge` and
/// `code_challenge_method`, then those added with [`with`](Self::with).
#[derive(Debug, Clone)]
pub struct Authorization {
    form: Added,
    added: Added,
    http: Plain,
}

impl Authorization {
    /// A request for a code for the client `client_id`, sending `state` and
    /// the challenge of `verifier`. Each is what keeps the code to the
    /// browser that asked for it, so neither is left out.
    #[must_use]
    pub fn new(client_id: &str, state: &State, verifier: &Verifier) -> Self {
        let form = Added::new()
            .plain("response_type", "code")
            .plain("client_id", client_id)
            .add("state", Value::Secret(state.secret().clone()));
        Self {
            form,
            added: Added::new(),
            http: Plain::Loopback,
        }
        .challenge(verifier)
    }

    /// It, with the challenge of `verifier` added after what is set.
    fn challenge(self, verifier: &Verifier) -> Self {
        let added = self
            .added
            .plain("code_challenge", &verifier.challenge())
            .plain("code_challenge_method", "S256");
        Self { added, ..self }
    }

    /// It, naming `uri` as where the browser comes back to. It is sent
    /// again with the code, as [`Grant::authorization_code`](crate::Grant::authorization_code)
    /// sends it.
    #[must_use]
    pub fn redirect_uri(mut self, uri: &str) -> Self {
        if uri.contains('#') {
            self.form = self.form.refused();
        }
        self.set("redirect_uri", uri)
    }

    /// It, asking for `scope`: the scopes, joined by spaces.
    #[must_use]
    pub fn scope(self, scope: &str) -> Self {
        self.set("scope", scope)
    }

    /// It, with the parameter `name` set to `value`: `OpenID` Connect's
    /// `nonce`, or one a service asks for.
    #[must_use]
    pub fn with(self, name: &str, value: &str) -> Self {
        Self {
            added: self.added.plain(name, value),
            ..self
        }
    }

    /// It, written for an authorization endpoint that may be plain `http`
    /// to any host, and not to this machine's alone.
    ///
    /// Where plain `http` to a host other than this machine is taken, it is
    /// a choice to send the credential where whoever is on the way can read
    /// it: for a service on a network the caller trusts that serves no TLS,
    /// such as one beside it on a private network or one a test starts.
    /// A login, a fragment and any other scheme are refused all the same.
    #[must_use]
    pub fn allowing_http(self) -> Self {
        Self {
            http: Plain::Allowed,
            ..self
        }
    }

    /// It, with `name` set among those written before the challenge.
    fn set(self, name: &str, value: &str) -> Self {
        Self {
            form: self.form.plain(name, value),
            ..self
        }
    }

    /// The URL of the authorization endpoint `endpoint` with its
    /// parameters, after any query it has (RFC 6749, section 3.1).
    ///
    /// It holds the state, and is handed to the browser alone.
    ///
    /// # Errors
    ///
    /// [`Reason::Url`] where `endpoint` is not one a credential may be
    /// sent to, plain `http` elsewhere than this machine among them unless
    /// [`allowing_http`](Self::allowing_http) allows it, and
    /// [`Reason::Setting`] where a value is empty, a
    /// parameter is named twice, or the redirect URI has a fragment,
    /// which RFC 6749 refuses in section 3.1.2.
    pub fn url(&self, endpoint: &str) -> Result<Secret<String>, Error> {
        let endpoint = secure(endpoint, Tail::Query, self.http)?;
        let mut form = self.form.form()?.clone();
        form.then(self.added.form()?)?;
        Ok(Secret::new(with_query(
            endpoint,
            &form.written(Encoding::Form),
        )))
    }
}

/// The most bytes of the parameters a browser comes back with that are
/// read, as they are written. A code and a state are a few hundred bytes,
/// and a server reads a request's line to a few kilobytes; this leaves room
/// for a large one and bounds what a hostile one makes this read.
pub const MOST_CALLBACK_BYTES: usize = 65_536;

/// The most parameters a browser comes back with that are read. An answer
/// holds a handful: the code, the state, the issuer, an error and what
/// describes it, and the few a service adds of its own.
pub const MOST_CALLBACK_FIELDS: usize = 64;

/// The code a browser came back with to `url`, the redirect URI with its
/// query, checked against the `state` it was sent with and, where the
/// service names itself in its answer, `issuer` (RFC 9207).
///
/// `url` is the whole URL, or the path and query the request names: what
/// follows its first `?`, up to a `#`, is read as the answer's parameters,
/// as [`Form`] reads a query. Each value is held as a secret while it is
/// read, the code and the state among them, and the code is handed on as
/// one.
///
/// # Errors
///
/// [`Reason::Malformed`] where its parameters are longer than
/// [`MOST_CALLBACK_BYTES`], more than [`MOST_CALLBACK_FIELDS`], or name one
/// twice, before any is read; [`Reason::State`] where it holds no state or
/// another; [`Reason::Issuer`] where `issuer` is given and the answer names
/// no issuer or another; [`Reason::Refused`] where it holds an `error`,
/// named by it where it is a code; and [`Reason::Malformed`] where there is
/// no code.
pub fn callback(url: &str, state: &State, issuer: Option<&str>) -> Result<Secret<String>, Error> {
    let query = url
        .split_once('?')
        .map_or("", |(_, query)| query)
        .split('#')
        .next()
        .unwrap_or_default();
    let limits = Limits::new()
        .bytes(MOST_CALLBACK_BYTES)
        .fields(MOST_CALLBACK_FIELDS);
    // Which of a name's two values is meant cannot be told, and one reader
    // of the answer would take the first and another the last.
    let form = Form::read(query.as_bytes(), limits)
        .ok()
        .filter(|form| form.repeated().is_none())
        .ok_or_else(|| Error::new(Reason::Malformed))?;
    // No name is given twice, so the first value of a name is its only one.
    let get = |wanted: &str| form.all(wanted).next().map(|value| value.expose().as_str());
    if !get("state").is_some_and(|returned| state.is(returned)) {
        return Err(Error::new(Reason::State));
    }
    if let Some(issuer) = issuer
        && get("iss") != Some(issuer)
    {
        return Err(Error::new(Reason::Issuer));
    }
    if let Some(code) = get("error") {
        return Err(Error::refused(
            None,
            is_code(code).then(|| code.to_owned()),
            None,
        ));
    }
    get("code")
        .filter(|code| !code.is_empty())
        .map(|code| Secret::named("code", code))
        .ok_or_else(|| Error::new(Reason::Malformed))
}

#[cfg(test)]
mod tests;
