//! Where a request that came in plain text is sent on to, over TLS.

use http::header::{HOST, LOCATION};
use http::uri::Authority;
use http::{HeaderValue, Request, Response, StatusCode, Uri};
use lunarlight_moth::{Destinations, Redirect, RedirectError};

use crate::body::Sent;

/// The origins an application is served at over TLS, which a listener in plain
/// text sends each request on to: `Beside::redirect`'s.
///
/// A request is sent to the origin whose host it asked for, and to the first
/// where it asked for none of them, as one by the machine's address does. So
/// no request chooses where it is sent: a `Host` is its client's to write, and
/// a redirect that repeated it could be kept by a cache for everyone.
///
/// The path and the query go on as they came, and the status is `308`, so that
/// the method does too. A target no URL holds is answered `400`. A client that
/// comes back over TLS is held to it by the application's
/// `Strict-Transport-Security`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToTls {
    /// Each origin with its host, the first one first.
    origins: Vec<(String, String)>,
    listed: Destinations,
}

impl ToTls {
    /// To `origin`, such as `https://notes.example` or
    /// `https://notes.example:8443`.
    ///
    /// # Errors
    ///
    /// [`RedirectError::Origin`] where it is no origin alone, or one of `http`,
    /// which would send a request round for ever.
    pub fn to(origin: &str) -> Result<Self, RedirectError> {
        Self::listing(vec![read(origin)?])
    }

    /// The same, and to `origin` for a request that asked for its host.
    ///
    /// # Errors
    ///
    /// As [`to`](Self::to).
    pub fn and(mut self, origin: &str) -> Result<Self, RedirectError> {
        self.origins.push(read(origin)?);
        Self::listing(self.origins)
    }

    fn listing(origins: Vec<(String, String)>) -> Result<Self, RedirectError> {
        let listed = Destinations::listed(origins.iter().map(|(_, origin)| origin.as_str()))?;
        Ok(Self { origins, listed })
    }

    /// The answer to `request`, of which nothing but the head is read.
    pub(crate) fn answer<B>(&self, request: &Request<B>) -> Response<Sent> {
        let mut response = Response::new(Sent::whole(Vec::new()));
        *response.status_mut() = match self.location(request) {
            Some((status, location)) => {
                response.headers_mut().insert(LOCATION, location);
                status
            }
            None => StatusCode::BAD_REQUEST,
        };
        response
    }

    /// Where `request` is sent on to, and the status that sends it, or none
    /// where its target is no place there.
    fn location<B>(&self, request: &Request<B>) -> Option<(StatusCode, HeaderValue)> {
        let asked = request.headers().get(HOST);
        let asked = asked.and_then(|host| Authority::try_from(host.as_bytes()).ok());
        let asked = asked.as_ref().map_or("", Authority::host);
        let named = self
            .origins
            .iter()
            .find(|(host, _)| host.eq_ignore_ascii_case(asked));
        let (_, origin) = named.or_else(|| self.origins.first())?;
        let place = request.uri().path_and_query()?;
        let redirect = Redirect::away(&format!("{origin}{place}"), &self.listed).ok()?;
        let redirect = redirect.permanent();
        let location = HeaderValue::from_str(redirect.location()).ok()?;
        Some((redirect.status(), location))
    }
}

/// `origin` with its host.
fn read(origin: &str) -> Result<(String, String), RedirectError> {
    let origin = origin.strip_suffix('/').unwrap_or(origin);
    let url: Uri = origin.parse().map_err(|_| RedirectError::Origin)?;
    match (url.scheme_str(), url.host()) {
        (Some("https"), Some(host)) => Ok((host.to_owned(), origin.to_owned())),
        _ => Err(RedirectError::Origin),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where `to` sends a request of `target` that asked for `host`, or the
    /// status it is refused with.
    fn sent(to: &ToTls, host: Option<&str>, target: &str) -> String {
        let mut request = Request::post(target);
        if let Some(host) = host {
            request = request.header(HOST, host);
        }
        let answer = to.answer(&request.body(()).unwrap());
        match answer.headers().get(LOCATION) {
            Some(location) => {
                assert_eq!(answer.status(), StatusCode::PERMANENT_REDIRECT);
                location.to_str().unwrap().to_owned()
            }
            None => answer.status().as_u16().to_string(),
        }
    }

    #[test]
    fn a_request_is_sent_to_the_origin_it_asked_for_and_never_to_one_it_names_itself() {
        let to = ToTls::to("https://notes.example/").unwrap();
        let to = to.and("https://files.example:8443").unwrap();
        for (host, target, place) in [
            (
                Some("notes.example"),
                "/a?b=c",
                "https://notes.example/a?b=c",
            ),
            (Some("FILES.example:80"), "/", "https://files.example:8443/"),
            (Some("evil.example"), "/a", "https://notes.example/a"),
            (Some("not a host"), "/a", "https://notes.example/a"),
            (None, "/a", "https://notes.example/a"),
            (
                Some("notes.example"),
                "//evil.example/",
                "https://notes.example//evil.example/",
            ),
            (
                Some("notes.example"),
                "http://evil.example/a",
                "https://notes.example/a",
            ),
            (Some("notes.example"), "*", "400"),
        ] {
            assert_eq!(sent(&to, host, target), place, "{host:?} {target}");
        }
    }

    #[test]
    fn it_is_sent_to_an_origin_of_tls_alone() {
        for origin in [
            "http://notes.example",
            "https://notes.example/a",
            "https://me@notes.example",
            "notes.example",
            "https://",
            "",
        ] {
            assert_eq!(ToTls::to(origin), Err(RedirectError::Origin), "{origin}");
        }
        let to = ToTls::to("https://notes.example").unwrap();
        assert_eq!(to.and("ftp://a.example"), Err(RedirectError::Origin));
    }
}
