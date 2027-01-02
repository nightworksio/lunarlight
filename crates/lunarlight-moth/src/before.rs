//! What an application of its own does with each request before its route
//! answers it: middleware of the application's, which may answer in the
//! handler's place.

use std::any::TypeId;

use http::request::Parts;

use crate::answer::Answered;
use crate::app::App;
use crate::held::Hold;
use crate::wiring::{Unwired, Wiring};

lunarlight_port::port! {
    /// What an application does with each request a route of its, or its
    /// fallback, answers, before the handler runs: a check of its own that
    /// may answer in the handler's place, or something it puts beside the
    /// request for the handler's extractors to read.
    ///
    /// It is asked after everything the application itself holds a request by,
    /// and so can take none of it out: the guard of where the request was sent,
    /// the body limit, a browser's preflight and the rate limits have let the
    /// request past, a route is found for it, and each admission that is read
    /// has put beside it who sent it. What it answers with is answered as a
    /// handler's answer is: a refusal as a problem document, with the request's
    /// id, what the application's CORS says of it and its line in the log, and
    /// each watch told of it.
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

        /// What it reads of a request that something else puts beside it,
        /// as an extractor says it in its
        /// [`Extract::wiring`](crate::Extract::wiring): nothing, unless it
        /// says.
        ///
        /// Middleware that reads who sent a request says the wiring of the
        /// extractor of the same, `<Session as Extract<()>>::wiring()`. It
        /// is asked once, as the application or the group takes it. What it
        /// takes is then found for every request it is asked of. What the
        /// wiring keeps is the extractor's, and is not put beside a
        /// request.
        fn wiring(&self) -> Wiring => wiring_erased {
            Wiring::nothing()
        }
    }

    /// [`Before`] as a trait object: every `Before` is one, which is how
    /// an application keeps the ones it is handed.
    pub trait DynBefore;
}

/// Middleware that is a function: what [`before_fn`] makes of one.
#[derive(Clone, Copy)]
pub struct BeforeFn<F>(F);

/// The function shows as nothing, so it is named alone.
impl<F> std::fmt::Debug for BeforeFn<F> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BeforeFn").finish_non_exhaustive()
    }
}

/// `check` as middleware: a function that reads a request, perhaps puts
/// more beside it, and lets it past or answers it, without waiting.
///
/// Middleware that waits, to ask a store or another service, is a type of
/// the application's that implements [`Before`], and so is one that reads who
/// sent a request: a function says no [`Before::wiring`], so nobody is looked
/// for on its behalf, and it finds none.
///
/// ```
/// use std::task::Poll;
///
/// use http::StatusCode;
/// use http::request::Parts;
/// use lunarlight_moth::{Answer, Answered, App, before_fn};
///
/// /// Lets past a request that names a version of the API alone.
/// fn versioned(request: &mut Parts) -> Result<(), Answered> {
///     if request.headers.contains_key("x-api-version") {
///         Ok(())
///     } else {
///         Err(StatusCode::BAD_REQUEST.answer())
///     }
/// }
///
/// async fn hello() -> &'static str {
///     "hello"
/// }
///
/// let app = App::new(()).before(before_fn(versioned)).get("/hello", hello)?;
///
/// let request = http::Request::get("/hello").body(Vec::<u8>::new())?;
/// let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
///     return Err("the handler answers at once".into());
/// };
/// assert_eq!(response.status(), 400);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub const fn before_fn<F>(check: F) -> BeforeFn<F>
where
    F: Fn(&mut Parts) -> Result<(), Answered> + Send + Sync,
{
    BeforeFn(check)
}

impl<F> Before for BeforeFn<F>
where
    F: Fn(&mut Parts) -> Result<(), Answered> + Send + Sync,
{
    fn before(&self, request: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
        std::future::ready((self.0)(request))
    }
}

/// The type of each of `held`, which an application was handed.
pub(crate) fn kinds<T>(held: &[(TypeId, T)]) -> impl Iterator<Item = TypeId> {
    held.iter().map(|(kind, _)| *kind)
}

/// What an application does before a handler runs, in the order it was
/// handed each, each by its type.
#[derive(Default)]
pub(crate) struct Middleware(Vec<(TypeId, Box<dyn DynBefore + Send>)>);

impl Middleware {
    /// The type of each.
    pub(crate) fn kinds(&self) -> impl Iterator<Item = TypeId> {
        kinds(&self.0)
    }

    /// Asks each of `request` in turn.
    ///
    /// # Errors
    ///
    /// The answer of the first that answers `request`; those after it are
    /// not asked.
    pub(crate) async fn before(&self, request: &mut Parts) -> Result<(), Answered> {
        for (_, before) in &self.0 {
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
    /// past, a route is found for it or [`App::fallback`] is to answer it,
    /// and each admission of [`App::admitting`] that is read has put beside
    /// it what it found; so it reads who sent the request, where its
    /// [`Before::wiring`] says that it does, and a request answered `404` or
    /// `405` is not asked of it. It is asked before the guards of a
    /// [`Group`](crate::Group) and before the handler's extractors. A
    /// request a host hands past the router with [`App::admit`] is asked of
    /// it too.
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
    pub fn before<B: Before + Send + 'static>(mut self, before: B) -> Self {
        let wiring = before.wiring();
        self.changes.ask(&wiring);
        self.admissions.always(wiring.asks());
        let Wiring { needs, .. } = wiring.settled();
        let route = "the application's middleware";
        self.unwired.extend(Unwired::of(route, None, needs));
        self.middleware
            .0
            .push((TypeId::of::<B>(), Box::new(before)));
        self
    }
}

#[cfg(test)]
mod tests;
