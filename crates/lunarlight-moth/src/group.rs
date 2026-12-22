//! Routes that share the start of their path and a guard: a group of an
//! application's routes.
//!
//! The route table is flat. A group is a way of writing routes, and each
//! route added inside one is a route of the application's, its template the
//! group's prefix and its own, so a host, the contract and a log line each
//! see one whole template.

use std::fmt;
use std::sync::Arc;

use http::Method;
use http::request::Parts;
use lunarlight_http::{PathTemplate, TemplateError};

use crate::answer::Answer;
use crate::app::{App, Erased};
use crate::handler::Answering;
use crate::held::Hold;
use crate::refusal::Refusal;
use crate::router::RouteError;

/// What parts the segments of a path and of a template.
const SLASH: char = '/';

/// A guard of a group: whether a request may reach a route of the group,
/// said of what the `http` crate holds of it and what the admissions put
/// beside it.
type Guard = Arc<dyn Fn(&Parts) -> Result<(), Refusal> + Send + Sync>;

/// What the routes of a group share: the start of their path, and the
/// guards a request passes before any of them answers it.
///
/// A prefix is written as a path template is, `/admin` or
/// `/teams/{team}`, with no `/` at its end, and may be empty, for a group
/// that shares a guard alone. A `&str` is a group of that prefix with no
/// guard, so [`App::group`] takes either.
///
/// A guard reads the request and does not wait, as an extractor does not:
/// who sent the request is found by an admission before it, and read here
/// from the request's extensions. It is fixed before a route is added, so
/// no route of the group is added ahead of its guard.
///
/// ```
/// use http::request::Parts;
/// use lunarlight_moth::{App, Group, Refusal};
///
/// /// Lets past a request from the office network alone, and hides the
/// /// routes from any other.
/// fn office(request: &Parts) -> Result<(), Refusal> {
///     if request.headers.contains_key("x-office") {
///         Ok(())
///     } else {
///         Err(Refusal::NotFound)
///     }
/// }
///
/// async fn users() -> &'static str {
///     "users"
/// }
///
/// async fn user() -> &'static str {
///     "user"
/// }
///
/// let admin = Group::new("/admin").guard(office);
/// let app = App::new(()).group(admin, |admin| {
///     admin
///         .get("/users", users)?
///         .group("/users/{id}", |one| one.get("", user)?.delete("", user))
/// })?;
///
/// let routes: Vec<String> = app
///     .routes()
///     .map(|(method, template)| format!("{method} {}", template.as_str()))
///     .collect();
/// assert_eq!(
///     routes,
///     ["GET /admin/users", "GET /admin/users/{id}", "DELETE /admin/users/{id}"]
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone)]
pub struct Group {
    prefix: String,
    guards: Vec<Guard>,
}

impl Group {
    /// A group whose routes' paths start with `prefix`, with no guard.
    #[must_use]
    pub fn new(prefix: impl Into<String>) -> Self {
        Self {
            prefix: prefix.into(),
            guards: Vec::new(),
        }
    }

    /// The same group, each request to a route of it held by `guard`
    /// first, after the guards it was given before: a request `guard`
    /// refuses is answered with its refusal, and reaches no handler and no
    /// extractor.
    #[must_use]
    pub fn guard(
        mut self,
        guard: impl Fn(&Parts) -> Result<(), Refusal> + Send + Sync + 'static,
    ) -> Self {
        self.guards.push(Arc::new(guard));
        self
    }
}

impl From<&str> for Group {
    fn from(prefix: &str) -> Self {
        Self::new(prefix)
    }
}

/// Its prefix and how many guards it has: a guard is a function, which
/// shows as nothing.
impl fmt::Debug for Group {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Group")
            .field("prefix", &self.prefix)
            .field("guards", &self.guards.len())
            .finish()
    }
}

/// What every route added now shares: the prefix and the guards of each
/// group it is added inside, the outermost first. Outside any group it is
/// no prefix and no guard.
#[derive(Default)]
pub(crate) struct Scope {
    prefix: String,
    guards: Vec<Guard>,
}

impl Scope {
    /// This scope with `group` inside it: its prefix after this one's, and
    /// its guards after these.
    ///
    /// # Errors
    ///
    /// [`RouteError::Template`] where the prefix of `group` is not empty
    /// and starts with no `/`, the whole prefix is no path template, or it
    /// ends with a `/`, which would leave an empty segment before each
    /// route's own template.
    fn within(&self, group: Group) -> Result<Self, RouteError> {
        let prefix = self.written(&group.prefix)?;
        if !group.prefix.is_empty() {
            let fault = match PathTemplate::new(&prefix) {
                Ok(_) if prefix.ends_with(SLASH) => Some(TemplateError::EmptySegment),
                Ok(_) => None,
                Err(fault) => Some(fault),
            };
            if let Some(fault) = fault {
                return Err(RouteError::Template {
                    written: group.prefix,
                    fault,
                });
            }
        }
        let mut guards = self.guards.clone();
        guards.extend(group.guards);
        Ok(Self { prefix, guards })
    }

    /// The whole template of a route, or the whole prefix of a group,
    /// written as `template` here: the prefix and it.
    ///
    /// # Errors
    ///
    /// [`RouteError::Template`] where `template` is neither empty, for the
    /// prefix's own path, nor starts with a `/`: joined to a prefix it
    /// would read as the end of the prefix's last segment.
    fn written(&self, template: &str) -> Result<String, RouteError> {
        if template.chars().next().is_some_and(|first| first != SLASH) {
            return Err(RouteError::Template {
                written: template.to_owned(),
                fault: TemplateError::Relative,
            });
        }
        Ok(format!("{}{template}", self.prefix))
    }

    /// `handler`, answering a request once each guard here let it past,
    /// the outermost group's first; the first guard that refuses one
    /// answers it in the handler's place.
    fn guarded<C: 'static>(&self, handler: Erased<C>) -> Erased<C> {
        self.guards.iter().rev().fold(handler, |inner, guard| {
            let guard = Arc::clone(guard);
            let held: Erased<C> =
                Box::new(move |incoming, context| match guard(incoming.parts()) {
                    Ok(()) => inner(incoming, context),
                    Err(refusal) => Answering::ready(refusal.answer()),
                });
            held
        })
    }
}

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The application, with the routes that `routes` adds to it each
    /// under the prefix of `group` and behind its guards.
    ///
    /// `routes` is handed the application and adds routes as it would
    /// anywhere, with [`App::get`], [`App::webhook`], [`App::events`] or
    /// any other builder that adds one; a template written `/users` in the
    /// group `/admin` is the route `/admin/users`, and one written empty is
    /// the route `/admin` itself. A group inside a group adds its prefix
    /// after the outer one's, and its guards after the outer one's. Every
    /// other builder says of the whole application what it says anywhere.
    ///
    /// A guard holds a request once the application's own guards let it
    /// past, a route of the group is found for it, each admission put
    /// beside it what it found and each [`App::before`] let it past, and
    /// before any extractor of the route's handler reads it. A path under
    /// the prefix that no route answers is `404`, whatever the guards
    /// would say of it.
    ///
    /// # Errors
    ///
    /// [`RouteError::Template`] where the prefix is not empty and is no
    /// path template or ends with a `/`, or where a route inside is written
    /// with a template that neither is empty nor starts with a `/`; and
    /// whatever `routes` fails with.
    pub fn group<G: Hold>(
        mut self,
        group: impl Into<Group>,
        routes: impl FnOnce(Self) -> Result<App<C, G>, RouteError>,
    ) -> Result<App<C, G>, RouteError> {
        let inside = self.scope.within(group.into())?;
        let outside = std::mem::replace(&mut self.scope, inside);
        let mut app = routes(self)?;
        app.scope = outside;
        Ok(app)
    }

    /// Adds the route of `method` and `template`, answered by `handler`,
    /// under the prefix and behind the guards of each group it is added
    /// inside: the one way a route reaches the table.
    ///
    /// # Errors
    ///
    /// As [`App::route`] says.
    pub(crate) fn add(
        &mut self,
        method: Method,
        template: &str,
        handler: Erased<C>,
    ) -> Result<(), RouteError> {
        let written = self.scope.written(template)?;
        self.router
            .add(method, &written, self.scope.guarded(handler))
    }
}

#[cfg(test)]
mod tests;
