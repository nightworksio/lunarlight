//! The run's own OIDC ID token, from what its CI hands the job.
//!
//! A job that reaches a cloud without a stored secret proves who it is by
//! a token its CI signs for it: the cloud trusts the CI's issuer, and
//! exchanges the token for one of its own. Each CI hands the token over
//! its own way. GitHub Actions and Azure Pipelines answer a request the
//! job sends with a token of their own; GitLab CI, `CircleCI` and
//! Bitbucket Pipelines hold it in a variable from the start. [`id_token`] reads which way the job's
//! variables say, and answers with the token itself or with the request
//! that asks for it. What comes back is a [`Secret`], which a caller hands
//! to `oauth` as a client assertion or as the subject of a token exchange.
//!
//! Every token, and every token a request is asked with, is a credential:
//! each is held as a [`Secret`], the URL a request goes to is held as one
//! too, and no error quotes any of them. Each keeps the name of the
//! variable it was read from, so whatever shows the request says which
//! secret stands where. A caller that holds GitHub's request URL and token
//! in a store of its own, rather than in the job's variables, asks with
//! them through [`Asking::github`].

use std::fmt;

use lunarlight_crypto::jws::Compact;
use lunarlight_http::base::Fault;
use lunarlight_http::percent::{self, Kept};
use lunarlight_http::{
    Base, CallError, Credential, Flow, HttpError, MediaReading, Method, Plain, Request, Response,
    ServiceAnswer, Step, media,
};
use lunarlight_secret::{Secret, SecretText};
use serde_json::Value;

use crate::job::{Ci, Variables};

/// The most bytes an ID token is read in. A CI's token is a JWT of a
/// kilobyte or two; this leaves room for every claim one names, and no
/// room for a page of something else.
pub const MOST_ID_TOKEN_BYTES: usize = 16 * 1024;

/// The most bytes of a CI's answer to a request for a token that are read:
/// the token, twice over for the JSON around it.
pub(crate) const MOST_ANSWER_BYTES: usize = MOST_ID_TOKEN_BYTES * 2;

/// Where GitHub Actions takes a job's requests for ID tokens. It is set
/// only where the job is granted `id-token: write`.
pub const GITHUB_REQUEST_URL: &str = "ACTIONS_ID_TOKEN_REQUEST_URL";

/// The token a job of GitHub Actions asks for ID tokens with.
pub const GITHUB_REQUEST_TOKEN: &str = "ACTIONS_ID_TOKEN_REQUEST_TOKEN";

/// Where Azure Pipelines takes a job's requests for ID tokens: its
/// `System.OidcRequestUri`, which every job is given.
pub const AZURE_REQUEST_URL: &str = "SYSTEM_OIDCREQUESTURI";

/// The job's own access token in Azure Pipelines, `System.AccessToken`,
/// which a step is given only where the pipeline maps it into its
/// environment by this name.
pub const AZURE_ACCESS_TOKEN: &str = "SYSTEM_ACCESSTOKEN";

/// The service connection a task of Azure's sets for the script it runs,
/// such as `AzureCLI@2`, whose federated credential the token is asked
/// for.
pub const AZURE_SERVICE_CONNECTION: &str = "AZURESUBSCRIPTION_SERVICE_CONNECTION_ID";

/// The version of Azure DevOps' API a request for a token names.
pub const AZURE_API_VERSION: &str = "7.1";

/// The variables `CircleCI` holds a job's token in, the newer first: the
/// second version names the project in its subject.
pub const CIRCLECI_TOKENS: [&str; 2] = ["CIRCLE_OIDC_TOKEN_V2", "CIRCLE_OIDC_TOKEN"];

/// The variable Bitbucket Pipelines holds a step's token in, set where the
/// step says `oidc: true`.
pub const BITBUCKET_TOKEN: &str = "BITBUCKET_STEP_OIDC_TOKEN";

/// What GitHub Actions answers a token under.
const GITHUB_FIELD: &str = "value";

/// What Azure Pipelines answers a token under.
const AZURE_FIELD: &str = "oidcToken";

/// What the caller asks of the token: the audience it is meant for, and
/// where a CI leaves the choice to the job, the variable it is in or the
/// service connection it is for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ask {
    audience: Option<String>,
    variable: Option<String>,
    service_connection: Option<String>,
}

impl Ask {
    /// Nothing asked: the CI's own audience, and its own variables.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The token meant for `audience`, such as the provider a cloud's
    /// federation names. GitHub Actions is asked for it; every other CI's
    /// audience is set where the token is made, so a token it holds is
    /// checked to name it.
    #[must_use]
    pub fn audience(mut self, audience: &str) -> Self {
        self.audience = Some(audience.to_owned());
        self
    }

    /// The token held in the variable `name`, on any CI: GitLab CI's,
    /// which a job's `id_tokens` names, or one a job sets by its own
    /// means. Nothing is asked where it is given.
    #[must_use]
    pub fn variable(mut self, name: &str) -> Self {
        self.variable = Some(name.to_owned());
        self
    }

    /// The service connection Azure Pipelines makes the token for, in
    /// place of the one [`AZURE_SERVICE_CONNECTION`] names.
    #[must_use]
    pub fn service_connection(mut self, id: &str) -> Self {
        self.service_connection = Some(id.to_owned());
        self
    }
}

/// The run's ID token, or the request that asks its CI for one.
#[derive(Debug)]
#[non_exhaustive]
pub enum Found {
    /// The token, as the job's variables hold it.
    Held(Secret<String>),
    /// The request to send for it, and how its answer is read.
    Asked(Asking),
}

/// The run's ID token, as its CI hands it over: held in a variable, or
/// asked for by the request this answers.
///
/// ```
/// use lunarlight_ci::{Ask, Found, Variables, id_token};
///
/// let variables: Variables = [
///     ("GITHUB_ACTIONS", "true"),
///     ("ACTIONS_ID_TOKEN_REQUEST_URL", "https://token.actions.example/idtoken?api-version=2.0"),
///     ("ACTIONS_ID_TOKEN_REQUEST_TOKEN", "an-invented-request-token"),
/// ]
/// .into_iter()
/// .collect();
/// let Found::Asked(asking) = id_token(&variables, &Ask::new().audience("sts.example"))? else {
///     unreachable!("GitHub Actions is asked");
/// };
/// assert_eq!(
///     asking.request().url.expose().as_str(),
///     "https://token.actions.example/idtoken?api-version=2.0&audience=sts.example"
/// );
/// # Ok::<(), lunarlight_ci::IdTokenError>(())
/// ```
///
/// Which way is the CI's, as [`Ci::detect`] tells it: a variable the
/// caller names first, then GitHub Actions' request, or Forgejo's or
/// Gitea's where their runner sets the same variables; `CircleCI`'s and
/// Bitbucket Pipelines' variables; and Azure Pipelines' request. GitLab CI holds a token only in
/// a variable the job's `id_tokens` names, so the caller names it.
///
/// # Errors
///
/// [`IdTokenKind::NoCi`] where no CI here runs the job;
/// [`IdTokenKind::Unsupported`] where its CI hands it no token in a way
/// read here; [`IdTokenKind::Unnamed`] where the caller has to name the
/// variable or the service connection; [`IdTokenKind::NotSet`] where the
/// variable that holds it is not set; [`IdTokenKind::NotGranted`] where the
/// variables a request is made of are not, as for a job not granted the
/// token; [`IdTokenKind::Address`] where the URL to ask is not `https`, or
/// plain `http` to this machine, or has another fault, which
/// [`IdTokenError::fault`] says; [`IdTokenKind::BadToken`] where the token
/// a request is made with holds a character its header cannot carry as it
/// is written; and, for a token held, as [`Asking::read`] checks one.
pub fn id_token(variables: &Variables<'_>, ask: &Ask) -> Result<Found, IdTokenError> {
    let ci = Ci::detect(variables).ok_or_else(|| IdTokenError::new(IdTokenKind::NoCi, None))?;
    let error = |kind| IdTokenError::new(kind, Some(ci));
    if let Some(name) = &ask.variable {
        return held(variables, &[name.as_str()], ask, ci);
    }
    match ci {
        Ci::GithubActions | Ci::ForgejoActions | Ci::GiteaActions => github(variables, ask, ci),
        Ci::GitlabCi => Err(error(IdTokenKind::Unnamed)),
        Ci::Circleci => held(variables, &CIRCLECI_TOKENS, ask, ci),
        Ci::BitbucketPipelines => held(variables, &[BITBUCKET_TOKEN], ask, ci),
        Ci::AzurePipelines => azure(variables, ask),
        Ci::Buildkite | Ci::Jenkins => Err(error(IdTokenKind::Unsupported)),
    }
}

/// The token the first of `names` that is set holds.
fn held(
    variables: &Variables<'_>,
    names: &[&str],
    ask: &Ask,
    ci: Ci,
) -> Result<Found, IdTokenError> {
    let token = names
        .iter()
        .find_map(|name| variables.get(name))
        .ok_or_else(|| IdTokenError::new(IdTokenKind::NotSet, Some(ci)))?;
    checked(token, ask.audience.as_deref(), ci).map(Found::Held)
}

/// GitHub's request: a `GET` of its URL, with the audience as the next
/// parameter of its query, carrying the request token as a bearer token,
/// as the runner's toolkit asks.
fn github(variables: &Variables<'_>, ask: &Ask, ci: Ci) -> Result<Found, IdTokenError> {
    let (url, token) = variables
        .get(GITHUB_REQUEST_URL)
        .zip(variables.get(GITHUB_REQUEST_TOKEN))
        .ok_or_else(|| IdTokenError::new(IdTokenKind::NotGranted, Some(ci)))?;
    let url = Secret::named(GITHUB_REQUEST_URL, url.to_owned());
    let token = Secret::named(GITHUB_REQUEST_TOKEN, token.to_owned());
    asked_of_github(&url, token, ask, ci).map(Found::Asked)
}

/// GitHub's request of `ci`, for its URL and its request token.
fn asked_of_github(
    url: &Secret<String>,
    token: Secret<String>,
    ask: &Ask,
    ci: Ci,
) -> Result<Asking, IdTokenError> {
    let mut url = endpoint(url, ci)?;
    let token = carried(token, ci)?;
    if let Some(audience) = &ask.audience {
        url = parameter(url, "audience", audience);
    }
    let request = Request::new(Method::Get, url.into())
        .accepting(media::JSON)
        .bearer(&token)
        .at_most(MOST_ANSWER_BYTES);
    Ok(Asking {
        request,
        field: GITHUB_FIELD,
        audience: ask.audience.clone(),
        ci,
    })
}

/// Azure's request: a `POST` of its URL for the service connection whose
/// federated credential the token is for, carrying the job's access token.
/// Azure makes every token for the audience its federation takes, which
/// the token read is checked to name where one is asked.
fn azure(variables: &Variables<'_>, ask: &Ask) -> Result<Found, IdTokenError> {
    let ci = Ci::AzurePipelines;
    let (url, token) = variables
        .get(AZURE_REQUEST_URL)
        .zip(variables.get(AZURE_ACCESS_TOKEN))
        .ok_or_else(|| IdTokenError::new(IdTokenKind::NotGranted, Some(ci)))?;
    let connection = ask
        .service_connection
        .as_deref()
        .or_else(|| variables.get(AZURE_SERVICE_CONNECTION))
        .ok_or_else(|| IdTokenError::new(IdTokenKind::Unnamed, Some(ci)))?;
    let url = endpoint(&Secret::named(AZURE_REQUEST_URL, url.to_owned()), ci)?;
    let token = carried(Secret::named(AZURE_ACCESS_TOKEN, token.to_owned()), ci)?;
    let url = parameter(url, "api-version", AZURE_API_VERSION);
    let url = parameter(url, "serviceConnectionId", connection);
    let request = Request::new(Method::Post, url.into())
        .replacing("Content-Type", SecretText::plain(media::JSON))
        .accepting(media::JSON)
        .bearer(&token)
        .at_most(MOST_ANSWER_BYTES);
    Ok(Found::Asked(Asking {
        request,
        field: AZURE_FIELD,
        audience: ask.audience.clone(),
        ci,
    }))
}

/// `token`, which the request for an ID token of `ci` is made with,
/// checked as one a header carries as it is written.
///
/// # Errors
///
/// [`IdTokenKind::BadToken`] where it is not.
fn carried(token: Secret<String>, ci: Ci) -> Result<Credential, IdTokenError> {
    Credential::new(token).map_err(|_| IdTokenError::new(IdTokenKind::BadToken, Some(ci)))
}

/// The URL a request goes to: the secret one it is made of, as an
/// endpoint, and what is added to its query after it, as text.
struct Url {
    secret: Secret<String>,
    query: bool,
    added: String,
}

impl From<Url> for SecretText {
    fn from(url: Url) -> Self {
        Self::secret(url.secret).and(url.added)
    }
}

/// `url` as an endpoint a token may be sent to: `https`, or plain `http`
/// to this machine alone, as a runner on it serves. It keeps the name of
/// the secret it was read from.
fn endpoint(url: &Secret<String>, ci: Ci) -> Result<Url, IdTokenError> {
    let base = Base::endpoint(url.expose(), Plain::Loopback)
        .map_err(|refused| IdTokenError::address(refused.reason(), ci))?;
    let written = base.as_str().to_owned();
    Ok(Url {
        query: written.contains('?'),
        secret: url.derived(written),
        added: String::new(),
    })
}

/// `url` with `name=value` as its query's next parameter, or as its query
/// where it has none, the value percent-encoded.
fn parameter(mut url: Url, name: &str, value: &str) -> Url {
    url.added.push(if url.query { '&' } else { '?' });
    url.query = true;
    url.added.push_str(name);
    url.added.push('=');
    url.added
        .push_str(&percent::encode(value.as_bytes(), Kept::UNRESERVED));
    url
}

/// The request for the run's ID token, and how its answer is read.
///
/// It is a [`Flow`] of one request, so `lunarlight_http::run` sends it
/// through any client.
pub struct Asking {
    request: Request,
    field: &'static str,
    audience: Option<String>,
    ci: Ci,
}

impl Asking {
    /// GitHub Actions' request for the run's ID token, of the request URL
    /// and the request token a caller holds itself, such as in a store of
    /// its own rather than in the job's variables: what [`id_token`] asks
    /// with on GitHub Actions. Each keeps its name, which the text of the
    /// request's URL and of its header show in its place.
    ///
    /// ```
    /// use lunarlight_ci::{Ask, Asking, Ci};
    /// use lunarlight_secret::Secret;
    ///
    /// let url = Secret::named("TOKEN_URL", "https://token.actions.example/idtoken".to_owned());
    /// let token = Secret::named("TOKEN", "an-invented-request-token".to_owned());
    /// let asking = Asking::github(&url, token, &Ask::new().audience("sts.example"))?;
    /// assert_eq!(asking.ci(), Ci::GithubActions);
    /// let request = asking.request();
    /// let shown = format!("{request:?} {}", request.url);
    /// assert!(shown.contains("[REDACTED:TOKEN_URL]?audience=sts.example"));
    /// assert!(!shown.contains("an-invented"));
    /// # Ok::<(), lunarlight_ci::IdTokenError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`IdTokenKind::Address`] where the URL is not `https`, or plain
    /// `http` to this machine: the request token would go in clear to any
    /// host; or where it has another fault, which [`IdTokenError::fault`]
    /// says. [`IdTokenKind::BadToken`] where the request token holds a
    /// character its header cannot carry as it is written.
    pub fn github(
        url: &Secret<String>,
        token: Secret<String>,
        ask: &Ask,
    ) -> Result<Self, IdTokenError> {
        asked_of_github(url, token, ask, Ci::GithubActions)
    }

    /// The request to send: its URL and its bearer token are secrets, which
    /// its `Debug` and `Display` redact.
    #[must_use]
    pub fn request(&self) -> Request {
        self.request.clone()
    }

    /// The CI that is asked.
    #[must_use]
    pub const fn ci(&self) -> Ci {
        self.ci
    }

    /// The token `response` answers.
    ///
    /// # Errors
    ///
    /// [`IdTokenKind::Refused`] where the status is no success, quoting
    /// what the CI said with every credential withheld;
    /// [`IdTokenKind::TooLong`] where the answer is longer than is read;
    /// [`IdTokenKind::Unanswered`] where it is not JSON with the token as
    /// text where the CI writes it; [`IdTokenKind::Unreadable`] where the
    /// token is longer than [`MOST_ID_TOKEN_BYTES`], or no JWT whose claims
    /// are a JSON object; and [`IdTokenKind::Audience`] where an audience
    /// was asked and the token's `aud` does not name it.
    pub fn read(&self, response: &Response) -> Result<Secret<String>, IdTokenError> {
        let body = response
            .json_body(MediaReading::Lenient)
            .map_err(|call| IdTokenError::called(call, self.ci))?;
        let unanswered = || IdTokenError::new(IdTokenKind::Unanswered, Some(self.ci));
        let answer: Value = serde_json::from_slice(body).map_err(|_| unanswered())?;
        let token = answer
            .get(self.field)
            .and_then(Value::as_str)
            .filter(|token| !token.is_empty())
            .ok_or_else(unanswered)?;
        checked(token, self.audience.as_deref(), self.ci)
    }
}

/// Shows the CI and the audience; the request it holds shows its URL and
/// its token redacted.
impl fmt::Debug for Asking {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Asking")
            .field("ci", &self.ci)
            .field("request", &self.request)
            .field("audience", &self.audience)
            .finish_non_exhaustive()
    }
}

impl Flow for Asking {
    type Output = Secret<String>;
    type Error = IdTokenError;

    fn start(&mut self) -> Request {
        self.request()
    }

    fn answer(&mut self, response: Response) -> Result<Step<Secret<String>>, IdTokenError> {
        self.read(&response).map(Step::Done)
    }

    /// Unreachable, naming the CI that was asked.
    fn unanswered(&self, http: HttpError) -> IdTokenError {
        IdTokenError::unreachable(http, Some(self.ci))
    }
}

/// `token` as the run's ID token, where it is a JWT of at most
/// [`MOST_ID_TOKEN_BYTES`] whose claims are a JSON object, meant for
/// `audience` where one is asked. Its signature is the party's that takes
/// it to check, against the CI's keys.
fn checked(token: &str, audience: Option<&str>, ci: Ci) -> Result<Secret<String>, IdTokenError> {
    let claims = Compact::read_within(token, MOST_ID_TOKEN_BYTES)
        .and_then(|read| read.unverified_claims())
        .map_err(|_| IdTokenError::new(IdTokenKind::Unreadable, Some(ci)))?;
    if let Some(audience) = audience {
        let named = match claims.get("aud") {
            Some(Value::String(one)) => one == audience,
            Some(Value::Array(many)) => many.iter().any(|one| one.as_str() == Some(audience)),
            _ => false,
        };
        if !named {
            return Err(IdTokenError::new(IdTokenKind::Audience, Some(ci)));
        }
    }
    Ok(Secret::named("the run's ID token", token.to_owned()))
}

/// Why the run's ID token was not had.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum IdTokenKind {
    /// No CI here runs the job, as its variables say.
    NoCi,
    /// The job's CI hands it no token in a way read here, unless the caller
    /// names the variable that holds one.
    Unsupported,
    /// The CI leaves the choice to the job: GitLab CI's token is in the
    /// variable its `id_tokens` names, and Azure Pipelines' is for the
    /// service connection a task names. The caller names it.
    Unnamed,
    /// The variable that holds the token is not set.
    NotSet,
    /// The variables a request for the token is made of are not set: on
    /// GitHub Actions the job is not granted `id-token: write`, and on
    /// Azure Pipelines the step's environment does not map
    /// `System.AccessToken`.
    NotGranted,
    /// The token a request for one is made with holds a byte that is not
    /// printable ASCII or a space, or a space at an end, so its header
    /// cannot carry it as it is written.
    BadToken,
    /// The URL to ask is refused: it is not `https`, nor plain `http` to
    /// this machine, or it has a login or another fault, which
    /// [`IdTokenError::fault`] says.
    Address,
    /// The CI answered with a status that is no success.
    Refused,
    /// The CI's answer is longer than is read.
    TooLong,
    /// The CI's answer is not JSON with the token where it writes it.
    Unanswered,
    /// The token is no JWT of at most [`MOST_ID_TOKEN_BYTES`] whose claims
    /// are a JSON object.
    Unreadable,
    /// The token is not meant for the audience asked.
    Audience,
    /// Nothing answered the request, as [`IdTokenError::unanswered_by`] says.
    Unreachable,
}

impl IdTokenKind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NoCi => "no_ci",
            Self::Unsupported => "unsupported",
            Self::Unnamed => "unnamed",
            Self::NotSet => "not_set",
            Self::NotGranted => "not_granted",
            Self::BadToken => "bad_token",
            Self::Address => "address",
            Self::Refused => "refused",
            Self::TooLong => "too_long",
            Self::Unanswered => "unanswered",
            Self::Unreadable => "unreadable",
            Self::Audience => "audience",
            Self::Unreachable => "unreachable",
        }
    }
}

/// Why the run's ID token was not had: the [`IdTokenKind`], the CI, what is
/// wrong with the URL to ask, and for a refusal the status and what the CI
/// said, withheld.
///
/// It quotes no token, no request token and no URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdTokenError {
    kind: IdTokenKind,
    ci: Option<Ci>,
    fault: Option<Fault>,
    answered: ServiceAnswer,
}

impl IdTokenError {
    const fn new(kind: IdTokenKind, ci: Option<Ci>) -> Self {
        Self {
            kind,
            ci,
            fault: None,
            answered: ServiceAnswer::NONE,
        }
    }

    /// The URL `ci` is asked at is refused for `fault`.
    fn address(fault: Fault, ci: Ci) -> Self {
        Self {
            fault: Some(fault),
            ..Self::new(IdTokenKind::Address, Some(ci))
        }
    }

    /// The answer to the request was not one to read a token from.
    fn called(call: CallError, ci: Ci) -> Self {
        let kind = match call.kind() {
            "too_long" => IdTokenKind::TooLong,
            "not_json" => IdTokenKind::Unanswered,
            _ => IdTokenKind::Refused,
        };
        Self {
            answered: ServiceAnswer::from(call),
            ..Self::new(kind, Some(ci))
        }
    }

    /// Why it was not had.
    #[must_use]
    pub const fn reason(&self) -> IdTokenKind {
        self.kind
    }

    /// Why, in `snake_case`, as [`IdTokenKind::name`] says it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The CI the job runs in, where one runs it.
    #[must_use]
    pub const fn ci(&self) -> Option<Ci> {
        self.ci
    }

    /// What is wrong with the URL to ask, where the reason is
    /// [`IdTokenKind::Address`], so a login in it is told from plain HTTP.
    /// The URL itself is in no error, as what it holds may be a credential.
    #[must_use]
    pub const fn fault(&self) -> Option<Fault> {
        self.fault
    }
}

impl IdTokenError {
    /// Nothing answered the request to `ci`, as `http` says.
    fn unreachable(http: HttpError, ci: Option<Ci>) -> Self {
        Self {
            answered: ServiceAnswer::unanswered(http),
            ..Self::new(IdTokenKind::Unreachable, ci)
        }
    }
}

/// Unreachable, with no CI named: a client's error does not say which CI
/// was asked. [`Asking`] names it, where `lunarlight_http::run` sends it.
impl From<HttpError> for IdTokenError {
    fn from(http: HttpError) -> Self {
        Self::unreachable(http, None)
    }
}

impl fmt::Display for IdTokenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ci = self.ci.map_or("the CI", Ci::title);
        match self.kind {
            IdTokenKind::NoCi => {
                f.write_str("no CI known here runs this job, so it has no ID token")
            }
            IdTokenKind::Unsupported => write!(
                f,
                "{ci} hands a job no ID token in a way read here; name the variable that holds one"
            ),
            IdTokenKind::Unnamed if self.ci == Some(Ci::AzurePipelines) => write!(
                f,
                "{ci} makes an ID token for a service connection; name it, or run the step in a task that sets {AZURE_SERVICE_CONNECTION}"
            ),
            IdTokenKind::Unnamed => write!(
                f,
                "{ci} holds an ID token in the variable the job's id_tokens names; name that variable"
            ),
            IdTokenKind::NotSet => write!(f, "{ci} set no variable that holds the ID token"),
            IdTokenKind::NotGranted if self.ci == Some(Ci::AzurePipelines) => write!(
                f,
                "{ci} hands this step no {AZURE_REQUEST_URL} and {AZURE_ACCESS_TOKEN}; map System.AccessToken into the step's environment"
            ),
            IdTokenKind::NotGranted => write!(
                f,
                "{ci} hands this job no {GITHUB_REQUEST_URL} and {GITHUB_REQUEST_TOKEN}; give the job write access to id-token in its permissions"
            ),
            IdTokenKind::BadToken => write!(
                f,
                "{}, so no ID token is asked of {ci}",
                Credential::REFUSED
            ),
            IdTokenKind::Address => {
                write!(f, "{ci} names an address for ID tokens that is refused")?;
                match self.fault {
                    Some(fault) => write!(f, ": {fault}"),
                    None => Ok(()),
                }
            }
            IdTokenKind::Refused => {
                write!(f, "{ci} refused the request for an ID token")?;
                if let Some(status) = self.status() {
                    write!(f, " with {status}")?;
                }
                if let Some(said) = self.said().filter(|said| !said.as_str().is_empty()) {
                    write!(f, ": {said}")?;
                }
                Ok(())
            }
            IdTokenKind::TooLong => write!(
                f,
                "{ci} answered the request for an ID token with more than is read{}",
                self.answered.clause()
            ),
            IdTokenKind::Unanswered => {
                write!(f, "{ci} answered the request for an ID token with no token")
            }
            IdTokenKind::Unreadable => write!(
                f,
                "the ID token from {ci} is no JWT of at most {MOST_ID_TOKEN_BYTES} bytes"
            ),
            IdTokenKind::Audience => {
                write!(
                    f,
                    "the ID token from {ci} is not meant for the audience asked"
                )
            }
            IdTokenKind::Unreachable => match self.answered.unanswered_by() {
                Some(http) => write!(f, "the request for an ID token went unanswered: {http}"),
                None => f.write_str("the request for an ID token went unanswered"),
            },
        }
    }
}

lunarlight_http::answers!(IdTokenError.answered:
    status,
    said,
    unanswered_by,
    /// Nothing where the answer names no limit. A message names it.
    most,
);

impl std::error::Error for IdTokenError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.answered.source()
    }
}

#[cfg(test)]
mod tests;
