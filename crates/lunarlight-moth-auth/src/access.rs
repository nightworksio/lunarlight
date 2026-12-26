//! The access tokens of an authorization server's, such as a company's
//! sign-in server: each request's checked by an admission, and taken by a
//! handler that names the scopes it needs.

use std::any::type_name;
use std::fmt;
use std::marker::PhantomData;
use std::ops::Deref;
use std::sync::Arc;

use http::header::{CONTENT_TYPE, WWW_AUTHENTICATE};
use http::request::Parts;
use http::{Extensions, HeaderMap, HeaderValue, StatusCode};
use lunarlight_clock::Clock;
use lunarlight_crypto::{DynVerifier, Verifier};
use lunarlight_http::{DynHttp, Http};
use lunarlight_moth::{
    Admission, App, Extract, FeatureRefusal, Hold, Incoming, Need, Refusal, Response, RouteError,
    Wiring, mark_admitted,
};
use lunarlight_oauth::{
    AccessTokens, BearerChallenge, BearerFault, Error, Introspector, ProtectedResource, Refused,
};
use lunarlight_signin::{Bearers, SignInRefusal};

/// The path every metadata document of an API is under (RFC 9728, section
/// 3.1), as each well-known one is (RFC 8615).
const WELL_KNOWN: &str = "/.well-known/";

/// The scopes a route needs of the access token it is called with, as a
/// type of the application's: `()` needs none.
///
/// A route names them where it takes its [`AccessToken`], so what a client
/// is told it lacks is what the route asks.
///
/// ```
/// use lunarlight_moth_auth::{AccessToken, Scopes};
///
/// /// What writing a note needs.
/// struct Writes;
///
/// impl Scopes for Writes {
///     const SCOPES: &[&str] = &["notes:write"];
/// }
///
/// async fn write(token: AccessToken<Writes>) -> String {
///     token.subject().unwrap_or_default().to_owned()
/// }
/// # drop(write);
/// ```
pub trait Scopes {
    /// Each scope that is needed, as its issuer writes it.
    const SCOPES: &[&str];
}

impl Scopes for () {
    const SCOPES: &[&str] = &[];
}

/// The access token a request carries, as [`AppAuth::access_tokens`] checked
/// it: the `AccessToken` of `lunarlight-oauth`, with every scope `S` names.
///
/// A handler takes it as an argument. A request with no token, with one that
/// is refused or with one that lacks a scope is answered with the refusal in
/// the handler's place, and with the challenge that says which scopes the
/// route needs and where the API says who issues its tokens (RFC 6750 and
/// RFC 9728).
///
/// [`AppAuth::access_tokens`]: crate::AppAuth::access_tokens
pub struct AccessToken<S = ()> {
    says: Arc<lunarlight_oauth::AccessToken>,
    scopes: PhantomData<fn() -> S>,
}

impl<S: Scopes> AccessToken<S> {
    /// The access token admitted beside a request whose `extensions` are
    /// these: for a connection a host holds past the router, whose request
    /// the application admitted as it admits any.
    ///
    /// # Errors
    ///
    /// The refusal of the token the request carried, of its having none, or
    /// of its lacking a scope, each a [`Refusal::Feature`] made of an
    /// [`AccessRefused`]; and [`Refusal::Unwired`] where the application
    /// admits no access token.
    pub fn admitted(extensions: &Extensions) -> Result<Self, Refusal> {
        let Some(Presented { resource, found }) = extensions.get::<Presented>() else {
            return Err(Refusal::Unwired { need: need() });
        };
        let granted = found.clone().and_then(|says| {
            let granted = says.granted(S::SCOPES).map(|()| says);
            granted.map_err(AccessRefused::Refused)
        });
        match granted {
            Ok(says) => Ok(Self {
                says,
                scopes: PhantomData,
            }),
            Err(refused) => Err(refused.answered(challenge::<S>().resource(resource))),
        }
    }
}

impl<S> Deref for AccessToken<S> {
    type Target = lunarlight_oauth::AccessToken;

    fn deref(&self) -> &Self::Target {
        &self.says
    }
}

/// Whatever its scopes are, one more holder of it.
impl<S> Clone for AccessToken<S> {
    fn clone(&self) -> Self {
        Self {
            says: Arc::clone(&self.says),
            scopes: PhantomData,
        }
    }
}

/// As the engine's shows itself: nothing of a person.
impl<S> fmt::Debug for AccessToken<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.says, f)
    }
}

impl<C, S: Scopes> Extract<C> for AccessToken<S> {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        let wiring = Wiring::of(need());
        if challenge::<S>().header().is_ok() {
            return wiring;
        }
        // A scope no token could be granted would refuse every request.
        let scopes = type_name::<S>();
        wiring.and(Wiring::of(Need::fault(format!(
            "an access token with the scopes of `{scopes}`, one of which is no scope"
        ))))
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        Self::admitted(incoming.extensions())
    }
}

/// What a route that takes an access token asks of its application.
fn need() -> Need {
    Need::admission::<AccessAdmission>("an access token", "`AppAuth::access_tokens`")
}

/// The challenge that names each scope of `S`.
fn challenge<S: Scopes>() -> BearerChallenge {
    let scopes = S::SCOPES.iter();
    scopes.fold(BearerChallenge::new(), |challenge, scope| {
        challenge.scope(scope)
    })
}

/// Why a request's access token does not let it past.
///
/// Whoever sent it is told no more than its [`kind`](Self::kind), its
/// sentence and its challenge. Which claim was wrong is the log's, since an
/// answer that tells a wrong audience from a wrong signature helps whoever
/// forges one.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AccessRefused {
    /// The request carries none.
    Absent,
    /// Its `Authorization` cannot be read, is there twice, or is of the
    /// `Bearer` scheme with no token.
    Unread,
    /// What checked the token refused it, or could not check it.
    Refused(Refused),
}

impl AccessRefused {
    /// Its kind, in `snake_case`: `no_access_token`, `unread_access_token`,
    /// `insufficient_scope`, `unchecked_access_token` or
    /// `refused_access_token`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Absent => "no_access_token",
            Self::Unread => "unread_access_token",
            Self::Refused(Refused::Scope) => "insufficient_scope",
            Self::Refused(Refused::Unchecked(_)) => "unchecked_access_token",
            Self::Refused(_) => "refused_access_token",
        }
    }

    /// The status the request is answered with: `401`, but `400` for one
    /// that cannot be read, `403` for a scope that is missing, and `503`
    /// where the token's issuer could not be asked.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        match self {
            Self::Unread => StatusCode::BAD_REQUEST,
            Self::Refused(Refused::Scope) => StatusCode::FORBIDDEN,
            Self::Refused(Refused::Unchecked(_)) => StatusCode::SERVICE_UNAVAILABLE,
            Self::Absent | Self::Refused(_) => StatusCode::UNAUTHORIZED,
        }
    }

    /// The reason of what checked the token, for the log: the refusal's own
    /// kind, or why its issuer did not say.
    #[must_use]
    pub fn cause(&self) -> Option<&'static str> {
        match self {
            Self::Absent | Self::Unread => None,
            Self::Refused(refused) => Some(refused.unchecked().map_or(refused.kind(), Error::kind)),
        }
    }

    /// What happened, what it means and what to do.
    #[must_use]
    pub const fn explanation(&self) -> [&'static str; 3] {
        match self {
            Self::Absent => [
                "The request needs an access token.",
                "Nothing was done.",
                "Ask the authorization server the challenge leads to for one, and send it as a bearer token.",
            ],
            Self::Unread => [
                "The request's credentials cannot be read.",
                "Nothing was done.",
                "Send one `Authorization` field, of the word `Bearer` and one access token.",
            ],
            Self::Refused(Refused::Scope) => [
                "The access token does not reach this far.",
                "Nothing was done.",
                "Ask for a token with the scopes the challenge names.",
            ],
            Self::Refused(Refused::Unchecked(_)) => [
                "The access token could not be checked.",
                "Nothing was done, and the token may be good.",
                "Send the request again later.",
            ],
            Self::Refused(_) => [
                "The access token is not accepted.",
                "Nothing was done.",
                "Ask the authorization server for another one, for this API.",
            ],
        }
    }

    /// What the challenge names as wrong: nothing for a request that
    /// carries no token (RFC 6750, section 3.1).
    const fn fault(&self) -> Option<BearerFault> {
        match self {
            Self::Absent => None,
            Self::Unread => Some(BearerFault::InvalidRequest),
            Self::Refused(refused) => refused.fault(),
        }
    }

    /// The refusal as the core answers it, with `challenge` where the
    /// client could do something about it: a token that was not checked is
    /// challenged with nothing.
    fn answered(self, challenge: BearerChallenge) -> Refusal {
        let challenge = match self.fault() {
            Some(fault) => challenge.fault(fault),
            None => challenge,
        };
        let [what, means, todo] = self.explanation();
        let (kind, status, cause) = (self.kind(), self.status(), self.cause());
        let refused = FeatureRefusal::new(self, kind, status)
            .because(cause)
            .explained(what, means, todo);
        // A challenge that cannot be written is of a scope that is none,
        // whose application does not start.
        let written = challenge.header().ok();
        let written = written.and_then(|value| HeaderValue::try_from(value).ok());
        Refusal::from(match written {
            Some(value) if status != StatusCode::SERVICE_UNAVAILABLE => {
                refused.header(WWW_AUTHENTICATE, value)
            }
            _ => refused,
        })
    }
}

impl fmt::Display for AccessRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Absent => "the request carries no access token",
            Self::Unread => "the request's credentials cannot be read",
            Self::Refused(Refused::Scope) => "the access token lacks a scope the route needs",
            Self::Refused(Refused::Unchecked(_)) => "the access token could not be checked",
            Self::Refused(_) => "the access token is not accepted",
        })
    }
}

impl std::error::Error for AccessRefused {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Refused(refused) => Some(refused),
            Self::Absent | Self::Unread => None,
        }
    }
}

/// An API reached with the access tokens of an authorization server, for
/// [`AppAuth::access_tokens`](crate::AppAuth::access_tokens): what the API
/// says of itself, and what checks each token.
pub struct ApiAccess {
    admission: AccessAdmission,
    /// The path of the API's metadata.
    path: String,
    /// The metadata, as JSON.
    document: String,
}

impl ApiAccess {
    /// The API `resource`, whose tokens are JWTs (RFC 9068) that `tokens`
    /// accepts: each is checked through `verifier` at the time `clock`
    /// reads, under the keys its issuer publishes, asked for through
    /// `http`.
    ///
    /// Each issuer of `tokens` is one the API's metadata names, besides
    /// those `resource` names itself.
    ///
    /// # Errors
    ///
    /// As [`ProtectedResource::document`] says.
    pub fn signed<H, T, V>(
        resource: ProtectedResource,
        tokens: AccessTokens,
        http: H,
        clock: T,
        verifier: V,
    ) -> Result<Self, Error>
    where
        H: Http + Send + 'static,
        T: Clock + Send + 'static,
        V: Verifier + Send + 'static,
    {
        let resource = tokens.issuers().fold(resource, |resource, issuer| {
            let mut named = resource.authorization_servers().iter();
            if named.any(|named| named == issuer) {
                resource
            } else {
                resource.authorization_server(issuer)
            }
        });
        let check = Check::Signed(tokens, Box::new(verifier));
        Self::of(resource, check, http, clock)
    }

    /// The API `resource`, whose tokens say nothing by themselves:
    /// `introspector` asks their issuer after each through `http` (RFC
    /// 7662), at the time `clock` reads.
    ///
    /// The issuer is one `resource` names, as an answer need not.
    ///
    /// # Errors
    ///
    /// As [`ProtectedResource::document`] says.
    pub fn introspected<H, T>(
        resource: ProtectedResource,
        introspector: Introspector,
        http: H,
        clock: T,
    ) -> Result<Self, Error>
    where
        H: Http + Send + 'static,
        T: Clock + Send + 'static,
    {
        Self::of(resource, Check::Asked(Box::new(introspector)), http, clock)
    }

    /// The API `resource`, whose tokens `check` checks.
    fn of<H, T>(resource: ProtectedResource, check: Check, http: H, clock: T) -> Result<Self, Error>
    where
        H: Http + Send + 'static,
        T: Clock + Send + 'static,
    {
        // A token is read from the `Authorization` alone, which the
        // metadata says where the application says nothing else.
        let resource = match resource.bearer_methods() {
            Some(_) => resource,
            None => resource.bearer_method("header"),
        };
        let document = resource.document()?;
        let url = resource.metadata_url();
        let path = url.split_once(WELL_KNOWN).map_or("", |(_, path)| path);
        // A query is no part of a path, and two APIs that differ by one are
        // two applications'.
        let path = path.split_once('?').map_or(path, |(path, _)| path);
        Ok(Self {
            path: format!("{WELL_KNOWN}{path}"),
            document,
            admission: AccessAdmission {
                resource: Arc::new(resource),
                check,
                http: Box::new(http),
                clock: Box::new(clock),
            },
        })
    }

    /// `app`, admitting the API's tokens and answering its metadata.
    pub(crate) fn mounted<C, K>(self, app: App<C, K>) -> Result<App<C, K>, RouteError>
    where
        C: Send + Sync + 'static,
        K: Hold,
    {
        let Self {
            admission,
            path,
            document,
        } = self;
        app.admitting(admission).get(&path, move || {
            let mut response = Response::new(document.clone().into_bytes());
            let json = HeaderValue::from_static("application/json");
            response.headers_mut().insert(CONTENT_TYPE, json);
            std::future::ready(response)
        })
    }
}

/// The API and where its metadata is answered, and nothing of what asks its
/// issuer.
impl fmt::Debug for ApiAccess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ApiAccess")
            .field("resource", &self.admission.resource.resource())
            .field("metadata", &self.path)
            .finish_non_exhaustive()
    }
}

/// What checks a token.
enum Check {
    /// Its own signature, under a key its issuer publishes.
    Signed(AccessTokens, Box<dyn DynVerifier + Send>),
    /// Its issuer, asked after it.
    Asked(Box<Introspector>),
}

/// The admission of access tokens. Its ports are trait objects, so it is
/// one type whatever they are, and the core keeps one of it per
/// application.
pub(crate) struct AccessAdmission {
    resource: Arc<ProtectedResource>,
    check: Check,
    http: Box<dyn DynHttp + Send>,
    clock: Box<dyn Clock + Send>,
}

impl AccessAdmission {
    /// What the access token `headers` carry says, once it was checked.
    async fn found(
        &self,
        headers: &HeaderMap,
    ) -> Result<Arc<lunarlight_oauth::AccessToken>, AccessRefused> {
        let presented = Bearers::presented(headers).map_err(|refused| match refused {
            SignInRefusal::NoBearer => AccessRefused::Absent,
            _ => AccessRefused::Unread,
        })?;
        let (http, clock) = (&*self.http, &*self.clock);
        let presented = presented.expose();
        let says = match &self.check {
            Check::Signed(tokens, verifier) => tokens.check(http, clock, verifier, presented).await,
            Check::Asked(introspector) => introspector.check(http, clock, presented).await,
        };
        says.map(Arc::new).map_err(AccessRefused::Refused)
    }
}

impl Admission for AccessAdmission {
    async fn admit(&self, request: &mut Parts) {
        let found = self.found(&request.headers).await;
        // What is answered to a token that held is its bearer's alone.
        if found.is_ok() {
            mark_admitted(request);
        }
        let resource = Arc::clone(&self.resource);
        request.extensions.insert(Presented { resource, found });
    }
}

/// What a request's access token was found to be, put beside the request by
/// its admission, and the API a refusal's challenge names.
#[derive(Clone)]
struct Presented {
    resource: Arc<ProtectedResource>,
    found: Result<Arc<lunarlight_oauth::AccessToken>, AccessRefused>,
}

#[cfg(test)]
mod tests;
