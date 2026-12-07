//! A token request, as a value: the grant it presents, written for the
//! token endpoint the caller names.

use lunarlight_http::{Method, Plain, Request, media};
use lunarlight_secret::{Secret, SecretText};

use crate::address::{Tail, secure};
use crate::client::Client;
use crate::error::Error;
use crate::form::{Form, Value};
use crate::pkce::Verifier;
use crate::token::MOST_ANSWER_BYTES;

/// The grant a JWT is presented as (RFC 7523, section 2.1).
pub const JWT_BEARER: &str = "urn:ietf:params:oauth:grant-type:jwt-bearer";

/// The grant one token is exchanged for another by (RFC 8693, section
/// 2.1).
pub const TOKEN_EXCHANGE: &str = "urn:ietf:params:oauth:grant-type:token-exchange";

/// The types of token a token exchange names (RFC 8693, section 3).
pub mod token_type {
    /// An OAuth 2.0 access token.
    pub const ACCESS_TOKEN: &str = "urn:ietf:params:oauth:token-type:access_token";
    /// An OAuth 2.0 refresh token.
    pub const REFRESH_TOKEN: &str = "urn:ietf:params:oauth:token-type:refresh_token";
    /// An `OpenID` Connect ID token.
    pub const ID_TOKEN: &str = "urn:ietf:params:oauth:token-type:id_token";
    /// A SAML 1.1 assertion, in base64url.
    pub const SAML1: &str = "urn:ietf:params:oauth:token-type:saml1";
    /// A SAML 2.0 assertion, in base64url.
    pub const SAML2: &str = "urn:ietf:params:oauth:token-type:saml2";
    /// A JWT, such as the token a CI job is given for a federated
    /// credential.
    pub const JWT: &str = "urn:ietf:params:oauth:token-type:jwt";
}

/// What a token exchange presents and asks for (RFC 8693, section 2.1).
///
/// A CI job's own token, exchanged at a security token service for an
/// access token that a workload identity provider trusts it for, is one:
/// its subject is the job's JWT, of the type [`token_type::JWT`], and its
/// audience the provider.
#[derive(Debug, Clone)]
pub struct Exchange {
    form: Form,
    result: Result<(), Error>,
}

impl Exchange {
    /// An exchange of `subject`, a token of the type `subject_type`.
    #[must_use]
    pub fn new(subject: Secret<String>, subject_type: &str) -> Self {
        let mut subjects = Form::default();
        let result = subjects
            .add("subject_token", Value::Secret(subject))
            .and_then(|()| subjects.plain("subject_token_type", subject_type));
        Self {
            form: subjects,
            result,
        }
    }

    /// It, presenting `actor`, of the type `actor_type`, as the party that
    /// acts for the subject.
    #[must_use]
    pub fn actor(mut self, actor: Secret<String>, actor_type: &str) -> Self {
        self.result = self.result.and_then(|()| {
            self.form.add("actor_token", Value::Secret(actor))?;
            self.form.plain("actor_token_type", actor_type)
        });
        self
    }

    /// The parameters it sends, in the order RFC 8693 lists them, after
    /// the `resource`, `audience`, `scope` and `requested_token_type` a
    /// grant sends first.
    fn form(&self) -> Result<Form, Error> {
        self.result.clone()?;
        Ok(self.form.clone())
    }
}

/// A grant presented at a token endpoint, with the parameters it adds.
///
/// Each constructor names a grant RFC 6749 or its extensions define; one
/// they do not is [`extension`](Self::extension) with its own parameters.
/// What is wrong with a value is answered by
/// [`request`](Self::request), which writes it.
#[derive(Debug, Clone)]
pub struct Grant {
    form: Form,
    exchange: Option<Exchange>,
    added: Form,
    http: Plain,
    result: Result<(), Error>,
}

impl Grant {
    /// A grant of the type `grant_type`, with `fields` after it.
    fn of(grant_type: &str, fields: &[(&str, Value)]) -> Self {
        let mut form = Form::default();
        let result = form.plain("grant_type", grant_type).and_then(|()| {
            fields
                .iter()
                .try_for_each(|(name, value)| form.add(name, value.clone()))
        });
        Self {
            form,
            exchange: None,
            added: Form::default(),
            http: Plain::Loopback,
            result,
        }
    }

    /// The client credentials grant: a token for the client itself (RFC
    /// 6749, section 4.4).
    #[must_use]
    pub fn client_credentials() -> Self {
        Self::of("client_credentials", &[])
    }

    /// A refresh token, for a new access token (RFC 6749, section 6).
    #[must_use]
    pub fn refresh(token: Secret<String>) -> Self {
        Self::of("refresh_token", &[("refresh_token", Value::Secret(token))])
    }

    /// A JWT presented as the grant itself (RFC 7523, section 2.1), such as
    /// a service account's signed [`Assertion`](crate::Assertion).
    #[must_use]
    pub fn jwt_bearer(assertion: Secret<String>) -> Self {
        Self::of(JWT_BEARER, &[("assertion", Value::Secret(assertion))])
    }

    /// The code a browser came back with (RFC 6749, section 4.1.3), with
    /// the `redirect_uri` the authorization request sent, where it sent
    /// one, and the verifier whose challenge it sent (RFC 7636, section
    /// 4.5).
    #[must_use]
    pub fn authorization_code(
        code: Secret<String>,
        redirect_uri: Option<&str>,
        verifier: Option<&Verifier>,
    ) -> Self {
        let mut fields = vec![("code", Value::Secret(code))];
        if let Some(uri) = redirect_uri {
            fields.push(("redirect_uri", Value::Plain(uri.to_owned())));
        }
        if let Some(verifier) = verifier {
            fields.push(("code_verifier", Value::Secret(verifier.secret().clone())));
        }
        Self::of("authorization_code", &fields)
    }

    /// A token exchange (RFC 8693, section 2.1).
    #[must_use]
    pub fn token_exchange(exchange: Exchange) -> Self {
        Self {
            exchange: Some(exchange),
            ..Self::of(TOKEN_EXCHANGE, &[])
        }
    }

    /// A grant of a type no constructor here names, such as a device code
    /// (RFC 8628), its parameters added with [`with`](Self::with).
    #[must_use]
    pub fn extension(grant_type: &str) -> Self {
        Self::of(grant_type, &[])
    }

    /// It, asking for a token for the resource `uri`; a token exchange
    /// may name several (RFC 8693, section 2.1; RFC 8707).
    #[must_use]
    pub fn resource(self, uri: &str) -> Self {
        self.again("resource", uri)
    }

    /// It, asking for a token for `audience`; a token exchange may name
    /// several (RFC 8693, section 2.1).
    #[must_use]
    pub fn audience(self, audience: &str) -> Self {
        self.again("audience", audience)
    }

    /// It, asking for `scope`: the scopes, joined by spaces.
    #[must_use]
    pub fn scope(self, scope: &str) -> Self {
        self.added("scope", Value::Plain(scope.to_owned()))
    }

    /// It, asking for a token of `token_type` (RFC 8693, section 2.1).
    #[must_use]
    pub fn requested_token_type(self, token_type: &str) -> Self {
        self.added("requested_token_type", Value::Plain(token_type.to_owned()))
    }

    /// It, with the parameter `name` set to `value`: one a service asks
    /// for that OAuth does not define.
    #[must_use]
    pub fn with(self, name: &str, value: &str) -> Self {
        self.added(name, Value::Plain(value.to_owned()))
    }

    /// It, with the parameter `name` set to the credential `value`, which
    /// is shown nowhere.
    #[must_use]
    pub fn with_secret(self, name: &str, value: Secret<String>) -> Self {
        self.added(name, Value::Secret(value))
    }

    /// It, written for a token endpoint that may be plain `http` to any
    /// host, and not to this machine's alone.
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

    /// It, with `name` set to `value` once.
    fn added(mut self, name: &str, value: Value) -> Self {
        self.result = self.result.and_then(|()| self.added.add(name, value));
        self
    }

    /// It, with `name` set to `value` beside any it has already.
    fn again(mut self, name: &str, value: &str) -> Self {
        self.result = self.result.and_then(|()| self.added.again(name, value));
        self
    }

    /// The request that presents it at the token endpoint `endpoint` as
    /// `client`.
    ///
    /// It is a `POST` of a form, which carries credentials and so is
    /// sealed: shown by its length alone. It asks for JSON and reads at
    /// most [`MOST_ANSWER_BYTES`] of the answer, which
    /// [`Token::read`](crate::Token::read) reads. It says nothing of who
    /// sends it: a service that asks for a `User-Agent` is given the
    /// caller's, with [`Request::identified`].
    ///
    /// # Errors
    ///
    /// [`Reason::Url`](crate::Reason::Url) where `endpoint` is not one a
    /// credential may be sent to, plain `http` elsewhere than this machine
    /// among them unless [`allowing_http`](Self::allowing_http) allows it,
    /// and
    /// [`Reason::Setting`](crate::Reason::Setting) where a value is empty
    /// or a parameter is named twice, its own and the client's together.
    pub fn request(&self, endpoint: &str, client: &Client) -> Result<Request, Error> {
        let endpoint = secure(endpoint, Tail::Query, self.http)?;
        self.result.clone()?;
        let mut form = self.form.clone();
        form.then(&self.added)?;
        if let Some(exchange) = &self.exchange {
            form.then(&exchange.form()?)?;
        }
        form.then(&client.form()?)?;
        let mut request = Request::new(Method::Post, SecretText::plain(endpoint))
            .header(
                "Content-Type",
                SecretText::plain("application/x-www-form-urlencoded"),
            )
            .accepting(media::JSON)
            .at_most(MOST_ANSWER_BYTES)
            .sealed_body(form.written());
        if let Some(authorization) = client.authorization()? {
            request = request.header("Authorization", authorization);
        }
        Ok(request)
    }
}

#[cfg(test)]
mod tests;
