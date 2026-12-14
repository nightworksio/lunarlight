//! An application: its context, its routes, and how it answers a request.

use std::fmt;
use std::future::Future;
use std::sync::Arc;

use http::{Method, Request};
use lunarlight_http::PathTemplate;

use crate::answer::{Answer, Response};
use crate::handler::{Answering, Handler};
use crate::incoming::Incoming;
use crate::refusal::Refusal;
use crate::router::{Found, RouteError, Router};

/// A handler with its arguments' types forgotten, as the table holds it.
type Erased<C> = Box<dyn Fn(Incoming, &Arc<C>) -> Answering + Send + Sync>;

/// An application: its context `C`, the ports and the config its handlers
/// use, and its routes.
///
/// It is made with [`App::new`] and its builders, and a host hands it each
/// request with [`App::answer`]. Every wire is checked by the compiler: a
/// handler that asks for a part the context does not hold does not build,
/// and nothing is looked up while the application runs.
pub struct App<C> {
    context: Arc<C>,
    router: Router<Erased<C>>,
}

impl<C: Send + Sync + 'static> App<C> {
    /// The application of `context`, with no route.
    #[must_use]
    pub fn new(context: C) -> Self {
        Self {
            context: Arc::new(context),
            router: Router::new(),
        }
    }

    /// The application, with `method` and the path template `template`
    /// answered by `handler`.
    ///
    /// A template is `lunarlight-http`'s, such as `/notes/{id}`. Where
    /// several routes match a path, text is tried before a parameter, and
    /// of two segments with parameters the one with more text, then the
    /// one added first; a route that does not answer the method gives way
    /// to the next that does. A `HEAD` is answered by the route of a `GET`
    /// where it has none of its own, with no body.
    ///
    /// # Errors
    ///
    /// [`RouteError::Template`] where `template` is not a path template,
    /// and [`RouteError::Repeated`] where `method` is routed already to a
    /// template written alike.
    pub fn route<H, Args>(
        mut self,
        method: Method,
        template: &str,
        handler: H,
    ) -> Result<Self, RouteError>
    where
        H: Handler<C, Args>,
    {
        let erased: Erased<C> =
            Box::new(move |incoming, context| handler.call(incoming, context));
        self.router.add(method, template, erased)?;
        Ok(self)
    }

    /// The application, with a `GET` of `template` answered by `handler`.
    ///
    /// # Errors
    ///
    /// As [`App::route`] says.
    pub fn get<H, Args>(self, template: &str, handler: H) -> Result<Self, RouteError>
    where
        H: Handler<C, Args>,
    {
        self.route(Method::GET, template, handler)
    }

    /// The application, with a `POST` of `template` answered by `handler`.
    ///
    /// # Errors
    ///
    /// As [`App::route`] says.
    pub fn post<H, Args>(self, template: &str, handler: H) -> Result<Self, RouteError>
    where
        H: Handler<C, Args>,
    {
        self.route(Method::POST, template, handler)
    }

    /// The application, with a `PUT` of `template` answered by `handler`.
    ///
    /// # Errors
    ///
    /// As [`App::route`] says.
    pub fn put<H, Args>(self, template: &str, handler: H) -> Result<Self, RouteError>
    where
        H: Handler<C, Args>,
    {
        self.route(Method::PUT, template, handler)
    }

    /// The application, with a `PATCH` of `template` answered by `handler`.
    ///
    /// # Errors
    ///
    /// As [`App::route`] says.
    pub fn patch<H, Args>(self, template: &str, handler: H) -> Result<Self, RouteError>
    where
        H: Handler<C, Args>,
    {
        self.route(Method::PATCH, template, handler)
    }

    /// The application, with a `DELETE` of `template` answered by
    /// `handler`.
    ///
    /// # Errors
    ///
    /// As [`App::route`] says.
    pub fn delete<H, Args>(self, template: &str, handler: H) -> Result<Self, RouteError>
    where
        H: Handler<C, Args>,
    {
        self.route(Method::DELETE, template, handler)
    }

    /// Its context.
    #[must_use]
    pub const fn context(&self) -> &Arc<C> {
        &self.context
    }

    /// Each route's method and template, in the order the routes were
    /// added.
    pub fn routes(&self) -> impl Iterator<Item = (&Method, &PathTemplate)> {
        self.router
            .routes()
            .map(|route| (&route.method, &*route.template))
    }

    /// The answer to `request`, which a host received.
    ///
    /// The route its method and its path find answers it; a path no route
    /// matches is answered `404`, and one routed for other methods alone
    /// `405`, with an `Allow` that names them. The body is whatever the
    /// host read of it, whole. The answer to a `HEAD` has no body.
    pub fn answer<B: Into<Vec<u8>>>(
        &self,
        request: Request<B>,
    ) -> impl Future<Output = Response> + Send + '_ {
        let (parts, body) = request.into_parts();
        let head = parts.method == Method::HEAD;
        let found = self.router.find(&parts.method, parts.uri.path(), &mut 0);
        let started = match found {
            Found::Route(route) => {
                let values = route
                    .template
                    .matches(parts.uri.path())
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(name, value)| (name.to_owned(), value.to_owned()))
                    .collect();
                let template = Arc::clone(&route.template);
                let incoming = Incoming::new(parts, body.into(), template, values);
                Ok((route.handler)(incoming, &self.context))
            }
            Found::Unrouted => Err(Refusal::NotFound),
            Found::Unallowed(allowed) => Err(Refusal::MethodNotAllowed { allowed }),
        };
        async move {
            let answered = match started {
                Ok(answering) => answering.await,
                Err(refusal) => refusal.answer(),
            };
            let mut response = answered.into_response();
            if head {
                response.body_mut().clear();
            }
            response
        }
    }
}

/// How many routes it has; its context is the application's to show.
impl<C> fmt::Debug for App<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("App")
            .field("routes", &self.router.routes().count())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
