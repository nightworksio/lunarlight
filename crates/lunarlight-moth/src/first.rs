//! What an application asks of each request before it looks for a route:
//! that whoever sent it is let in at all, so that a stranger is told the
//! same of a path that is there and of one that is not.

use std::any::TypeId;
use std::sync::Arc;

use http::Request;
use http::request::Parts;
use lunarlight_http::PathTemplate;

use crate::answer::{Answer, Answered};
use crate::app::App;
use crate::extract::{Body, Extract};
use crate::held::Hold;
use crate::incoming::Incoming;
use crate::log::Logger;
use crate::router::RouteError;
use crate::wiring::{Need, Put, Unwired, Wiring};

/// Whether what is taken of a request, before its route is looked for, can
/// be, and what answers it where it cannot.
type Takes<C> = Box<dyn Fn(&Incoming, &Arc<C>) -> Result<(), Answered> + Send + Sync>;

/// What an application asks of each request before it looks for a route.
pub(crate) struct First<C> {
    takes: Takes<C>,
    /// The types whose values beside a request it reads, the admissions that
    /// are run for it among them.
    pub(crate) asks: Vec<TypeId>,
    /// What is put beside each request for it.
    kept: Vec<Put>,
    /// What it takes, which only an admission or the host can give, as
    /// nothing else has run.
    pub(crate) unwired: Vec<Unwired>,
    /// What it needs of a route that changes something that it does not
    /// meet itself, which the route's own extractors meet.
    pub(crate) changing: Vec<Need>,
    /// The paths it is not asked of.
    open: Vec<PathTemplate>,
}

impl<C> First<C> {
    /// Whether it is asked of a request to `path`.
    fn holds(&self, path: &str) -> bool {
        !self.open.iter().any(|open| open.matches(path).is_some())
    }
}

impl<C: Send + Sync + 'static> First<C> {
    /// Whether what it takes can be taken of `request`, whose body it is not
    /// handed.
    ///
    /// # Errors
    ///
    /// The answer to `request` where it cannot.
    pub(crate) fn take(
        &self,
        request: &mut Parts,
        logger: &Logger,
        app: &App<C, impl Hold>,
    ) -> Result<(), Answered> {
        let (blank, ()) = Request::new(()).into_parts();
        let parts = std::mem::replace(request, blank);
        let (logger, limits) = (logger.clone(), app.pipeline.limits);
        let shown = Arc::clone(&app.pipeline.shown);
        let body = Body::default();
        let mut incoming = Incoming::new(parts, body, None, Vec::new(), logger, limits, shown);
        for put in &self.kept {
            put(incoming.extensions_mut());
        }
        let taken = (self.takes)(&incoming, app.context());
        *request = incoming.into_parts();
        taken
    }
}

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The application, taking an `E` of each request before it looks for a
    /// route, but of one to a path that a template of `open` matches: one it
    /// cannot take is answered with the refusal of `E`, whatever it asked for.
    /// So a stranger is told the same of a path that is there and of one that
    /// is not, of a method a route has and of one it lacks, and learns
    /// nothing of what the application has.
    ///
    /// It is off unless an application chooses it, as it costs a store. An
    /// admission runs otherwise only for a request to a route that reads what
    /// it finds, and here for every one: whoever sends requests to paths that
    /// are not there has the application's store or verifier asked for each.
    /// Give the application [`App::rate_limits`] beside it, which are asked
    /// first. Take it where the paths themselves tell something, an
    /// administration's or a customer's name in one, and not for a site or an
    /// API whose paths are public anyway. A route is held by its own
    /// extractors either way.
    ///
    /// `open` are the paths a stranger has to reach, the sign-in among them,
    /// and a probe's: each is answered as it is without this, and so is told
    /// from the rest. A template there opens every path it matches, whether a
    /// route has it or not.
    ///
    /// The guards of [`App::listening`], a browser's preflight and the rate
    /// limits hold the request first, and the body limit once it is let in,
    /// as how much of a body is read says something of its route. A body the
    /// host could not read is refused before anybody is asked, as ever: a
    /// route that takes its body piece by piece, whose host waits for none of
    /// it, is told from the rest by who holds a body back. An `E` reads the
    /// request without its body, its route or what middleware puts beside it,
    /// and an application whose `E` takes one of them does not start. An
    /// admission that ran for it does not run again.
    ///
    /// Called again, the last `E` and its `open` stand.
    ///
    /// ```
    /// use std::sync::Arc;
    /// use std::task::Poll;
    ///
    /// use http::{Request, StatusCode};
    /// use lunarlight_moth::{App, Extract, Incoming, Wiring};
    ///
    /// /// Whoever shows the pass of the office.
    /// struct Office;
    ///
    /// impl<C> Extract<C> for Office {
    ///     type Refused = StatusCode;
    ///
    ///     fn wiring() -> Wiring {
    ///         Wiring::nothing()
    ///     }
    ///
    ///     fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
    ///         let shown = incoming.headers().contains_key("x-office");
    ///         shown.then_some(Self).ok_or(StatusCode::UNAUTHORIZED)
    ///     }
    /// }
    ///
    /// let app = App::new(())
    ///     .admitting_first::<Office>(&["/sign-in"])?
    ///     .get("/sign-in", || async { "who are you?" })?
    ///     .get("/customers/acme", || async { "acme" })?;
    /// let status = |request: http::request::Builder| {
    ///     match request.body(Vec::<u8>::new()).map(|request| lunarlight_port::poll_once(app.answer(request))) {
    ///         Ok(Poll::Ready(answer)) => answer.status().as_u16(),
    ///         _ => 0,
    ///     }
    /// };
    /// assert_eq!(status(Request::get("/customers/acme")), 401);
    /// assert_eq!(status(Request::get("/customers/globex")), 401);
    /// assert_eq!(status(Request::get("/sign-in")), 200);
    /// assert_eq!(status(Request::get("/customers/globex").header("x-office", "1")), 404);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`RouteError::Template`] where one of `open` is no path template.
    pub fn admitting_first<E: Extract<C> + 'static>(
        mut self,
        open: &[&str],
    ) -> Result<Self, RouteError> {
        let open = open
            .iter()
            .map(|written| {
                PathTemplate::new(written).map_err(|fault| RouteError::Template {
                    written: (*written).to_owned(),
                    fault,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let wiring = E::wiring();
        let asks = wiring.asks();
        let changing = wiring.unmet();
        let Wiring { needs, kept, .. } = wiring.bodiless();
        self.first = Some(First {
            takes: Box::new(|incoming, context| {
                let taken = E::extract(incoming, context);
                taken.map(drop).map_err(Answer::answer)
            }),
            asks,
            kept,
            unwired: Unwired::of("what is taken before a route is looked for", None, needs)
                .collect(),
            changing,
            open,
        });
        Ok(self)
    }

    /// Whether anything is taken of a request before its route is looked for,
    /// as [`App::admitting_first`] says.
    #[must_use]
    pub const fn is_admitting_first(&self) -> bool {
        self.first.is_some()
    }

    /// Whether a request to a route of `template`, its whole template, may be
    /// answered with the refusal of what [`App::admitting_first`] takes: what
    /// a contract of the application's routes says of it too. A route whose
    /// every path is open is told `false`, and one with a path that is not is
    /// told `true`.
    #[must_use]
    pub fn admits_first(&self, template: &PathTemplate) -> bool {
        // No text of a template holds a `%`, so where one is matched it is by
        // a parameter, which takes whatever the route's own does.
        let Some(first) = &self.first else {
            return false;
        };
        let mut path = template.as_str().to_owned();
        for name in template.parameters() {
            path = path.replace(&format!("{{{name}}}"), "%");
        }
        let Some(rest) = template.rest() else {
            return first.holds(&path);
        };
        // The rest of a path is of any depth, and past the deepest of the open
        // ones each depth is held alike.
        let depth = |open: &PathTemplate| open.as_str().matches('/').count();
        let deepest = first.open.iter().map(depth).max().unwrap_or_default();
        (1..=deepest.saturating_add(1)).any(|depth| {
            let segments = vec!["%"; depth].join("/");
            let path = path.replace(&format!("{{+{rest}}}"), &segments);
            first.holds(&path) || first.holds(&format!("{path}/"))
        })
    }

    /// What it asks of `request` before it looks for a route, where it asks
    /// anything of it.
    pub(crate) fn first_of(&self, request: &Parts) -> Option<&First<C>> {
        let path = request.uri.path();
        self.first.as_ref().filter(|first| first.holds(path))
    }
}

#[cfg(test)]
mod tests;
