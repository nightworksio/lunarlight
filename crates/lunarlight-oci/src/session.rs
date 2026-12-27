//! One repository's requests to a registry, answering its challenge once
//! and asking on with what it was given.

use std::fmt;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use lunarlight_http::base::{has_login, origin_of};
use lunarlight_http::{Credential, Method, Request, Response, TooLong, status};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_url::Url;
use serde::Deserialize;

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

/// What a token is named where the registry was given no credentials, or
/// none whose password has a name: a caller that refuses a secret with no
/// name can still send it.
const TOKEN: &str = "the registry's token";

/// One repository's requests to a registry, and the credential it was
/// handed for them.
///
/// A registry answers a request it wants a credential for with `401` and a
/// challenge. A `Bearer` challenge names a token service, which is asked
/// for a token for the repository, with the registry's credentials where
/// it was given some and with none otherwise: an anonymous pull. The token
/// is kept and sent with every later request, named after the password of
/// the credentials it was issued for, or "the registry's token" where that
/// has no name.
/// It is asked for again where the registry refuses it, with `401` and a
/// challenge or with `403`, as a registry does once a token ends; and,
/// where the registry has a [`clock`](Registry::clock), [`TOKEN_MARGIN`]
/// before the end its token service gave it, so no request is sent with a
/// token that has ended. A `Basic` challenge is answered with the
/// credentials themselves. What the registry's
/// [`Answering`](crate::Answering) chooses otherwise is answered as it
/// says.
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
#[derive(Clone)]
struct Service {
    /// Where it is asked. A realm is a URL, and may carry what a service
    /// signs, so it is held as a secret.
    realm: SecretText,
    /// Its origin, which an error it answered carries.
    origin: Option<String>,
    /// What the registry calls itself to it.
    name: Option<String>,
    /// The scope the challenge named, where it is not the session's.
    scope: Option<String>,
}

impl fmt::Debug for Service {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Service")
            .field("realm", &self.realm.without_credentials())
            .field("origin", &self.origin)
            .field("name", &self.name)
            .field("scope", &self.scope)
            .finish()
    }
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
    ///
    /// A `401` with no challenge this answers is refused, or handed back as
    /// the answer where the registry's [`Answering`](crate::Answering) says
    /// so: one that carries none, one that cannot be read, a `Bearer` one
    /// without a realm, or only those of other schemes.
    fn challenged(&mut self, request: &Request, response: &Response) -> Result<Challenged, Error> {
        let hand_back = self.registry.answering_with().hands_back_unchallenged();
        let challenges = match response.challenges() {
            Ok(challenges) => challenges,
            Err(_) if hand_back => return Ok(Challenged::Answer),
            Err(_) => return Err(Error::new(Kind::BadChallenge)),
        };
        if let Some(bearer) = challenges.iter().find(|challenge| challenge.is("Bearer")) {
            match bearer.parameter("realm") {
                Some(realm) => {
                    let text = |name| {
                        let value = bearer.parameter(name)?.expose();
                        Some(value.as_str().to_owned())
                    };
                    let realm = realm.expose();
                    let service = Service {
                        realm: SecretText::secret(Secret::new(realm.as_str().to_owned())),
                        origin: origin_of(&realm),
                        name: text("service"),
                        scope: text("scope"),
                    };
                    let request = self.token_request(&service)?;
                    self.service = Some(service);
                    return Ok(Challenged::Token(request));
                }
                None if !hand_back => return Err(Error::new(Kind::BadChallenge)),
                None => {}
            }
        }
        let basic = challenges.iter().any(|challenge| challenge.is("Basic"));
        match self.registry.credentials_given().map(Credentials::basic) {
            Some(authorization) if basic => {
                self.authorization = Some(authorization);
                Ok(Challenged::Again(self.authorize(request.clone())))
            }
            None if basic => Err(Error::answered(Kind::NoCredentials, response.status)),
            _ if hand_back => Ok(Challenged::Answer),
            _ => Err(Error::answered(Kind::Unauthorized, response.status)),
        }
    }

    /// The request to `service` for a token of the session's scopes, and
    /// of the challenge's too where it names another; or of the
    /// challenge's alone, where it names one and the registry's
    /// [`Answering`](crate::Answering) asks for it.
    ///
    /// A realm with a login in it is refused, as a page's link with one
    /// is: a client sends a login on as a credential of its own, beside
    /// the registry's. A token is read as JSON whatever its answer says it
    /// is, so it is asked for with no `Accept`, as the clients every token
    /// service is written for ask.
    fn token_request(&self, service: &Service) -> Result<Request, Error> {
        let realm = service.realm.expose();
        if has_login(&realm) {
            return Err(Error::new(Kind::UntrustedRealm));
        }
        let url = Url::parse(&realm).map_err(|_| Error::new(Kind::BadChallenge))?;
        let origin = origin_of(url.expose_href());
        if !origin
            .as_deref()
            .is_some_and(|origin| self.registry.hands_out_tokens(origin))
        {
            return Err(Error::at(Kind::UntrustedRealm, origin));
        }
        let named = service.name.as_deref().map(|name| ("service", name));
        let scopes = self
            .scopes(service)
            .into_iter()
            .map(|scope| ("scope", scope));
        let pairs: Vec<(&str, &str)> = named.into_iter().chain(scopes).collect();
        let asked = crate::flow::appended(&url, &pairs);
        // The realm is a URL, and may carry what a service signs, so all of
        // it past its origin is held as the registry led to it.
        let request = self
            .request(Method::Get, crate::flow::led_to(&asked))
            .at_most(MOST_TOKEN);
        Ok(
            match self.registry.credentials_given().map(Credentials::basic) {
                Some(authorization) => request.header("Authorization", authorization),
                None => request,
            },
        )
    }

    /// The scopes a token is asked of `service` for: the challenge's alone,
    /// where it names one and the registry's
    /// [`Answering`](crate::Answering) asks for it; and otherwise the
    /// session's, with the challenge's after them where it names another.
    fn scopes<'a>(&'a self, service: &'a Service) -> Vec<&'a str> {
        let named = service.scope.as_deref();
        if let Some(scope) = named.filter(|_| self.registry.answering_with().asks_challenge_scope())
        {
            return vec![scope];
        }
        let mut scopes: Vec<&str> = std::iter::once(self.scope.as_str())
            .chain(self.also.iter().map(String::as_str))
            .collect();
        if let Some(scope) = named.filter(|scope| !scopes.contains(scope)) {
            scopes.push(scope);
        }
        scopes
    }

    /// The token a token service's `response` issues, kept for every later
    /// request, and named after the password of the credentials it was
    /// issued for, or [`TOKEN`]. One a header cannot carry as it is, as
    /// `http`'s [`Credential`] checks one, is no token to send: a line end
    /// in it would end the header and write another.
    ///
    /// # Errors
    ///
    /// Each carries the token service's origin, so that it is told from
    /// what the registry answered.
    fn issued(&mut self, response: &Response) -> Result<(), Error> {
        let origin = self
            .service
            .as_ref()
            .and_then(|service| service.origin.clone());
        self.token(response)
            .map_err(|error| error.of_service(origin))
    }

    /// The token `response` issues, kept, as [`issued`](Self::issued)
    /// reads it, its errors without the origin.
    fn token(&mut self, response: &Response) -> Result<(), Error> {
        if status::refuses_credential(response.status) {
            return Err(Error::answered(Kind::Unauthorized, response.status));
        }
        if !response.succeeded() {
            return Err(Error::answered(Kind::Answered, response.status));
        }
        let body = response
            .body
            .as_deref()
            .ok_or_else(|| Error::from(TooLong::new(response.most)))?;
        let issued: Issued = crate::read::json(body)?;
        let name = self
            .registry
            .credentials_given()
            .and_then(Credentials::name)
            .unwrap_or(TOKEN);
        let bound = self
            .registry
            .credentials_given()
            .and_then(Credentials::bound);
        let token = [issued.token, issued.access_token]
            .into_iter()
            .flatten()
            .find(|token| !token.is_empty())
            .and_then(|token| {
                // A token is issued for the credentials it was asked with,
                // so it goes where they may go and nowhere else.
                let token: Secret<String> = Secret::named(name, token);
                Credential::new(match bound {
                    Some(bound) => token.bound_to(bound),
                    None => token,
                })
                .ok()
            })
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

/// What a challenge leads to: a request for a token, the request again
/// with credentials, or the `401` handed back as the answer.
enum Challenged {
    Token(Request),
    Again(Request),
    Answer,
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
    /// refused again, unless the registry's
    /// [`Answering`](crate::Answering) hands it back.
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
                    Challenged::Answer => Ok(Answer::Final(response)),
                }
            }
            Stage::Sent if response.status == status::FORBIDDEN => {
                let renewed = session
                    .service
                    .as_ref()
                    .filter(|_| !session.registry.answering_with().hands_back_forbidden());
                let Some(service) = renewed else {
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
