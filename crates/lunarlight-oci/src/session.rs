//! One repository's requests to a registry, answering its challenge once
//! and asking on with what it was given.

use lunarlight_http::{Method, Request, Response, status};
use lunarlight_secret::{Secret, SecretText};
use serde::Deserialize;
use url::Url;

use crate::error::{Error, Kind};
use crate::reference::repository_written;
use crate::registry::{MOST_TOKEN, Registry, origin_of};

/// One repository's requests to a registry, and the credential it was
/// handed for them.
///
/// A registry answers a request it wants a credential for with `401` and a
/// challenge. A `Bearer` challenge names a token service, which is asked
/// for a token for the repository, with the registry's credentials where
/// it was given some and with none otherwise: an anonymous pull. The token
/// is kept and sent with every later request, and asked for again when the
/// registry refuses it, as it does once it expires. A `Basic` challenge is
/// answered with the credentials themselves.
///
/// The session holds the token as a secret, so its `Debug` shows none.
#[derive(Debug, Clone)]
pub struct Session {
    registry: Registry,
    repository: String,
    scope: String,
    authorization: Option<SecretText>,
}

impl Session {
    /// Requests that read `repository` of `registry`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadRepository`] where `repository` is not written as a
    /// registry names one.
    pub fn pull(registry: &Registry, repository: &str) -> Result<Self, Error> {
        Self::new(registry, repository, "pull")
    }

    /// Requests that read and push to `repository` of `registry`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadRepository`] where `repository` is not written as a
    /// registry names one.
    pub fn push(registry: &Registry, repository: &str) -> Result<Self, Error> {
        Self::new(registry, repository, "pull,push")
    }

    fn new(registry: &Registry, repository: &str, actions: &str) -> Result<Self, Error> {
        if !repository_written(repository) {
            return Err(Error::new(Kind::BadRepository));
        }
        Ok(Self {
            registry: registry.clone(),
            repository: repository.to_owned(),
            scope: format!("repository:{repository}:{actions}"),
            authorization: None,
        })
    }

    /// The registry it asks.
    #[must_use]
    pub const fn registry(&self) -> &Registry {
        &self.registry
    }

    /// The repository it asks about.
    #[must_use]
    pub fn repository(&self) -> &str {
        &self.repository
    }

    /// The scope it asks a token for: `repository:<name>:pull`, with
    /// `,push` where it pushes.
    #[must_use]
    pub fn scope(&self) -> &str {
        &self.scope
    }

    /// Whether it holds a credential it was handed or told to send.
    #[must_use]
    pub const fn authorized(&self) -> bool {
        self.authorization.is_some()
    }

    /// The URL of `path` under the repository, `path` starting with `/`.
    pub(crate) fn url(&self, path: &str) -> String {
        format!("{}/v2/{}{path}", self.registry.base(), self.repository)
    }

    /// A request to `url`, saying who asks where the registry was told.
    pub(crate) fn request(&self, method: Method, url: SecretText) -> Request {
        let request = Request::new(method, url);
        match self.registry.agent() {
            Some(agent) => request.identified(agent),
            None => request,
        }
    }

    /// `request` with the credential the session holds.
    fn authorize(&self, request: Request) -> Request {
        match &self.authorization {
            Some(authorization) => request.replacing("Authorization", authorization.clone()),
            None => request,
        }
    }

    /// The request for a token that `response`'s challenges ask for, or
    /// `request` again with the credentials a `Basic` challenge asks for.
    fn challenged(&mut self, request: &Request, response: &Response) -> Result<Challenged, Error> {
        let challenges = response
            .challenges()
            .map_err(|_| Error::new(Kind::BadChallenge))?;
        if let Some(bearer) = challenges.iter().find(|challenge| challenge.is("Bearer")) {
            let realm = bearer
                .parameter("realm")
                .ok_or_else(|| Error::new(Kind::BadChallenge))?
                .expose();
            let service = bearer.parameter("service").map(SecretText::expose);
            let scope = bearer.parameter("scope").map(SecretText::expose);
            return self
                .token_request(
                    &realm,
                    service.as_deref().map(String::as_str),
                    scope.as_deref().map(String::as_str),
                )
                .map(Challenged::Token);
        }
        let basic = challenges.iter().any(|challenge| challenge.is("Basic"));
        match self.registry.credentials_given() {
            Some(credentials) if basic => {
                self.authorization = Some(credentials.basic());
                Ok(Challenged::Again(self.authorize(request.clone())))
            }
            _ => Err(Error::answered(Kind::Unauthorized, response.status)),
        }
    }

    /// The request to the token service at `realm` for a token of the
    /// session's scope, and of `scope` too where the challenge names
    /// another, for `service`.
    fn token_request(
        &self,
        realm: &str,
        service: Option<&str>,
        scope: Option<&str>,
    ) -> Result<Request, Error> {
        let mut url = Url::parse(realm).map_err(|_| Error::new(Kind::BadChallenge))?;
        let origin = origin_of(url.as_str());
        if !origin
            .as_deref()
            .is_some_and(|origin| self.registry.hands_out_tokens(origin))
        {
            return Err(Error::at(Kind::UntrustedRealm, origin));
        }
        {
            let mut query = url.query_pairs_mut();
            if let Some(service) = service {
                query.append_pair("service", service);
            }
            query.append_pair("scope", &self.scope);
            if let Some(scope) = scope.filter(|scope| *scope != self.scope) {
                query.append_pair("scope", scope);
            }
        }
        let request = self
            .request(Method::Get, SecretText::plain(url.as_str()))
            .accepting(lunarlight_http::media::JSON)
            .at_most(MOST_TOKEN);
        Ok(match self.registry.credentials_given() {
            Some(credentials) => request.header("Authorization", credentials.basic()),
            None => request,
        })
    }

    /// The token a token service's `response` issues, kept for every later
    /// request.
    fn issued(&mut self, response: &Response) -> Result<(), Error> {
        if status::refuses_credential(response.status) {
            return Err(Error::answered(Kind::Unauthorized, response.status));
        }
        if !response.succeeded() {
            return Err(Error::answered(Kind::Answered, response.status));
        }
        let body = response
            .body
            .as_deref()
            .ok_or_else(|| Error::new(Kind::TooLong))?;
        let issued: Issued =
            serde_json::from_slice(body).map_err(|_| Error::new(Kind::Malformed))?;
        let token = [issued.token, issued.access_token]
            .into_iter()
            .flatten()
            .find(|token| !token.is_empty())
            .ok_or_else(|| Error::new(Kind::NoToken))?;
        self.authorization = Some(SecretText::plain("Bearer ").then_secret(Secret::new(token)));
        Ok(())
    }
}

/// A token service's answer: the token, under either of the names token
/// services give it.
#[derive(Deserialize)]
struct Issued {
    token: Option<String>,
    access_token: Option<String>,
}

/// What a challenge leads to: a request for a token, or the request again
/// with credentials.
enum Challenged {
    Token(Request),
    Again(Request),
}

/// Where one request stands in answering the registry's challenge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Sent with whatever the session held.
    Sent,
    /// Its token asked for.
    Token,
    /// Sent again with what the challenge asked for.
    Again,
}

/// One request to the registry, sent again once with a credential where
/// the registry challenges it.
#[derive(Debug, Clone)]
pub(crate) struct Exchange {
    request: Request,
    stage: Stage,
}

/// What an exchange asks for next: a request to send, or the registry's
/// answer to what was asked.
pub(crate) enum Answer {
    Send(Request),
    Final(Response),
}

impl Exchange {
    /// The exchange of `request`, and the request to send first: it, with
    /// the credential `session` holds.
    pub(crate) fn begin(session: &Session, request: Request) -> (Self, Request) {
        let sent = session.authorize(request.clone());
        (
            Self {
                request,
                stage: Stage::Sent,
            },
            sent,
        )
    }

    /// What follows `response`, the answer to the last request it asked
    /// for.
    ///
    /// # Errors
    ///
    /// Where the challenge cannot be read or answered, the token service
    /// refuses or issues no token, or the registry refuses the credential
    /// its challenge asked for.
    pub(crate) fn answer(
        &mut self,
        session: &mut Session,
        response: Response,
    ) -> Result<Answer, Error> {
        match self.stage {
            Stage::Sent if response.status == status::UNAUTHORIZED => {
                match session.challenged(&self.request, &response)? {
                    Challenged::Token(token) => {
                        self.stage = Stage::Token;
                        Ok(Answer::Send(token))
                    }
                    Challenged::Again(again) => {
                        self.stage = Stage::Again;
                        Ok(Answer::Send(again))
                    }
                }
            }
            Stage::Token => {
                session.issued(&response)?;
                self.stage = Stage::Again;
                Ok(Answer::Send(session.authorize(self.request.clone())))
            }
            Stage::Again if status::refuses_credential(response.status) => {
                Err(Error::answered(Kind::Unauthorized, response.status))
            }
            Stage::Sent | Stage::Again => Ok(Answer::Final(response)),
        }
    }
}

#[cfg(test)]
mod tests;
