//! An application's routes, as it declares them.

use http::Method;

use super::{App, Erased};
use crate::handler::Handler;
use crate::held::Hold;
use crate::router::RouteError;
use crate::wiring::Wiring;

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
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
    /// template written alike. Inside [`App::group`], the template is the
    /// group's prefix and `template`.
    pub fn route<H, Args>(
        self,
        method: Method,
        template: &str,
        handler: H,
    ) -> Result<Self, RouteError>
    where
        H: Handler<C, Args>,
    {
        self.mounted(method, template, Wiring::nothing(), handler)
    }

    /// The application, with `method` of `template` answered by `handler`,
    /// which is wired to `wiring` as well as to its arguments: for a feature
    /// crate whose handler hands a request on to others it was given, each
    /// with extractors of its own, as a server of tools does.
    ///
    /// # Errors
    ///
    /// As [`App::route`] says.
    pub fn mounted<H, Args>(
        mut self,
        method: Method,
        template: &str,
        wiring: Wiring,
        handler: H,
    ) -> Result<Self, RouteError>
    where
        H: Handler<C, Args>,
    {
        let erased: Erased<C> = Box::new(move |incoming, context| handler.call(incoming, context));
        self.add(method, template, H::wiring().and(wiring), erased)?;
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
}
