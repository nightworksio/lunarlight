//! The authorization code: the URL a browser is sent to, and the code it
//! comes back with (RFC 6749, section 4.1; RFC 7636).

use lunarlight_http::Plain;
use lunarlight_secret::Secret;
use lunarlight_slack::is_code;

use crate::address::{Tail, secure, with_query};
use crate::error::{Error, Reason};
use crate::form::{Encoding, Form, Value};
use crate::pkce::{State, Verifier};

/// What a browser is sent to the authorization endpoint with.
///
/// Its parameters are written in one order: `response_type`, `client_id`,
/// `state`, `redirect_uri`, `scope`, `code_challenge` and
/// `code_challenge_method`, then those added with [`with`](Self::with).
#[derive(Debug, Clone)]
pub struct Authorization {
    form: Form,
    added: Form,
    http: Plain,
    result: Result<(), Error>,
}

impl Authorization {
    /// A request for a code for the client `client_id`, sending `state` and
    /// the challenge of `verifier`. Each is what keeps the code to the
    /// browser that asked for it, so neither is left out.
    #[must_use]
    pub fn new(client_id: &str, state: &State, verifier: &Verifier) -> Self {
        let mut form = Form::default();
        let result = form
            .plain("response_type", "code")
            .and_then(|()| form.plain("client_id", client_id))
            .and_then(|()| form.secret("state", state.secret()));
        Self {
            form,
            added: Form::default(),
            http: Plain::Loopback,
            result,
        }
        .challenge(verifier)
    }

    /// It, with the challenge of `verifier` added after what is set.
    fn challenge(mut self, verifier: &Verifier) -> Self {
        self.result = self.result.and_then(|()| {
            self.added.plain("code_challenge", &verifier.challenge())?;
            self.added.plain("code_challenge_method", "S256")
        });
        self
    }

    /// It, naming `uri` as where the browser comes back to. It is sent
    /// again with the code, as [`Grant::authorization_code`](crate::Grant::authorization_code)
    /// sends it.
    #[must_use]
    pub fn redirect_uri(mut self, uri: &str) -> Self {
        if uri.contains('#') {
            self.result = Err(Error::new(Reason::Setting));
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
    pub fn with(mut self, name: &str, value: &str) -> Self {
        self.result = self
            .result
            .and_then(|()| self.added.add(name, Value::Plain(value.to_owned())));
        self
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
    fn set(mut self, name: &str, value: &str) -> Self {
        self.result = self.result.and_then(|()| self.form.plain(name, value));
        self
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
        self.result.clone()?;
        let mut form = self.form.clone();
        form.then(&self.added)?;
        Ok(Secret::new(with_query(
            endpoint,
            &form.written(Encoding::Form),
        )))
    }
}

/// The code a browser came back with to `url`, the redirect URI with its
/// query, checked against the `state` it was sent with and, where the
/// service names itself in its answer, `issuer` (RFC 9207).
///
/// `url` is the whole URL, or the path and query the request names: what
/// follows its first `?`, up to a `#`, is read as the answer's parameters.
///
/// # Errors
///
/// [`Reason::State`] where it holds no state or another; [`Reason::Issuer`]
/// where `issuer` is given and the answer names no issuer or another;
/// [`Reason::Refused`] where it holds an `error`, named by it where it is
/// a code; and [`Reason::Malformed`] where a parameter is named twice or
/// there is no code.
pub fn callback(url: &str, state: &State, issuer: Option<&str>) -> Result<Secret<String>, Error> {
    let query = url
        .split_once('?')
        .map_or("", |(_, query)| query)
        .split('#')
        .next()
        .unwrap_or_default();
    let pairs: Vec<(String, String)> = form_urlencoded::parse(query.as_bytes())
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect();
    let mut found: Vec<&str> = Vec::new();
    for (name, _) in &pairs {
        if found.contains(&name.as_str()) {
            return Err(Error::new(Reason::Malformed));
        }
        found.push(name);
    }
    let get = |wanted: &str| {
        pairs
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, value)| value.as_str())
    };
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
