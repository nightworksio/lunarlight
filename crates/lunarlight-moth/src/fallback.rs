//! The handler of each path no route of an application matches: a page of
//! an application's own for an address that leads nowhere, or what stands
//! before another service and hands on what it does not answer itself.

use crate::app::{Answers, App, Erased};
use crate::handler::Handler;
use crate::held::Hold;
use crate::router::RouteError;
use crate::wiring::{Unwired, Wiring, keeping};

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The application, with each request to a path no route's template
    /// matches answered by `handler`, whatever its method.
    ///
    /// The handler is one as any route's is, and takes the request whole as an
    /// `http::Request<Body>`. It is behind everything a route is: the guards
    /// of [`App::listening`], the body limit, a browser's preflight and the
    /// rate limits hold the request first, and then each admission the handler
    /// reads and each [`App::before`] sees it. A path routed for other methods
    /// alone is a route's still, answered `405` with its `Allow`.
    ///
    /// The path is as the client wrote it, encoded, and nothing of it was
    /// checked against a template: it may hold a `..`, encoded or not, be
    /// the `*` of an `OPTIONS *`, or be empty. A handler that reads a file
    /// or asks another service by it checks it first. It is written in the
    /// request's line in the log, through the redactor, as the path of any
    /// request no route answers is, and a watch is told of no route, so it
    /// becomes the label of no metric.
    ///
    /// It answers every method, so what its extractors need of a route that
    /// changes something, as [`Wiring::changing`] says, it needs too.
    ///
    /// ```
    /// use std::task::Poll;
    ///
    /// use http::{Request, StatusCode};
    /// use lunarlight_moth::{App, Body};
    ///
    /// async fn nowhere(request: Request<Body>) -> (StatusCode, String) {
    ///     let said = format!("nothing answers a {} here", request.method());
    ///     (StatusCode::NOT_FOUND, said)
    /// }
    ///
    /// let app = App::new(()).get("/hello", || async { "hello" })?.fallback(nowhere)?;
    ///
    /// let request = Request::put("/no/such/page").body(Vec::<u8>::new())?;
    /// let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
    ///     return Err("the handler answers at once".into());
    /// };
    /// assert_eq!(response.status(), 404);
    /// assert_eq!(response.body(), b"nothing answers a PUT here");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`RouteError::FallbackRepeated`] where the application has a
    /// fallback already, and [`RouteError::FallbackGrouped`] inside
    /// [`App::group`], whose prefix and guards it would not be held to.
    pub fn fallback<H, Args>(mut self, handler: H) -> Result<Self, RouteError>
    where
        H: Handler<C, Args>,
    {
        if self.scope.is_in_a_group() {
            return Err(RouteError::FallbackGrouped);
        }
        if self.has_fallback() {
            return Err(RouteError::FallbackRepeated);
        }
        let wiring = H::wiring();
        self.changes.route("the fallback", true, &wiring);
        let wiring = wiring.changes(true);
        self.pipeline.pieces.fallback = wiring.reads_pieces();
        let asks = wiring.asks();
        let Wiring { needs, kept, .. } = wiring.settled();
        let erased: Erased<C> = Box::new(move |incoming, context| handler.call(incoming, context));
        let handler = keeping(kept, erased);
        self.fallback = Some(Answers { handler, asks });
        self.unwired
            .extend(Unwired::of("the fallback", None, needs));
        Ok(self)
    }

    /// Whether it has a handler of each path no route matches, which
    /// [`App::routes`] does not list, as it has no template: what a program
    /// that lists the routes says beside them.
    #[must_use]
    pub const fn has_fallback(&self) -> bool {
        self.fallback.is_some()
    }
}

#[cfg(test)]
mod tests;
