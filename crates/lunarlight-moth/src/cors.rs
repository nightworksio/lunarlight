//! Cross-origin resource sharing: which pages of other origins a browser
//! lets read the application's answers, and the preflight it asks first.

use std::fmt;
use std::time::Duration;

use http::header::{
    ACCESS_CONTROL_ALLOW_CREDENTIALS, ACCESS_CONTROL_ALLOW_HEADERS, ACCESS_CONTROL_ALLOW_METHODS,
    ACCESS_CONTROL_ALLOW_ORIGIN, ACCESS_CONTROL_EXPOSE_HEADERS, ACCESS_CONTROL_MAX_AGE,
    ACCESS_CONTROL_REQUEST_HEADERS, ACCESS_CONTROL_REQUEST_METHOD, AUTHORIZATION, AsHeaderName,
    COOKIE, ORIGIN, VARY,
};
use http::request::Parts;
use http::{HeaderMap, HeaderName, HeaderValue, Method};
use lunarlight_http::base::origin_of;
use lunarlight_http::{Base, Plain};

use crate::answer::vary_by;

/// What an answer to a preflight varies by: the origin it is asked from,
/// and the method and the headers it asks for, each of which may turn a
/// yes into a no.
const PREFLIGHT_VARIES: &str =
    "origin, access-control-request-method, access-control-request-headers";

/// What an answer to any other request varies by, where the origins are
/// listed: whether it lets the page read it depends on the page's origin.
const VARIES: &str = "origin";

/// The origins whose pages may read the answers.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Origins {
    /// Every page's, answered `*`.
    Any,
    /// These, each as `origin_of` writes one.
    Listed(Vec<String>),
}

/// Which pages of other origins a browser lets read the application's
/// answers, and what they may send (the Fetch standard's CORS protocol).
///
/// A browser sends a page's request to another origin with an `Origin`,
/// and hands the page the answer only where the answer says the page's
/// origin may read it. A request a form could not send, of another method
/// or with headers of its own, it asks about first, in a preflight: an
/// `OPTIONS` with the method and the headers it means to send. The
/// application answers a preflight itself, before any route, `204` where
/// its origin, its method and its headers are let in and refused `403` as
/// [`Refusal::Preflight`](crate::Refusal::Preflight) where any is not, so
/// a route of `OPTIONS` answers no preflight. A method a form sends,
/// `GET`, `HEAD` or `POST`, is let in without being listed, as a browser
/// asks for it only where a header asks too.
///
/// CORS says what a page may read, not what may be sent: a request of an
/// origin that is not let in is still answered, without the headers that
/// let the page read the answer. What refuses a request from another page
/// is the guard [`App::listening`](crate::App::listening) sets, which lets
/// in the origins this lets in.
///
/// ```
/// use std::time::Duration;
///
/// use http::{Method, header};
/// use lunarlight_moth::Cors;
///
/// let cors = Cors::origins(["https://app.example"])?
///     .methods([Method::PUT, Method::DELETE])
///     .headers([header::CONTENT_TYPE, header::AUTHORIZATION])
///     .exposed([header::RETRY_AFTER])
///     .credentials()?
///     .max_age(Duration::from_secs(600));
/// assert!(Cors::origins(["https://app.example/settings"]).is_err());
/// assert!(Cors::any().credentials().is_err());
/// # Ok::<(), lunarlight_moth::CorsError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cors {
    origins: Origins,
    methods: Vec<Method>,
    headers: Vec<HeaderName>,
    exposed: Vec<HeaderName>,
    credentialed: bool,
    max_age: Option<Duration>,
}

impl Cors {
    /// Every page may read the answers, which say so with `*`. A browser
    /// sends no cookie and no login with such a request, so it lets in
    /// pages of anyone for an API whose callers carry a token of their
    /// own. Where the application declares where it listens, a request
    /// from such a page goes unless it carries a credential its browser
    /// added of its own, a cookie or a login of a scheme the browser keeps,
    /// which is what a page of another site would ride on.
    #[must_use]
    pub const fn any() -> Self {
        Self::of(Origins::Any)
    }

    /// The pages of `origins` may read the answers, and none other: each
    /// an origin such as `https://app.example`, `http` or `https` and an
    /// authority with nothing after it but a `/`, and compared as a
    /// browser writes one, its scheme and host in lower case and its port
    /// only where it is not its scheme's own. Every answer varies by
    /// `Origin`, so that a cache keeps one per origin.
    ///
    /// # Errors
    ///
    /// [`CorsError::Origin`] where one of `origins` is no origin alone.
    pub fn origins<'o>(origins: impl IntoIterator<Item = &'o str>) -> Result<Self, CorsError> {
        let listed = origins
            .into_iter()
            .map(|origin| {
                Base::new(origin, Plain::Allowed)
                    .ok()
                    .filter(Base::is_origin)
                    .map(|base| base.origin())
                    .ok_or(CorsError::Origin)
            })
            .collect::<Result<Vec<String>, CorsError>>()?;
        Ok(Self::of(Origins::Listed(listed)))
    }

    /// The policy that lets `origins` in, and nothing else.
    const fn of(origins: Origins) -> Self {
        Self {
            origins,
            methods: Vec::new(),
            headers: Vec::new(),
            exposed: Vec::new(),
            credentialed: false,
            max_age: None,
        }
    }

    /// The same, letting a page send `methods` besides those it let in:
    /// `PUT`, `PATCH` or `DELETE`, which a browser asks about first.
    #[must_use]
    pub fn methods(mut self, methods: impl IntoIterator<Item = Method>) -> Self {
        add(&mut self.methods, methods);
        self
    }

    /// The same, letting a page send the headers `names` besides those it
    /// let in: `content-type` for a JSON body, `authorization` for a
    /// token, which a browser asks about first.
    #[must_use]
    pub fn headers(mut self, names: impl IntoIterator<Item = HeaderName>) -> Self {
        add(&mut self.headers, names);
        self
    }

    /// The same, letting a page read the headers `names` of an answer
    /// besides those it let it read: a page reads the few a browser lets
    /// any page read and these, such as `retry-after` or the request's id.
    #[must_use]
    pub fn exposed(mut self, names: impl IntoIterator<Item = HeaderName>) -> Self {
        add(&mut self.exposed, names);
        self
    }

    /// The same, letting a page send its cookies and its login with a
    /// request and read the answer to it.
    ///
    /// # Errors
    ///
    /// [`CorsError::Credentials`] where every origin is let in: a browser
    /// sends no credentials where any page may read the answer, and to
    /// answer each page that its own origin may would hand every site the
    /// sessions of whoever visits it.
    pub fn credentials(mut self) -> Result<Self, CorsError> {
        if self.origins == Origins::Any {
            return Err(CorsError::Credentials);
        }
        self.credentialed = true;
        Ok(self)
    }

    /// The same, letting a browser keep an answer to a preflight for
    /// `max_age`, in whole seconds, before it asks again. A browser keeps
    /// one for no longer than it chooses, a few seconds unless it is told.
    #[must_use]
    pub const fn max_age(mut self, max_age: Duration) -> Self {
        self.max_age = Some(max_age);
        self
    }

    /// Whether a request with `headers` from a page of another origin may
    /// pass the guard of where a request was sent: where the origins are
    /// listed, one whose one `Origin` is among them, written as a browser
    /// writes an origin; and where every origin is let in, one that carries
    /// no credential its browser added of its own.
    ///
    /// What a page of another site forges is a request its browser sends
    /// with the credentials the browser keeps for the application, its
    /// cookies and a login it answered a challenge with, which the page
    /// never sees. A CORS of every origin lets in pages of anyone for an
    /// API whose callers carry a token of their own, which a page can send
    /// only where it was given it; so such a request goes, as does a
    /// preflight, which carries no credential, and one with a credential
    /// its browser added does not.
    pub(crate) fn lets_past(&self, headers: &HeaderMap) -> bool {
        match &self.origins {
            Origins::Any => !ambient(headers),
            Origins::Listed(_) => {
                once(headers, &ORIGIN).is_some_and(|origin| self.lets_in_origin(origin))
            }
        }
    }

    /// Whether `origin`, as a browser's `Origin` writes it, is one it lets
    /// in.
    fn lets_in_origin(&self, origin: &str) -> bool {
        match &self.origins {
            Origins::Any => true,
            Origins::Listed(listed) => origin_of(origin).is_some_and(|normal| {
                normal.eq_ignore_ascii_case(origin) && listed.contains(&normal)
            }),
        }
    }

    /// What it makes of the request of `request`: the answer to its
    /// preflight where it is one, and the headers its answer carries
    /// whatever answers it.
    pub(crate) fn crossing(&self, request: &Parts) -> Crossing {
        let headers = &request.headers;
        let mut carried = HeaderMap::new();
        if request.method == Method::OPTIONS
            && headers.contains_key(ORIGIN)
            && headers.contains_key(ACCESS_CONTROL_REQUEST_METHOD)
        {
            carried.insert(VARY, HeaderValue::from_static(PREFLIGHT_VARIES));
            return Crossing {
                preflight: Some(self.preflight(headers)),
                carried,
            };
        }
        if matches!(self.origins, Origins::Listed(_)) {
            carried.insert(VARY, HeaderValue::from_static(VARIES));
        }
        if let Some(origin) = once(headers, &ORIGIN).filter(|origin| self.lets_in_origin(origin)) {
            self.let_read(origin, &mut carried);
            if let Some(names) = listed(&self.exposed) {
                carried.insert(ACCESS_CONTROL_EXPOSE_HEADERS, names);
            }
        }
        Crossing {
            preflight: None,
            carried,
        }
    }

    /// The headers of its answer to a preflight with `headers`, or why the
    /// preflight is refused.
    fn preflight(&self, headers: &HeaderMap) -> Result<HeaderMap, CorsRefused> {
        let origin = once(headers, &ORIGIN)
            .filter(|origin| self.lets_in_origin(origin))
            .ok_or(CorsRefused::Origin)?;
        let method = once(headers, &ACCESS_CONTROL_REQUEST_METHOD)
            .and_then(|method| Method::from_bytes(method.as_bytes()).ok())
            .ok_or(CorsRefused::Method)?;
        let simple = [Method::GET, Method::HEAD, Method::POST].contains(&method);
        if !simple && !self.methods.contains(&method) {
            return Err(CorsRefused::Method);
        }
        for value in headers.get_all(ACCESS_CONTROL_REQUEST_HEADERS) {
            let names = value.to_str().map_err(|_| CorsRefused::Headers)?;
            for name in names.split(',').map(|name| name.trim_matches([' ', '\t'])) {
                if name.is_empty() {
                    continue;
                }
                let name =
                    HeaderName::from_bytes(name.as_bytes()).map_err(|_| CorsRefused::Headers)?;
                if !self.headers.contains(&name) {
                    return Err(CorsRefused::Headers);
                }
            }
        }
        let mut answer = HeaderMap::new();
        self.let_read(origin, &mut answer);
        let methods: Vec<&str> = self.methods.iter().map(Method::as_str).collect();
        if let Some(methods) = written(&methods) {
            answer.insert(ACCESS_CONTROL_ALLOW_METHODS, methods);
        }
        if let Some(names) = listed(&self.headers) {
            answer.insert(ACCESS_CONTROL_ALLOW_HEADERS, names);
        }
        if let Some(seconds) = self
            .max_age
            .and_then(|max_age| HeaderValue::from_str(&max_age.as_secs().to_string()).ok())
        {
            answer.insert(ACCESS_CONTROL_MAX_AGE, seconds);
        }
        Ok(answer)
    }

    /// `headers` with what lets the page of `origin` read an answer: the
    /// origin, or `*` where every origin is let in, and that its
    /// credentials may be sent where they may.
    fn let_read(&self, origin: &str, headers: &mut HeaderMap) {
        let allowed = match self.origins {
            Origins::Any => Some(HeaderValue::from_static("*")),
            Origins::Listed(_) => HeaderValue::from_str(origin).ok(),
        };
        if let Some(allowed) = allowed {
            headers.insert(ACCESS_CONTROL_ALLOW_ORIGIN, allowed);
        }
        if self.credentialed {
            headers.insert(
                ACCESS_CONTROL_ALLOW_CREDENTIALS,
                HeaderValue::from_static("true"),
            );
        }
    }
}

/// What a policy made of a request.
#[derive(Debug)]
pub(crate) struct Crossing {
    /// Where the request is a preflight, the headers of the answer to it,
    /// or why it is refused.
    pub(crate) preflight: Option<Result<HeaderMap, CorsRefused>>,
    /// The headers its answer carries, whatever answers it.
    pub(crate) carried: HeaderMap,
}

impl Crossing {
    /// `answer`'s headers with those every answer to the request carries:
    /// `Vary` in one with any the answer names, and each of CORS's in place of
    /// one a handler wrote.
    pub(crate) fn carry(self, answer: &mut HeaderMap) {
        for (name, value) in &self.carried {
            if name == VARY {
                vary_by(answer, value.to_str().unwrap_or("*"));
            } else {
                answer.insert(name.clone(), value.clone());
            }
        }
    }
}

/// `items` added to `list`, each once.
pub(crate) fn add<T: PartialEq>(list: &mut Vec<T>, items: impl IntoIterator<Item = T>) {
    for item in items {
        if !list.contains(&item) {
            list.push(item);
        }
    }
}

/// The schemes of `Authorization` a browser answers a challenge with and
/// then sends again of its own, as no page asked it to.
const BROWSER_SCHEMES: [&str; 4] = ["basic", "digest", "negotiate", "ntlm"];

/// Whether `headers` carry a credential a browser adds of its own: a
/// `Cookie`, or an `Authorization` of a scheme a browser keeps, or one it
/// cannot read the scheme of. A bearer token, a key, or any scheme a
/// browser does not answer a challenge with, is the page's own.
fn ambient(headers: &HeaderMap) -> bool {
    headers.contains_key(COOKIE)
        || headers.get_all(AUTHORIZATION).iter().any(|value| {
            value.to_str().map_or(true, |value| {
                let scheme = value.trim_start().split(' ').next().unwrap_or_default();
                BROWSER_SCHEMES
                    .iter()
                    .any(|kept| kept.eq_ignore_ascii_case(scheme))
            })
        })
}

/// The value of the header `name` of `headers`, where it is sent once and
/// is text: a header a browser or a platform sends once, sent twice, says
/// nothing that can be trusted.
pub(crate) fn once<K: AsHeaderName>(headers: &HeaderMap, name: K) -> Option<&str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?;
    if values.next().is_some() {
        return None;
    }
    value.to_str().ok()
}

/// `names` as a header lists them, or none where there are none.
fn listed(names: &[HeaderName]) -> Option<HeaderValue> {
    let names: Vec<&str> = names.iter().map(HeaderName::as_str).collect();
    written(&names)
}

/// `tokens` as a header lists them, `, ` between them, or none where there
/// are none. A method and a header's name are tokens, which a header holds
/// as they are.
fn written(tokens: &[&str]) -> Option<HeaderValue> {
    if tokens.is_empty() {
        return None;
    }
    HeaderValue::from_str(&tokens.join(", ")).ok()
}

/// Why a policy of CORS cannot be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CorsError {
    /// An origin let in is no origin alone: no `http` or `https` URL with
    /// a host, or one with a path, a query or a login.
    Origin,
    /// Credentials are let in where every origin is.
    Credentials,
}

impl CorsError {
    /// The error's kind, in `snake_case`: what a caller matches on,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Origin => "origin",
            Self::Credentials => "credentials",
        }
    }
}

impl fmt::Display for CorsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Origin => {
                "an origin let in is not an http or https URL of a host with nothing after it"
            }
            Self::Credentials => "credentials are let in from every origin",
        })
    }
}

impl std::error::Error for CorsError {}

/// What of a preflight a policy of CORS does not let in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CorsRefused {
    /// Its `Origin` is not one it lets in, or is sent twice.
    Origin,
    /// The method it asks for is not one it lets in, or is no method.
    Method,
    /// A header it asks to send is not one it lets in, or is no header's
    /// name.
    Headers,
}

impl CorsRefused {
    /// The kind's name, in `snake_case`.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Origin => "origin",
            Self::Method => "method",
            Self::Headers => "headers",
        }
    }
}

impl fmt::Display for CorsRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Origin => "its origin is not one the application lets in",
            Self::Method => "the method it asks for is not one the application lets in",
            Self::Headers => "a header it asks to send is not one the application lets in",
        })
    }
}

#[cfg(test)]
mod tests;
