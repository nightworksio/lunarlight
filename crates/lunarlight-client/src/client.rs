//! The client: one address, and what it adds to each question.

use std::fmt;

use lunarlight_http::{
    Base, Credential, Http, HttpError, MediaReading, Method, Request, Response, media,
};
use lunarlight_secret::SecretText;

use crate::ask::Ask;
use crate::document::Problem;
use crate::error::ClientError;
use crate::reading::Reading;

/// The header a page's script carries its session's token in, as
/// `lunarlight-signin` reads it.
pub const CSRF_HEADER: &str = "x-csrf-token";

/// The kinds of problem that say the session ended or that there is none, as
/// `lunarlight-signin` names them. A `401` of another kind, a wrong password
/// say, says nothing of a session.
pub const ENDED: [&str; 3] = ["no_session", "session_idle", "session_expired"];

/// What an application's page asks its own API through: `H`, a client of
/// HTTP, held to one address.
///
/// It is an [`Http`] itself, which adds its token to a request below its
/// address and passes on any other as it is. So an address the service handed
/// over, the next page of a list say, is asked with
/// [`send`](Http::send), and the token goes there only where it is below the
/// client's own.
///
/// No redirect takes the token along: it goes with no `GET` and no `HEAD`,
/// and those are all a client of the kit's follows.
#[derive(Clone)]
pub struct Client<H> {
    http: H,
    base: Base,
    csrf: Option<Credential>,
    ended: Vec<String>,
}

impl<H> Client<H> {
    /// The client that asks below `base` through `http`.
    #[must_use]
    pub fn new(http: H, base: Base) -> Self {
        Self {
            http,
            base,
            csrf: None,
            ended: ENDED.map(str::to_owned).to_vec(),
        }
    }

    /// The client, sending `token`, the session's, in [`CSRF_HEADER`] with
    /// each request that may change anything: any but a `GET` and a `HEAD`.
    ///
    /// A token is of one session. Where a person signs in again with their
    /// page still open, the client is given the token of the new one.
    #[must_use]
    pub fn csrf(mut self, token: Credential) -> Self {
        self.csrf = Some(token);
        self
    }

    /// The client, taking a problem whose code or kind is `name` to say that
    /// the session ended too: the code an application gives its sign-in's
    /// refusals.
    #[must_use]
    pub fn ended_by(mut self, name: &str) -> Self {
        self.ended.push(name.to_owned());
        self
    }

    /// The address of `target`, a path and its query, below the client's.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsendable`](crate::Kind::Unsendable) where it is not below
    /// it: a path that does not begin with `/`, or that a browser would
    /// resolve to another.
    pub fn url(&self, target: &str) -> Result<SecretText, ClientError> {
        let url = format!("{}{target}", self.base.as_str().trim_end_matches('/'));
        if target.starts_with('/') && self.base.holds(&url) {
            Ok(SecretText::plain(url))
        } else {
            Err(ClientError::unsendable("its path is not below the address"))
        }
    }

    /// `request`, with the session's token where it goes to the application
    /// and may change something.
    fn guarded(&self, request: Request) -> Request {
        let reads = matches!(request.method, Method::Get | Method::Head);
        match &self.csrf {
            Some(token) if !reads && self.base.holds(&request.url.expose()) => {
                request.replacing(CSRF_HEADER, token.value())
            }
            _ => request,
        }
    }

    /// What `response` is to a question read as `reading`.
    fn read<R: Reading>(&self, reading: &R, response: &Response) -> Result<R::Answer, ClientError> {
        let Some(body) = &response.body else {
            return Err(ClientError::too_long(response));
        };
        let media = response.media_type(MediaReading::Strict);
        let said = media.is_some_and(|media| media.essence() == media::PROBLEM);
        if !said && let Some(read) = reading.read(response.status, body) {
            return read;
        }
        let problem = if said { Problem::read(body) } else { None };
        let ended = problem
            .as_ref()
            .is_some_and(|problem| self.ended.iter().any(|name| problem.is(name)));
        Err(ClientError::refused(response, problem, ended))
    }
}

impl<H: Http> Client<H> {
    /// The answer to `ask`.
    ///
    /// Dropping the future gives the question up.
    ///
    /// # Errors
    ///
    /// [`ClientError`] where there is no answer, by why.
    pub fn ask<R: Reading + Send>(
        &self,
        ask: Ask<R>,
    ) -> impl Future<Output = Result<R::Answer, ClientError>> + Send {
        let asked = self.url(ask.target()).map(|url| ask.request(url));
        async move {
            let (request, reading) = asked?;
            let response = self.send(request).await?;
            self.read(&reading, &response)
        }
    }
}

impl<H: Http> Http for Client<H> {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        self.http.send(self.guarded(request))
    }
}

/// Where it asks, and never the token.
impl<H> fmt::Debug for Client<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field("base", &self.base.as_str())
            .field("csrf", &self.csrf.is_some())
            .field("ended", &self.ended)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
