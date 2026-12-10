//! A conversation with a service as values: each request it needs sent, and
//! what it makes of each answer.
//!
//! A component that talks to a service in more than one request, following
//! a page to the next or a challenge to a token, writes the conversation
//! as a [`Flow`] and sends nothing itself. So the same code runs on any
//! client and in any runtime, a recorded one included: [`run`] sends each
//! request through an [`Http`], and a caller that sends in its own way
//! calls [`start`](Flow::start) and then [`answer`](Flow::answer) with each
//! response until it is done.

use crate::error::HttpError;
use crate::port::Http;
use crate::request::Request;
use crate::response::Response;

/// What a flow asks for after an answer: another request sent, or nothing
/// more, with what it found.
#[derive(Debug)]
pub enum Step<T> {
    /// Send this request, and hand its answer to the flow.
    Send(Request),
    /// The flow is done, and this is what it found.
    Done(T),
}

/// A conversation with a service, held as values: it asks for each request
/// to be sent, and reads each answer, and sends nothing itself.
pub trait Flow {
    /// What the flow finds.
    type Output;

    /// Why it fails.
    type Error;

    /// The first request to send. Calling it again starts the conversation
    /// over.
    fn start(&mut self) -> Request;

    /// What follows `response`, the answer to the last request the flow
    /// asked for.
    ///
    /// # Errors
    ///
    /// As the flow says: where the service refuses, or answers what the
    /// flow cannot read.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Self::Error>;

    /// The flow's error where nothing answered the last request it asked
    /// for, as the client's `http` says: made by `From` where the flow says
    /// no more, and with what the flow knows of whom it asked where it does.
    ///
    /// [`run`] asks it, so a flow that knows which service it asked keeps
    /// that in its error, which a conversion from the client's error alone
    /// cannot know.
    fn unanswered(&self, http: HttpError) -> Self::Error
    where
        Self::Error: From<HttpError>,
    {
        http.into()
    }
}

/// What `flow` finds, each request it asks for sent through `http`.
///
/// ```
/// use lunarlight_http::{Flow, HttpError, Method, Request, Response, Step};
/// use lunarlight_secret::SecretText;
///
/// /// Counts the pages of a listing, each pointing to the next.
/// struct Pages(u32);
///
/// impl Flow for Pages {
///     type Output = u32;
///     type Error = HttpError;
///
///     fn start(&mut self) -> Request {
///         self.0 = 0;
///         Request::new(Method::Get, SecretText::plain("https://api.example/items"))
///     }
///
///     fn answer(&mut self, response: Response) -> Result<Step<u32>, HttpError> {
///         self.0 += 1;
///         let links = response.links().unwrap_or_default();
///         Ok(match links.into_iter().find(|link| link.is("next")) {
///             Some(link) => Step::Send(Request::new(Method::Get, link.target().clone())),
///             None => Step::Done(self.0),
///         })
///     }
/// }
/// // `lunarlight_http::run(Pages(0), &client).await` counts them.
/// ```
///
/// # Errors
///
/// As the flow fails, and the flow's error made of the client's where
/// nothing answered a request, as [`Flow::unanswered`] makes it.
pub async fn run<F, H>(mut flow: F, http: &H) -> Result<F::Output, F::Error>
where
    F: Flow,
    F::Error: From<HttpError>,
    H: Http + ?Sized,
{
    let mut request = flow.start();
    loop {
        let response = http
            .send(request)
            .await
            .map_err(|error| flow.unanswered(error))?;
        match flow.answer(response)? {
            Step::Send(next) => request = next,
            Step::Done(found) => return Ok(found),
        }
    }
}

#[cfg(test)]
mod tests;
