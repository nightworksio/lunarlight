//! One repository's requests to a registry, answering its challenge once
//! and asking on with what it was given.

use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use lunarlight_http::base::origin_of;
use lunarlight_http::{Credential, Method, Request, Response, status};
use lunarlight_secret::{Secret, SecretText};
use serde::Deserialize;
use url::Url;

use crate::error::{Error, Kind};
use crate::reference::repository_written;
use crate::registry::{Credentials, MOST_TOKEN, Registry};

/// How long before the end its token service gave it a token is asked for
/// again, where the registry has a [`clock`](Registry::clock): enough for a
/// request that is slow to arrive, or a clock a little behind the
/// service's, and little against the minute a token lasts at the least.
pub const TOKEN_MARGIN: Duration = Duration::from_secs(10);

/// How long a token lasts where its token service does not say: a minute,
/// as the distribution specification's token protocol has it.
pub const TOKEN_LASTS: Duration = Duration::from_secs(60);

/// One repository's requests to a registry, and the credential it was
/// handed for them.
///
/// A registry answers a request it wants a credential for with `401` and a
/// challenge. A `Bearer` challenge names a token service, which is asked
/// for a token for the repository, with the registry's credentials where
/// it was given some and with none otherwise: an anonymous pull. The token
/// is kept and sent with every later request. It is asked for again where
/// the registry refuses it, with `401` and a challenge or with `403`, as a
/// registry does once a token ends; and, where the registry has a
/// [`clock`](Registry::clock), [`TOKEN_MARGIN`] before the end its token
/// service gave it, so no request is sent with a token that has ended. A
/// `Basic` challenge is answered with the credentials themselves.
///
/// The session holds the token and the token service's address as secrets,
/// so its `Debug` shows neither.
#[derive(Debug, Clone)]
pub struct Session {
    registry: Registry,
    repository: String,
    scope: String,
    /// The scopes asked for beside its own: those of the repositories a
    /// blob is mounted from.
    also: Vec<String>,
    authorization: Option<SecretText>,
    /// The token service the last `Bearer` challenge named, which a token
    /// is asked of again.
    service: Option<Service>,
    /// When the token it holds is asked for again, where the registry has
    /// a clock.
    renew_at: Option<Timestamp>,
    /// Whether the token it holds is asked for again before the next
    /// request: it was issued for fewer scopes than the session asks.
    narrow: bool,
}

/// A token service, as a `Bearer` challenge names it.
#[derive(Debug, Clone)]
struct Service {
    /// Where it is asked. A realm is a URL, and may carry what a service
    /// signs, so it is held as a secret.
    realm: SecretText,
    /// What the registry calls itself to it.
    name: Option<String>,
    /// The scope the challenge named, where it is not the session's.
    scope: Option<String>,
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

    /// Requests that read `registry`'s catalog, every repository it names,
    /// asking a token for `registry:catalog:*`. It names no repository of
    /// its own, so the flow that holds it writes every URL it asks.
    pub(crate) fn of_catalog(registry: &Registry) -> Self {
        Self {
            registry: registry.clone(),
            repository: String::new(),
            scope: "registry:catalog:*".to_owned(),
            also: Vec::new(),
            authorization: None,
            service: None,
            renew_at: None,
            narrow: false,
        }
    }

    fn new(registry: &Registry, repository: &str, actions: &str) -> Result<Self, Error> {
        if !repository_written(repository) {
            return Err(Error::new(Kind::BadRepository));
        }
        Ok(Self {
            registry: registry.clone(),
            repository: repository.to_owned(),
            scope: format!("repository:{repository}:{actions}"),
            also: Vec::new(),
            authorization: None,
            service: None,
            renew_at: None,
            narrow: false,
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

    /// The session, asking a token for `scope` too from now on, and asking
    /// for a token again before its next request where the one it holds
    /// was not issued for it.
    pub(crate) fn widen(&mut self, scope: String) {
        if scope == self.scope || self.also.contains(&scope) {
            return;
        }
        self.also.push(scope);
        self.narrow = self.service.is_some();
    }

    /// The request for a token, where the one it holds is to be asked for
    /// again before the next request is sent: it ends within
    /// [`TOKEN_MARGIN`] by the registry's clock, or it was issued for
    /// fewer scopes than the session asks.
    fn due(&self) -> Option<Request> {
        let service = self.service.as_ref()?;
        let ending = self
            .renew_at
            .zip(self.registry.now())
            .is_some_and(|(renew_at, now)| now >= renew_at);
        if !ending && !self.narrow {
            return None;
        }
        self.token_request(service).ok()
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
            let text = |name| {
                let value = bearer.parameter(name)?.expose();
                Some(value.as_str().to_owned())
            };
            let service = Service {
                realm: SecretText::secret(Secret::new(realm.as_str().to_owned())),
                name: text("service"),
                scope: text("scope"),
            };
            let request = self.token_request(&service)?;
            self.service = Some(service);
            return Ok(Challenged::Token(request));
        }
        let basic = challenges.iter().any(|challenge| challenge.is("Basic"));
        match self.registry.credentials_given().map(Credentials::basic) {
            Some(authorization) if basic => {
                self.authorization = Some(authorization);
                Ok(Challenged::Again(self.authorize(request.clone())))
            }
            _ => Err(Error::answered(Kind::Unauthorized, response.status)),
        }
    }

    /// The request to `service` for a token of the session's scopes, and
    /// of the challenge's too where it names another.
    fn token_request(&self, service: &Service) -> Result<Request, Error> {
        let realm = service.realm.expose();
        let mut url = Url::parse(&realm).map_err(|_| Error::new(Kind::BadChallenge))?;
        let origin = origin_of(url.as_str());
        if !origin
            .as_deref()
            .is_some_and(|origin| self.registry.hands_out_tokens(origin))
        {
            return Err(Error::at(Kind::UntrustedRealm, origin));
        }
        {
            let mut query = url.query_pairs_mut();
            if let Some(name) = &service.name {
                query.append_pair("service", name);
            }
            query.append_pair("scope", &self.scope);
            for scope in &self.also {
                query.append_pair("scope", scope);
            }
            let named = service.scope.as_ref();
            if let Some(scope) =
                named.filter(|scope| **scope != self.scope && !self.also.contains(scope))
            {
                query.append_pair("scope", scope);
            }
        }
        let request = self
            .request(Method::Get, SecretText::plain(url.as_str()))
            .accepting(lunarlight_http::media::JSON)
            .at_most(MOST_TOKEN);
        Ok(
            match self.registry.credentials_given().map(Credentials::basic) {
                Some(authorization) => request.header("Authorization", authorization),
                None => request,
            },
        )
    }

    /// The token a token service's `response` issues, kept for every later
    /// request. One a header cannot carry as it is, as `http`'s
    /// [`Credential`] checks one, is no token to send: a line end in it
    /// would end the header and write another.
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
            lunarlight_json::strict::from_slice(body).map_err(|_| Error::new(Kind::Malformed))?;
        let token = [issued.token, issued.access_token]
            .into_iter()
            .flatten()
            .find(|token| !token.is_empty())
            .and_then(|token| Credential::new(Secret::new(token)).ok())
            .ok_or_else(|| Error::new(Kind::NoToken))?;
        self.authorization = Some(token.under("Bearer"));
        self.narrow = false;
        let lasts = issued
            .expires_in
            .as_ref()
            .and_then(serde_json::Value::as_u64)
            .map_or(TOKEN_LASTS, Duration::from_secs);
        self.renew_at = self.registry.now().and_then(|now| renewal(now, lasts));
        Ok(())
    }
}

/// When a token issued at `now` that lasts `lasts` is asked for again:
/// [`TOKEN_MARGIN`] before its end, or before the next request where it
/// lasts no longer than that. Nothing where the instant is past the end of
/// time, which no token reaches.
fn renewal(now: Timestamp, lasts: Duration) -> Option<Timestamp> {
    let left = SignedDuration::try_from(lasts.saturating_sub(TOKEN_MARGIN)).ok()?;
    now.checked_add(left).ok()
}

/// A token service's answer: the token, under either of the names token
/// services give it, and how many seconds it lasts from when it was
/// issued.
///
/// The instant it says it was issued at is not read: the session's own
/// clock times the token from when it arrived, so a service whose clock is
/// ahead or behind the session's ends no token early or late.
#[derive(Deserialize)]
struct Issued {
    token: Option<String>,
    access_token: Option<String>,
    /// Read as any value, so a lifetime written as a fraction or a text
    /// costs the default rather than the token.
    expires_in: Option<serde_json::Value>,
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
    /// the credential `session` holds, or the request for a token where the
    /// one it holds is due to be asked for again.
    pub(crate) fn begin(session: &Session, request: Request) -> (Self, Request) {
        if let Some(token) = session.due() {
            return (
                Self {
                    request,
                    stage: Stage::Token,
                },
                token,
            );
        }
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
    /// its challenge asked for. A `403` to a request sent with a token is
    /// answered with a token asked for again, and refused where it is
    /// refused again.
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
            Stage::Sent if response.status == status::FORBIDDEN => {
                let Some(service) = &session.service else {
                    return Ok(Answer::Final(response));
                };
                self.stage = Stage::Token;
                Ok(Answer::Send(session.token_request(service)?))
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
