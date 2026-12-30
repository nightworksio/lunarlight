//! Routes that share the start of their path, guards, a rate limit and
//! middleware: a group of an application's routes.
//!
//! The route table is flat. A group is a way of writing routes, and each
//! route added inside one is a route of the application's, its template the
//! group's prefix and its own, so a host, the contract and a log line each
//! see one whole template.

use std::any::TypeId;
use std::fmt;
use std::sync::Arc;

use http::Method;
use http::request::Parts;
use lunarlight_http::{PathTemplate, Retirement, SecurityHeaders, TemplateError};

#[cfg(feature = "limit")]
use crate::admission::Unasked;
use crate::answer::{Answer, Answered};
use crate::app::{Answers, App, Erased};
use crate::before::{Before, DynBefore};
use crate::carried::Carried;
use crate::handler::Answering;
use crate::held::Hold;
#[cfg(feature = "idempotency")]
use crate::idempotency::Idempotent;
use crate::incoming::Incoming;
#[cfg(feature = "limit")]
use crate::limit::RateLimits;
use crate::refusal::Refusal;
use crate::router::RouteError;
use crate::wiring::{Need, Unwired, Wiring, keeping};

/// What parts the segments of a path and of a template.
const SLASH: char = '/';

/// A guard of a group: whether a request may reach a route of the group,
/// said of what the `http` crate holds of it and what the admissions put
/// beside it.
type Guard = Arc<dyn Fn(&Parts) -> Result<(), Refusal> + Send + Sync>;

/// What one group holds each request to a route of its by, in the order
/// a request passes them: its guards, its rate limits, its middleware, and
/// how it is told from one sent before; and what its answers carry,
/// security headers of its own and that its routes are going.
#[derive(Clone, Default)]
struct Layer {
    security: Option<Arc<SecurityHeaders>>,
    retirement: Option<Arc<Retirement>>,
    guards: Vec<Guard>,
    #[cfg(feature = "limit")]
    limits: Option<Arc<RateLimits>>,
    /// Each by its type, which an extractor asks for it by.
    middleware: Vec<(TypeId, Arc<dyn DynBefore + Send>)>,
    /// What its guards, its limits and its middleware take of a request.
    needs: Vec<Need>,
    /// What they read where the application has what gives it.
    reads: Vec<Need>,
    /// What they need of a route that changes something.
    changing: Vec<Need>,
    #[cfg(feature = "idempotency")]
    idempotent: Option<Arc<Idempotent>>,
}

impl Layer {
    /// Adds to `carried` what the answers of the group carry.
    fn carry(&self, carried: &Carried) {
        if let Some(security) = &self.security {
            carried.secured(security);
        }
        if let Some(retirement) = &self.retirement {
            carried.retired(retirement);
        }
    }

    /// Lets `incoming` past to what is inside the group, or answers it.
    ///
    /// Its answer carries the group's headers from here on, so that a
    /// refusal of the group's own carries them too.
    ///
    /// The guards are asked first, as they wait for nothing and a request
    /// one of them refuses costs a limit nothing; then the limits, so a
    /// request past one is not worked on; then the middleware, which may
    /// wait and may put more beside the request.
    ///
    /// A subject that reads who sent a request, and is not named by
    /// [`Group::wired`], finds nobody and so holds nobody, as a function
    /// cannot say that it was asked in vain. The log says that it may.
    ///
    /// # Errors
    ///
    /// The answer of the first of them that does not let it past.
    async fn held(&self, incoming: &mut Incoming) -> Result<(), Answered> {
        if let Some(carried) = Carried::of(incoming.parts()) {
            self.carry(carried);
        }
        for guard in &self.guards {
            guard(incoming.parts()).map_err(Answer::answer)?;
        }
        #[cfg(feature = "limit")]
        {
            if let Some(limits) = &self.limits {
                // A group holds routes alone, and each has a template.
                let template = incoming.template().map_or("", PathTemplate::as_str);
                let asked = limits.asked_at(incoming.parts(), template);
                if limits.misses(&asked) && Unasked::every(incoming.extensions()) {
                    incoming.logger().warning(
                        "no admission ran for the request, so a rate limit of its group that holds whoever sent it holds nobody: name what it reads with `Group::wired`",
                    );
                }
                let carried = Carried::of(incoming.parts()).cloned();
                let counted = limits
                    .admit(asked, incoming.logger(), carried.as_ref())
                    .await;
                counted.map_err(Answer::answer)?;
            }
        }
        for (_, before) in &self.middleware {
            before.before_boxed(incoming.parts_mut()).await?;
        }
        Ok(())
    }
}

/// What the routes of a group share: the start of their path, and what a
/// request passes before any of them answers it, guards, rate limits and
/// middleware of the group's own.
///
/// A prefix is written as a path template is, `/admin` or
/// `/teams/{team}`, with no `/` at its end, and may be empty, for a group
/// that shares a guard alone. A `&str` is a group of that prefix and
/// nothing else, so [`App::group`] takes either.
///
/// A guard reads the request and does not wait, as an extractor does not:
/// who sent the request is found by an admission before it, and read here
/// from the request's extensions, as [`Group::wired`] says. Everything a
/// group holds a request by is fixed before a route is added, so no route of
/// the group is added ahead of it.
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
    layer: Layer,
}

impl Group {
    /// A group whose routes' paths start with `prefix`, with no guard.
    #[must_use]
    pub fn new(prefix: impl Into<String>) -> Self {
        Self {
            prefix: prefix.into(),
            layer: Layer::default(),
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
        self.layer.guards.push(Arc::new(guard));
        self
    }

    /// The same group, each request to a route of it held to `limits`, in
    /// place of any it was given before.
    ///
    /// The limits are those of [`App::rate_limits`], kept in the same
    /// kind of store and failing as each says, with two differences. A
    /// request is counted once the admissions ran and the group's guards
    /// let it past, so a subject may be the account an admission found,
    /// where [`Group::wired`] says that it is read: a limit of whoever is
    /// signed in holds nobody where it does not, and the log says so. And
    /// each route of the group has buckets of its own: a subject is counted
    /// under the route's template, never the path a request wrote, so
    /// `/orders/1` and `/orders/2` take from one bucket and a path cannot
    /// be varied to reach a fresh one.
    #[cfg(feature = "limit")]
    #[must_use]
    pub fn rate_limits(mut self, limits: RateLimits) -> Self {
        self.layer.limits = Some(Arc::new(limits));
        self
    }

    /// The same group, asking `before` of each request to a route of it,
    /// after those it was given before: middleware of the group's own.
    ///
    /// It is asked once each [`App::before`] of the application let the
    /// request past, and the guards and the limits of this group did; a
    /// group inside this one asks its own after it.
    #[must_use]
    pub fn before<B: Before + Send + 'static>(self, before: B) -> Self {
        let mut group = self.wired(before.wiring());
        let before = Arc::new(before);
        group.layer.middleware.push((TypeId::of::<B>(), before));
        group
    }

    /// The same group, each route of it wired to `wiring` too: what the
    /// group's guards and the subjects of its limits read of a request that
    /// something else puts beside it.
    ///
    /// They are functions, which say no wiring of their own, so a guard that
    /// reads who is signed in is given beside the wiring of the extractor of
    /// the same, `<Session as Extract<()>>::wiring()`. An application that
    /// admits none does not start. What the wiring keeps is the extractor's,
    /// and is not put beside a request.
    #[must_use]
    pub fn wired(mut self, wiring: Wiring) -> Self {
        let Wiring {
            needs,
            reads,
            changing,
            ..
        } = wiring;
        self.layer.needs.extend(needs);
        self.layer.reads.extend(reads);
        self.layer.changing.extend(changing);
        self
    }

    /// The same group, each request to a route of it that changes something
    /// carried out once for each `Idempotency-Key`, as `idempotent` says, in
    /// place of what the group was given before and of what a group around
    /// it says.
    ///
    /// It is asked last, once every group the route is in let the request
    /// past, so an answer is given again only to who may still have it. One
    /// route is held to it by a group of no prefix that holds it alone, and
    /// a route that holds a connection open cannot be added inside.
    #[cfg(feature = "idempotency")]
    #[must_use]
    pub fn idempotent(mut self, idempotent: Idempotent) -> Self {
        self.layer.idempotent = Some(Arc::new(idempotent));
        self
    }

    /// The same group, each answer of a route of it carrying `headers`, in
    /// place of the application's and of those of a group around it.
    ///
    /// They replace the others whole and are not added to them, so what a
    /// group answers with is read where the group is declared: a page that
    /// a site of a partner's may frame is a group whose headers are the
    /// strict ones, framed by that site. An answer given before the request
    /// enters the group, by an [`App::before`] or a limit of the
    /// application's, carries the application's.
    #[must_use]
    pub fn security_headers(mut self, headers: SecurityHeaders) -> Self {
        self.layer.security = Some(Arc::new(headers));
        self
    }

    /// The same group, each answer of a route of it saying that the route
    /// is going, as `retirement` says, in place of what a group around it
    /// says.
    ///
    /// The answer carries `lunarlight-http`'s [`Retirement`]: a
    /// `Deprecation` of the day the route is deprecated from, a `Sunset` of
    /// the day it goes where that is decided, and a `Link` to what follows
    /// it and to where the change is explained. The route answers as it did
    /// until it is taken out of the application. A contract that describes
    /// it says the same, as `lunarlight-moth-contract` has it, and refuses a
    /// route that is taken out before its day.
    ///
    /// One route is retired by a group of no prefix that holds it alone:
    ///
    /// ```
    /// use std::task::Poll;
    ///
    /// use lunarlight_http::Retirement;
    /// use lunarlight_moth::{App, Group};
    ///
    /// let going = Retirement::read("2026-06-30T00:00:00Z", Some("2027-06-30T00:00:00Z"))?
    ///     .followed_by("/v2/notes")?;
    /// let app = App::new(()).group(Group::new("").retired(going), |app| {
    ///     app.get("/v1/notes", || async { "notes" })
    /// })?;
    /// let request = http::Request::get("/v1/notes").body(Vec::<u8>::new())?;
    /// let Poll::Ready(answer) = lunarlight_port::poll_once(app.answer(request)) else {
    ///     return Err("the handler answers at once".into());
    /// };
    /// assert_eq!(answer.headers()["deprecation"], "@1782777600");
    /// assert_eq!(answer.headers()["sunset"], "Wed, 30 Jun 2027 00:00:00 GMT");
    /// assert_eq!(answer.headers()["link"], r#"</v2/notes>; rel="successor-version""#);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn retired(mut self, retirement: Retirement) -> Self {
        self.layer.retirement = Some(Arc::new(retirement));
        self
    }
}

impl From<&str> for Group {
    fn from(prefix: &str) -> Self {
        Self::new(prefix)
    }
}

/// Its prefix, how many guards and how much middleware it has, and
/// whether it has limits: a guard is a function and middleware a value of
/// the application's, which show as nothing.
impl fmt::Debug for Group {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = f.debug_struct("Group");
        shown
            .field("prefix", &self.prefix)
            .field("guards", &self.layer.guards.len())
            .field("middleware", &self.layer.middleware.len());
        #[cfg(feature = "limit")]
        shown.field("limited", &self.layer.limits.is_some());
        #[cfg(feature = "idempotency")]
        if let Some(idempotent) = &self.layer.idempotent {
            shown.field("idempotent", idempotent);
        }
        shown.finish()
    }
}

/// A route that is going, and when.
pub(crate) struct Going {
    method: Method,
    template: String,
    retirement: Arc<Retirement>,
}

/// What every route added now shares: the prefix of the groups it is
/// added inside, and what each of them holds a request by, the outermost
/// first. Outside any group it is no prefix and nothing held.
#[derive(Default)]
pub(crate) struct Scope {
    prefix: String,
    layers: Vec<Arc<Layer>>,
}

impl Scope {
    /// Whether a route added now is added inside a group, one with no
    /// prefix among them.
    pub(crate) fn is_in_a_group(&self) -> bool {
        !self.layers.is_empty()
    }

    /// What the innermost group here that says its routes are going says.
    fn retirement(&self) -> Option<Arc<Retirement>> {
        let mut layers = self.layers.iter().rev();
        layers.find_map(|layer| layer.retirement.clone())
    }

    /// What the innermost group here that carries a request out once for
    /// each key does so by.
    #[cfg(feature = "idempotency")]
    fn idempotent(&self) -> Option<&Arc<Idempotent>> {
        let mut layers = self.layers.iter().rev();
        layers.find_map(|layer| layer.idempotent.as_ref())
    }

    /// Whether the answer of a route added now may be given again.
    #[cfg(all(feature = "idempotency", any(feature = "socket", feature = "sse")))]
    pub(crate) fn is_idempotent(&self) -> bool {
        self.idempotent().is_some()
    }

    /// This scope with `group` inside it: its prefix after this one's, and
    /// what it holds a request by after what these groups do.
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
        let mut layers = self.layers.clone();
        layers.push(Arc::new(group.layer));
        Ok(Self { prefix, layers })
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

    /// What a route of `method` added now is carried out once for each key
    /// by: what the innermost group that says so has, where sending a
    /// request to it again does its work twice.
    #[cfg(feature = "idempotency")]
    fn once(&self, method: &Method) -> Option<&Arc<Idempotent>> {
        self.idempotent().filter(|_| !method.is_idempotent())
    }

    /// `wiring` and `handler` of a route of `method`, carried out once for
    /// each key where it is to be.
    #[cfg(feature = "idempotency")]
    fn repeated<C: Send + Sync + 'static>(
        &self,
        method: &Method,
        wiring: Wiring,
        handler: Erased<C>,
    ) -> (Wiring, Erased<C>) {
        match self.once(method) {
            Some(idempotent) => (wiring.and(idempotent.wiring()), idempotent.around(handler)),
            None => (wiring, handler),
        }
    }

    /// `wiring`, and what each group here reads of a request.
    fn wired(&self, wiring: Wiring) -> Wiring {
        self.layers.iter().fold(wiring, |wiring, layer| {
            wiring.and(Wiring {
                needs: layer.needs.clone(),
                reads: layer.reads.clone(),
                changing: layer.changing.clone(),
                ..Wiring::nothing()
            })
        })
    }

    /// `wiring`, but for what the middleware of each group here gives.
    fn given(&self, wiring: Wiring) -> Wiring {
        self.layers
            .iter()
            .flat_map(|layer| &layer.middleware)
            .fold(wiring, |wiring, (kind, _)| wiring.given(*kind))
    }

    /// `handler`, answering a request once each group here let it past,
    /// the outermost first; the first that does not answers it in the
    /// handler's place.
    fn guarded<C: Send + Sync + 'static>(&self, handler: Erased<C>) -> Erased<C> {
        self.layers.iter().rev().fold(handler, |inner, layer| {
            let (layer, inner) = (Arc::clone(layer), Arc::new(inner));
            let held: Erased<C> = Box::new(move |mut incoming: Incoming, context: &Arc<C>| {
                let (layer, inner) = (Arc::clone(&layer), Arc::clone(&inner));
                let context = Arc::clone(context);
                Answering::new(async move {
                    match layer.held(&mut incoming).await {
                        Ok(()) => inner(incoming, &context).await,
                        Err(answered) => answered,
                    }
                })
            });
            held
        })
    }
}

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The application, with the routes that `routes` adds to it each
    /// under the prefix of `group` and behind its guards, its rate limits
    /// and its middleware.
    ///
    /// `routes` is handed the application and adds routes as it would
    /// anywhere, with [`App::get`], [`App::events`], a feature crate's or
    /// any other builder that adds one; a template written `/users` in the
    /// group `/admin` is the route `/admin/users`, and one written empty is
    /// the route `/admin` itself. A group inside a group adds its prefix
    /// after the outer one's, and holds a request once the outer one let
    /// it past. Every other builder says of the whole application what it
    /// says anywhere.
    ///
    /// A group holds a request once the application's own guards let it past, a
    /// route of the group is found for it, each admission that is read put
    /// beside it what it found and each [`App::before`] let it past, and before
    /// any extractor of the route's handler reads it: by its guards, then its
    /// rate limits, then its middleware, and last by whether it was sent
    /// before, as `Group::idempotent` has it. A path under the prefix that no
    /// route matches is no route's of the group: the application's fallback
    /// answers it, or `404`, whatever the group would say of it.
    ///
    /// # Errors
    ///
    /// [`RouteError::Template`] where the prefix is not empty and is no
    /// path template or ends with a `/`, or where a route inside is written
    /// with a template that neither is empty nor starts with a `/`;
    /// [`RouteError::FallbackGrouped`] where `routes` adds a fallback, which
    /// is the whole application's; [`RouteError::Streamed`] where it adds a
    /// route that holds a connection to a group whose answers are given
    /// again; and whatever `routes` fails with.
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
    /// under the prefix of each group it is added inside and behind what
    /// each holds a request by: the one way a route reaches the table.
    ///
    /// What `wiring` keeps is put beside each request as the last thing
    /// before `handler` reads it. What it needs that neither the route nor a
    /// group of it gives is kept, for the application's start to refuse
    /// where nothing gives it by then.
    ///
    /// # Errors
    ///
    /// As [`App::route`] says.
    pub(crate) fn add(
        &mut self,
        method: Method,
        template: &str,
        wiring: Wiring,
        handler: Erased<C>,
    ) -> Result<(), RouteError> {
        let written = self.scope.written(template)?;
        #[cfg(feature = "idempotency")]
        let (wiring, handler) = self.scope.repeated(&method, wiring, handler);
        let pieces = wiring.reads_pieces();
        let route = format!("{method} {written}");
        let wiring = self.scope.wired(wiring);
        self.changes.route(&route, !method.is_safe(), &wiring);
        let wiring = wiring.of_method(&method);
        let asks = wiring.asks();
        let Wiring { needs, kept, .. } = self.scope.given(wiring).settled();
        let handler = self.scope.guarded(keeping(kept, handler));
        let answers = Answers { handler, asks };
        let template = self.router.add(method.clone(), &written, answers)?;
        self.unwired
            .extend(Unwired::of(&route, Some(&template), needs));
        if pieces {
            self.pipeline.pieces.routes.push(template);
        }
        #[cfg(feature = "idempotency")]
        if let Some(idempotent) = self.scope.once(&method) {
            let asking = (method.clone(), written.clone(), idempotent.keyed());
            self.pipeline.asking.push(asking);
        }
        if let Some(retirement) = self.scope.retirement() {
            let going = Going {
                method,
                template: written,
                retirement,
            };
            self.pipeline.going.push(going);
        }
        Ok(())
    }

    /// When the route of `method` and `template`, its whole template, goes,
    /// where the innermost group that says so has it, as
    /// [`Group::retired`] has: what a contract of the application's routes
    /// says of it too.
    #[must_use]
    pub fn retirement(&self, method: &Method, template: &str) -> Option<&Retirement> {
        self.pipeline
            .going
            .iter()
            .find(|going| going.method == *method && going.template == template)
            .map(|going| &*going.retirement)
    }
}

#[cfg(test)]
mod tests;
