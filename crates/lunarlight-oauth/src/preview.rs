//! A request as it would be written, with every credential left empty,
//! for a caller that shows what it would send.

use lunarlight_http::{Method, Request};

/// A request as [`Grant::request`](crate::Grant::request),
/// [`DeviceAuthorization::request`](crate::DeviceAuthorization::request)
/// or [`Revocation::request`](crate::Revocation::request) writes it, with
/// every credential it carries left empty: for a caller that shows what it
/// would send, as a dry run does, holding no credential or not showing
/// one.
///
/// Each credential is written as an empty value in its place: a refresh
/// token, an assertion, a code and its verifier, a device code, a token
/// exchanged or revoked, a client's secret or assertion in the body, and
/// its secret in HTTP Basic,
/// which carries the client's id and an empty password. Everything else is
/// as the request writes it, header by header and the body byte for byte.
///
/// It is no [`Request`], and nothing here makes one of it, so no client
/// sends it: a request with a credential left empty is refused where it is
/// written. It holds no credential, so it is shown as it is.
///
/// The endpoint is shown as the caller wrote it, its query with it, since
/// what a dry run is for is to say where the request goes. One with a login
/// in it is refused; a key the caller put in its query would be shown.
///
/// ```
/// use lunarlight_oauth::{Client, Grant};
/// use lunarlight_secret::Secret;
///
/// // No refresh token is held, so none is shown.
/// let grant = Grant::refresh(Secret::new(String::new()));
/// let client = Client::post("app", Secret::named("CLIENT_SECRET", "s3cr3t"));
/// let preview = grant.preview("https://login.example/token", &client)?;
/// assert_eq!(
///     preview.body(),
///     "grant_type=refresh_token&refresh_token=&client_id=app&client_secret="
/// );
/// assert!(grant.request("https://login.example/token", &client).is_err());
/// # Ok::<(), lunarlight_oauth::Error>(())
/// ```
///
/// Nor is it made into one:
///
/// ```compile_fail
/// use lunarlight_http::Request;
/// use lunarlight_oauth::{Client, Grant};
/// use lunarlight_secret::Secret;
///
/// let grant = Grant::refresh(Secret::new(String::new()));
/// let preview = grant.preview("https://login.example/token", &Client::public("app"))?;
/// let request: Request = preview.into();
/// # Ok::<(), lunarlight_oauth::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    method: Method,
    url: String,
    headers: Vec<(String, String)>,
    body: String,
}

impl Preview {
    /// What `request` writes, which carries no credential that is not
    /// empty.
    pub(crate) fn of(request: &Request) -> Self {
        Self {
            method: request.method,
            url: request.url.expose().to_string(),
            headers: request
                .headers
                .iter()
                .map(|(name, value)| (name.clone(), value.expose().to_string()))
                .collect(),
            // A form is written in ASCII alone, so nothing is replaced.
            body: String::from_utf8_lossy(&request.body).into_owned(),
        }
    }

    /// Its method: `POST`, as every request's here.
    #[must_use]
    pub const fn method(&self) -> Method {
        self.method
    }

    /// The endpoint it is for.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Its headers, each name with its value, in the order the request
    /// writes them.
    #[must_use]
    pub fn headers(&self) -> &[(String, String)] {
        &self.headers
    }

    /// Its body, the form.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }
}
