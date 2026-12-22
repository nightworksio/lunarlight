//! What an application of its own does with each request before its route
//! answers it: middleware of the application's, which may answer in the
//! handler's place.

use http::request::Parts;

use crate::answer::Answered;
use crate::app::App;
use crate::held::Hold;

lunarlight_port::port! {
    /// What an application does with each request a route of its answers,
    /// before the handler runs: a check of its own that may answer in the
    /// handler's place, or something it puts beside the request for the
    /// handler's extractors to read.
    ///
    /// It is asked after everything the application itself holds a request
    /// by, and so can take none of it out: the guard of where the request
    /// was sent, the body limit, a browser's preflight and the rate limits
    /// have let the request past, a route is found for it, and each
    /// admission has put beside it who sent it. What it answers with is
    /// answered as a handler's answer is: a refusal as a problem document,
    /// with the request's id, what the application's CORS says of it and
    /// its line in the log, and each watch told of it.
    ///
    /// It may wait, as an admission may, so the application runs on every
    /// host alike.
    pub trait Before: Sync {
        /// Lets `request` past to its handler, perhaps with more put
        /// beside it in its extensions, or answers it.
        ///
        /// # Errors
        ///
        /// The answer to `request` in its handler's place: no later
        /// [`Before`], no guard of a group and no handler sees it.
        fn before(&self, request: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send => before_boxed;
    }

    /// [`Before`] as a trait object: every `Before` is one, which is how
    /// an application keeps the ones it is handed.
    pub trait DynBefore;
}

/// What an application does before a handler runs, in the order it was
/// handed each.
#[derive(Default)]
pub(crate) struct Middleware(Vec<Box<dyn DynBefore + Send>>);

impl Middleware {
    /// Asks each of `request` in turn.
    ///
    /// # Errors
    ///
    /// The answer of the first that answers `request`; those after it are
    /// not asked.
    pub(crate) async fn before(&self, request: &mut Parts) -> Result<(), Answered> {
        for before in &self.0 {
            before.before_boxed(request).await?;
        }
        Ok(())
    }
}

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The application, asking `before` of each request a route of its
    /// answers before the handler runs, after those it was handed before:
    /// middleware of the application's own.
    ///
    /// A request is asked of it once the guards of [`App::listening`], the
    /// body limit, a browser's preflight and the rate limits have let it
    /// past, a route is found for it and each admission of
    /// [`App::admitting`] has put beside it what it found; so it reads who
    /// sent the request, and a request answered `404` or `405` is not asked
    /// of it. It is asked before the guards of a [`Group`](crate::Group)
    /// and before the handler's extractors. A request a host hands past the
    /// router with [`App::admit`] is asked of it too.
    ///
    /// ```
    /// use std::task::Poll;
    ///
    /// use http::StatusCode;
    /// use http::request::Parts;
    /// use lunarlight_moth::{Answer, Answered, App, Before};
    ///
    /// /// Answers `503` while the application is closed for maintenance.
    /// struct Maintenance {
    ///     closed: bool,
    /// }
    ///
    /// impl Before for Maintenance {
    ///     fn before(&self, _: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
    ///         let answer = if self.closed {
    ///             Err(StatusCode::SERVICE_UNAVAILABLE.answer())
    ///         } else {
    ///             Ok(())
    ///         };
    ///         std::future::ready(answer)
    ///     }
    /// }
    ///
    /// async fn hello() -> &'static str {
    ///     "hello"
    /// }
    ///
    /// let app = App::new(())
    ///     .before(Maintenance { closed: true })
    ///     .get("/hello", hello)?;
    ///
    /// let request = http::Request::get("/hello").body(Vec::<u8>::new())?;
    /// let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
    ///     return Err("the handler answers at once".into());
    /// };
    /// assert_eq!(response.status(), 503);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn before(mut self, before: impl Before + Send + 'static) -> Self {
        self.middleware.0.push(Box::new(before));
        self
    }
}

#[cfg(test)]
mod tests;
