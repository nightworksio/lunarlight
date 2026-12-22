//! An application: its context, its routes, and how it answers a request.

use std::error::Error;
use std::fmt;
use std::future::Future;
use std::marker::PhantomData;
use std::sync::{Arc, Mutex, PoisonError};
#[cfg(feature = "schedule")]
use std::time::SystemTime;

use http::request::Parts;
use http::{Method, Request, StatusCode};
use lunarlight_http::{Listening, PathTemplate};
use lunarlight_port::Boxed;
#[cfg(feature = "problem")]
use lunarlight_problem::{Code, Explain};
use lunarlight_rand::Random;
use lunarlight_redact::Redactor;
#[cfg(feature = "schedule")]
use lunarlight_schedule::Schedule;

use crate::admission::Admissions;
use crate::after::{After, Afters, Then};
use crate::answer::{Answer, Answered, Response, empty};
use crate::before::Middleware;
use crate::cors::Cors;
use crate::extensions::Extensions;
use crate::group::Scope;
use crate::guard::Guards;
use crate::handler::{Answering, Handler};
use crate::held::{Hold, Unheld};
use crate::ids::{RequestId, RequestIds};
use crate::incoming::Incoming;
#[cfg(feature = "schedule")]
use crate::jobs::{self, Fired, Job, JobError};
#[cfg(feature = "limit")]
use crate::limit::RateLimits;
use crate::log::{Level, Line, Log, Logger};
use crate::pipeline::{Limits, Pipeline, Said, Stage};
use crate::refusal::Refusal;
use crate::router::{Found, RouteError, Router};
use crate::start::{self, StartError, Step};
use crate::taken::Taken;
use crate::watch::{self, Ended, Watch};
#[cfg(feature = "webhook")]
use crate::webhook::{Hooked, Webhook};

/// A handler with its arguments' types forgotten, as the table holds it.
pub(crate) type Erased<C> = Box<dyn Fn(Incoming, &Arc<C>) -> Answering + Send + Sync>;

/// An application: its context `C`, the ports and the config its handlers
/// use, and its routes.
///
/// It is made with [`App::new`] and its builders, and a host hands it each
/// request with [`App::answer`]. Every wire is checked by the compiler: a
/// handler that asks for a part the context does not hold does not build,
/// and nothing is looked up while the application runs.
///
/// Every request passes through its pipeline, each [`Stage`] of which is
/// on until the application takes it out with [`App::without`].
///
/// `K` says whether it holds a connection open past its answer: [`Unheld`]
/// unless a route of [`App::events`] or [`App::socket`] does, which makes
/// it [`Held`](crate::Held). A host that can hold no connection serves an
/// `App<C>`, which is `App<C, Unheld>`, so an application that holds one
/// does not build for it.
pub struct App<C, K: Hold = Unheld> {
    context: Arc<C>,
    pub(crate) router: Router<Erased<C>>,
    pipeline: Pipeline,
    /// What holds each request before any route sees it.
    guards: Guards,
    /// What finds who sent each request before its handler runs.
    pub(crate) admissions: Admissions,
    /// What it asks of each request before its handler runs.
    pub(crate) middleware: Middleware,
    /// What each route added now shares: the groups it is added inside.
    pub(crate) scope: Scope,
    /// The steps it runs as it starts. A future that can be sent need not
    /// be shared, so they are behind a lock, which the application's
    /// builders and its start reach through `&mut` alone, for the
    /// application to be shared across threads as a host serves it.
    steps: Mutex<Vec<Step>>,
    /// What the parts of the application that the core does not know keep
    /// in it, one value of each type.
    extensions: Extensions,
    /// Its jobs, in the order they were added.
    #[cfg(feature = "schedule")]
    jobs: Vec<Job<C>>,
    /// What it does once it has answered, in the order it was handed it.
    afters: Afters,
    /// Whether it holds a connection: a type alone, which a host's `serve`
    /// is held to.
    holding: PhantomData<fn() -> K>,
}

impl<C: Send + Sync + 'static> App<C> {
    /// The application of `context`, with no route and every stage of its
    /// pipeline on: a body of at most [`Limits::new`]'s bound, each
    /// request's id read from `x-request-id` or counted out until a host
    /// gives it a source to draw from, and lines through a redactor of
    /// every rule that ships, written nowhere until it or its host names a
    /// sink.
    #[must_use]
    pub fn new(context: C) -> Self {
        Self {
            context: Arc::new(context),
            router: Router::new(),
            pipeline: Pipeline::new(),
            guards: Guards::default(),
            admissions: Admissions::default(),
            middleware: Middleware::default(),
            scope: Scope::default(),
            steps: Mutex::new(Vec::new()),
            extensions: Extensions::default(),
            #[cfg(feature = "schedule")]
            jobs: Vec::new(),
            afters: Afters::default(),
            holding: PhantomData,
        }
    }
}

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The same application, holding what `G` says: the type a route that
    /// holds a connection makes of it, everything else as it was.
    #[cfg(any(feature = "sse", feature = "socket"))]
    pub(crate) fn holding<G: Hold>(self) -> App<C, G> {
        App {
            context: self.context,
            router: self.router,
            pipeline: self.pipeline,
            guards: self.guards,
            admissions: self.admissions,
            middleware: self.middleware,
            scope: self.scope,
            steps: self.steps,
            extensions: self.extensions,
            #[cfg(feature = "schedule")]
            jobs: self.jobs,
            afters: self.afters,
            holding: PhantomData,
        }
    }

    /// The application, running `work` as the step `name` when it starts:
    /// a migration, a queue opened, whatever must have happened before the
    /// first request is answered.
    ///
    /// Its steps run once, in the order they are added, when the host
    /// calls [`App::start`]. What a step answers is dropped; its error
    /// fails the start, and is kept.
    #[must_use]
    pub fn starting<T, E>(
        mut self,
        name: impl Into<String>,
        work: impl Future<Output = Result<T, E>> + Send + 'static,
    ) -> Self
    where
        E: Error + Send + Sync + 'static,
    {
        let steps = self.steps.get_mut().unwrap_or_else(PoisonError::into_inner);
        steps.push(Step::new(name.into(), work));
        self
    }

    /// The application, its start steps run: what a host awaits once,
    /// before it hands the application a request.
    ///
    /// The steps run in the order they were added, and the first that
    /// fails stops the rest.
    ///
    /// # Errors
    ///
    /// [`StartError::Failed`] where a step failed, its own error the
    /// source.
    pub fn start(mut self) -> impl Future<Output = Result<Self, StartError>> + Send {
        let steps = self.steps.get_mut().unwrap_or_else(PoisonError::into_inner);
        let steps = std::mem::take(steps);
        async move {
            start::run(steps).await?;
            Ok(self)
        }
    }

    /// The application, keeping `value` beside it, in place of any value of
    /// its type it kept before.
    ///
    /// A feature crate adds to an application through an extension trait
    /// of its own, and keeps what it adds here, under a type of its own:
    /// the consumers of its queues, say, which its host reads as it sets
    /// up. The core holds the value and knows nothing of it, so it names
    /// no feature crate. A value is read by its type as the host sets up,
    /// before it serves, and never while a request is answered: a handler
    /// takes what it needs from the context, which the compiler checks.
    #[must_use]
    pub fn extend<T: Send + Sync + 'static>(mut self, value: T) -> Self {
        self.extensions.insert(value);
        self
    }

    /// The value of type `T` it keeps, where it keeps one: what a host
    /// reads of the parts a feature crate added.
    #[must_use]
    pub fn extension<T: 'static>(&self) -> Option<&T> {
        self.extensions.get()
    }

    /// The value of type `T` it keeps, to change, where it keeps one.
    #[must_use]
    pub fn extension_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.extensions.get_mut()
    }

    /// The value of type `T` it keeps, taken out, where it keeps one: for
    /// an extension trait that rebuilds the value it keeps, or a host that
    /// owns what it reads.
    pub fn take_extension<T: 'static>(&mut self) -> Option<T> {
        self.extensions.remove()
    }

    /// The application, with `stage` of its pipeline taken out.
    #[must_use]
    pub fn without(mut self, stage: Stage) -> Self {
        self.pipeline.take_out(stage);
        self
    }

    /// Whether `stage` of its pipeline is on.
    #[must_use]
    pub fn is_on(&self, stage: Stage) -> bool {
        self.pipeline.is_on(stage)
    }

    /// The application, reading as much of a request as `limits` say.
    #[must_use]
    pub fn limits(mut self, limits: Limits) -> Self {
        self.pipeline.limits = limits;
        self
    }

    /// The most bytes of a body it reads, where its body limit is on: what
    /// a host reads of a body before it hands the request over. A host
    /// that reads one byte more, or reads none of a body whose
    /// `Content-Length` announces more, hands the request over for the
    /// application to refuse.
    #[must_use]
    pub fn most_body(&self) -> Option<usize> {
        self.is_on(Stage::BodyLimit)
            .then(|| self.pipeline.limits.most_body())
    }

    /// What a host reads of the body of a request with `headers` before it
    /// hands the request over: as much as [`App::most_body`] says, its
    /// `Content-Length` read as the application reads it, as [`Taken`]
    /// says.
    #[must_use]
    pub fn taken(&self, headers: &http::HeaderMap) -> Taken {
        Taken::new(self.most_body(), headers)
    }

    /// The application, reading and answering each request's id where
    /// `ids` say.
    #[must_use]
    pub fn request_ids(mut self, ids: RequestIds) -> Self {
        self.pipeline.ids.name(ids);
        self
    }

    /// The application, drawing each new request id from `random`: the
    /// host's source of random bytes.
    #[must_use]
    pub fn random(mut self, random: impl Random + Send + 'static) -> Self {
        self.pipeline.ids.draw_from(Box::new(random));
        self
    }

    /// The application, writing its lines to `sink`.
    #[must_use]
    pub fn log(mut self, sink: impl Log + 'static) -> Self {
        let sink: Arc<dyn Log> = Arc::new(sink);
        self.pipeline.logs = Arc::new((*self.pipeline.logs).clone().to(sink));
        self
    }

    /// The application, passing each line it logs through `redactor`: one
    /// that knows the secrets the application holds, beside the rules that
    /// ship.
    #[must_use]
    pub fn redactor(mut self, redactor: Redactor) -> Self {
        self.pipeline.logs = Arc::new((*self.pipeline.logs).clone().through(redactor));
        self
    }

    /// The application, telling `watch` of each request it answers and
    /// each job it runs, as each begins and how it ended, after the watches
    /// it took before: tracing, or metrics, which a feature crate gives.
    ///
    /// A watch is told of a request before it is routed, so a request
    /// refused before any route answers it is told of too, and of how it
    /// was answered once its response is written; and of a job its host
    /// fires, once its work has run or failed.
    #[must_use]
    pub fn watch(mut self, watch: impl Watch + 'static) -> Self {
        self.pipeline.watches.push(Box::new(watch));
        self
    }

    /// The application, doing `after`'s work once it has answered, after
    /// the work it took before: what a watch kept, sent on, which no
    /// request waits for.
    #[must_use]
    pub fn after(mut self, after: impl After + Send + 'static) -> Self {
        self.afters.push(Box::new(after));
        self
    }

    /// The work it does now that it has answered, each [`After`]'s in the
    /// order it was handed them, or `None` where none has any: what its
    /// host runs where it can do work that answers no one, `then` saying
    /// whether the host goes on once it is done.
    #[must_use]
    pub fn afterwards(&self, then: Then) -> Option<Boxed<'static, ()>> {
        self.afters.work(then)
    }

    /// A line of its host's own, `text` at `level`, through the redactor
    /// its lines pass through, for the host to write where it writes its
    /// own, as [`host_line`](crate::host_line) says.
    #[must_use]
    pub fn host_line(&self, level: Level, text: &str) -> Line {
        self.pipeline.logs.host_line(level, text)
    }

    /// The application, answering each refusal that `codes` names a code
    /// for as its own problem of that code, explained as the refusal
    /// explains itself; a refusal it names none for is answered as a
    /// problem of the type `about:blank`, its status alone saying what
    /// it is.
    ///
    /// A feature crate's refusal is one of them, [`Refusal::Feature`],
    /// and `codes` names a code for it by what it was made of, through
    /// [`FeatureRefusal::refused`](crate::FeatureRefusal::refused).
    ///
    /// A problem answers with the status its code is declared with, so
    /// each code is best declared with the status of the refusals it is
    /// named for, as [`Refusal::status`] gives it.
    #[cfg(feature = "problem")]
    #[must_use]
    pub fn codes(
        mut self,
        codes: impl Fn(&Refusal) -> Option<Code> + Send + Sync + 'static,
    ) -> Self {
        self.pipeline.explainer = Some(Arc::new(move |refusal: &Refusal| {
            codes(refusal).map(|code| refusal.explain(code).answer())
        }));
        self
    }

    /// The application, answering only a request sent to where `listening`
    /// says it listens, from a page of its own or one its CORS lets past:
    /// the guard against a page of another site, and against a name
    /// rebound to the application's address.
    ///
    /// A request whose `Host` is missing, sent twice, names a host it does
    /// not answer as, or names another than the authority its target
    /// names, as one in HTTP/2 or of an absolute target may, is refused
    /// [`Refusal::Misdirected`]; and one whose `Origin` is sent twice,
    /// cannot be read or names an origin that is not one it answers at is
    /// refused [`Refusal::CrossOrigin`], unless [`App::cors`] lets it past:
    /// an origin it lists, or, where it lets in every origin, a request
    /// with no credential its browser added of its own, as [`Cors`] says.
    /// Each is refused before its body is held to the limit and before any
    /// route sees it. A request with no `Origin`, which a script or a
    /// command-line client sends, is let through: a browser always names
    /// it.
    ///
    /// `listening` is `lunarlight-http`'s: the port a request names,
    /// whether the application is served over TLS, which a `Host` with no
    /// port names the port of, whether it is offered past this machine,
    /// and the names it answers to besides loopback's. An application
    /// behind a proxy that ends TLS names the port and the scheme its
    /// clients reach, not the ones it binds.
    #[must_use]
    pub fn listening(mut self, listening: Listening) -> Self {
        self.guards.listening = Some(listening);
        self
    }

    /// The application, answering as `cors` says which pages of other
    /// origins may read its answers, in place of any it was given before.
    ///
    /// A browser's preflight is answered before any route, `204` with what
    /// `cors` lets in, or refused [`Refusal::Preflight`]; every other
    /// answer to a page of an origin it lets in says that the page may
    /// read it, whatever answered it, a refusal and a problem among them.
    #[must_use]
    pub fn cors(mut self, cors: Cors) -> Self {
        self.guards.cors = Some(cors);
        self
    }

    /// The application, holding each request to `limits`, in place of any
    /// it was given before.
    ///
    /// A request is held to them after the guards of [`App::listening`],
    /// the body limit and a preflight [`App::cors`] answers, and before
    /// any route sees it: one that is refused is answered
    /// [`Refusal::RateLimited`] or [`Refusal::LimitUnkept`], and no
    /// handler runs.
    #[cfg(feature = "limit")]
    #[must_use]
    pub fn rate_limits(mut self, limits: RateLimits) -> Self {
        self.guards.limits = Some(limits);
        self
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
    /// template written alike. Inside [`App::group`], the template is the
    /// group's prefix and `template`.
    pub fn route<H, Args>(
        mut self,
        method: Method,
        template: &str,
        handler: H,
    ) -> Result<Self, RouteError>
    where
        H: Handler<C, Args>,
    {
        let erased: Erased<C> = Box::new(move |incoming, context| handler.call(incoming, context));
        self.add(method, template, erased)?;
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

    /// The application, with a `POST` of `template` that `hook` verifies
    /// as a webhook's delivery before `handler` answers it.
    ///
    /// The body is checked as it was received, byte for byte, before any
    /// extractor reads it, and the handler is then handed it as any other
    /// is, as [`Body`](crate::Body), [`Text`](crate::Text) or
    /// [`Json`](crate::Json), with what was proven of it as a
    /// `lunarlight_webhook::Verified`. A delivery that fails its check, or
    /// that was verified once before where the hook remembers them, reaches
    /// no handler: it is answered as [`Refusal::Unverified`], and its log
    /// line says why.
    ///
    /// # Errors
    ///
    /// As [`App::route`] says.
    #[cfg(feature = "webhook")]
    pub fn webhook<H, Args>(
        mut self,
        template: &str,
        hook: Webhook,
        handler: H,
    ) -> Result<Self, RouteError>
    where
        H: Handler<C, Args>,
    {
        let hook = Arc::new(hook);
        let handler = Arc::new(handler);
        let erased: Erased<C> = Box::new(move |mut incoming, context| {
            let hook = Arc::clone(&hook);
            let handler = Arc::clone(&handler);
            let context = Arc::clone(context);
            Answering::new(async move {
                match hook.check(&incoming).await {
                    Ok(verified) => {
                        incoming.extensions_mut().insert(Hooked(verified));
                        handler.call(incoming, &context).await
                    }
                    Err(refused) => Refusal::Unverified { refused }.answer(),
                }
            })
        });
        self.add(Method::POST, template, erased)?;
        Ok(self)
    }

    /// The application, with the job `name` doing `job` each time
    /// `schedule` fires.
    ///
    /// The core keeps no clock and no timer, as it reaches no runtime: a
    /// host reads the application's [`jobs`](Self::jobs) and maps each to
    /// a trigger of its own, a platform's cron or a timer it sleeps on, and
    /// [`fire`](Self::fire)s the job by its name when it goes off. The job
    /// is handed the context and what fired it, the instant it was due at
    /// among it.
    ///
    /// # Errors
    ///
    /// [`JobError::Repeated`] where the application has a job of the name
    /// already, which a host could not tell from it.
    #[cfg(feature = "schedule")]
    pub fn schedule<J, F, E>(
        mut self,
        name: impl Into<String>,
        schedule: Schedule,
        job: J,
    ) -> Result<Self, JobError>
    where
        J: Fn(Arc<C>, Fired) -> F + Send + Sync + 'static,
        F: Future<Output = Result<(), E>> + Send + 'static,
        E: Error + Send + Sync + 'static,
    {
        let name = name.into();
        if self.jobs.iter().any(|job| job.name == name) {
            return Err(JobError::Repeated { name });
        }
        self.jobs.push(Job::new(name, schedule, job));
        Ok(self)
    }

    /// Its jobs, each its name and its schedule, in the order they were
    /// added: what a host maps to its triggers.
    #[cfg(feature = "schedule")]
    pub fn jobs(&self) -> impl Iterator<Item = (&str, &Schedule)> {
        self.jobs
            .iter()
            .map(|job| (job.name.as_str(), &job.schedule))
    }

    /// Each job and the instant it is due at, for every instant one fires
    /// at after `after` and no later than `until`, in the order of their
    /// instants, and of the jobs' where two are due at once: what a host
    /// fires when a trigger of its own goes off at `until`, its last at
    /// `after`.
    ///
    /// A job of every minute is due as many times as there are minutes
    /// between the two, so a host that was down a while bounds the stretch
    /// it asks for.
    #[cfg(feature = "schedule")]
    #[must_use]
    pub fn due(&self, after: SystemTime, until: SystemTime) -> Vec<(&str, SystemTime)> {
        let mut due: Vec<(&str, SystemTime)> = self
            .jobs
            .iter()
            .flat_map(|job| {
                jobs::fires(&job.schedule, after, until).map(|at| (job.name.as_str(), at))
            })
            .collect();
        due.sort_by_key(|(_, at)| *at);
        due
    }

    /// The job that is due first after `after`, and its instant, the first
    /// added of those due at once: what a host that keeps a timer of its
    /// own sleeps until.
    #[cfg(feature = "schedule")]
    #[must_use]
    pub fn next_due(&self, after: SystemTime) -> Option<(&str, SystemTime)> {
        self.jobs
            .iter()
            .filter_map(|job| jobs::next(&job.schedule, after).map(|at| (job.name.as_str(), at)))
            .min_by_key(|(_, at)| *at)
    }

    /// Runs the job `name` for the instant `due`, and logs that it ran or
    /// that it failed. The run borrows nothing of the application, so a
    /// host can spawn it.
    ///
    /// A host hands each run the instant it was due at, and not the one it
    /// runs at, so that a run that is late does the work of its own
    /// instant.
    ///
    /// # Errors
    ///
    /// [`JobError::Unknown`] where the application has no job of the name,
    /// and [`JobError::Failed`] where its work failed, its own error the
    /// source, which the log line leaves out as the error's `Display` does.
    #[cfg(feature = "schedule")]
    pub fn fire(
        &self,
        name: &str,
        due: SystemTime,
    ) -> impl Future<Output = Result<(), JobError>> + Send + use<C, K> {
        let logs = Arc::clone(&self.pipeline.logs);
        let running = self
            .jobs
            .iter()
            .find(|job| job.name == name)
            .map(|job| job.run(Arc::clone(&self.context), Fired::new(name, due, &logs)));
        let watching = if running.is_some() {
            self.pipeline.watching_job(name, due)
        } else {
            Vec::new()
        };
        let name = name.to_owned();
        async move {
            let Some(running) = running else {
                return Err(JobError::Unknown { name });
            };
            match running.await {
                Ok(()) => {
                    logs.write(Level::Info, None, &format!("the job `{name}` ran"));
                    watch::ended(watching, &Ended::Ran);
                    Ok(())
                }
                Err(fault) => {
                    let failed = JobError::Failed { name, fault };
                    logs.write(Level::Error, None, &failed.to_string());
                    watch::ended(watching, &Ended::Failed { fault: &failed });
                    Err(failed)
                }
            }
        }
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
    /// It passes through the pipeline: its id is read or drawn, and each
    /// watch is told it began. The guards the application declared hold it
    /// first: one sent elsewhere is refused, a body longer than the limit
    /// is refused `413`, a browser's preflight is answered, and the rate
    /// limits are asked. The route its method and its path find answers
    /// it, once each admission the application took has put beside it
    /// what it found, as [`App::admitting`] says, and each [`App::before`]
    /// and each guard of its group let it past; a path no route matches
    /// is answered `404`, and one routed for other methods alone `405`,
    /// with an `Allow` that names them. The body
    /// is whatever the host read of it, whole. A refusal and a problem are
    /// answered as problem documents, the answer carries the request's id
    /// and what its CORS says of it, the request and its answer are
    /// logged, and each watch is told how it was answered. The answer to a
    /// `HEAD` has no body.
    pub fn answer<B: Into<Vec<u8>>>(
        &self,
        request: Request<B>,
    ) -> impl Future<Output = Response> + Send + '_ {
        self.answering(request, None)
    }

    /// The answer to `request`, which opens a connection its host holds
    /// for whatever the application says, such as a room of a Durable
    /// Object's: answered as [`App::answer`] answers it, but where its
    /// route is found and each admission put beside it what it found,
    /// `admits` says whether it may open the connection, and a refusal of
    /// it is answered in the handler's place.
    ///
    /// So the check a host asks of a connection it holds is asked of a
    /// stream its route answers as of a socket it opens past the router,
    /// with [`App::admit`], and who may read a room is held alike over
    /// both.
    pub fn answer_admitting<'a, B: Into<Vec<u8>>>(
        &'a self,
        request: Request<B>,
        admits: &'a (dyn Fn(&Parts) -> Result<(), Refusal> + Sync),
    ) -> impl Future<Output = Response> + Send + 'a {
        self.answering(request, Some(admits))
    }

    /// The answer to `request`, as [`App::answer`] says, asking `admits`,
    /// where there is one, once the admissions ran.
    fn answering<'a, B: Into<Vec<u8>>>(
        &'a self,
        request: Request<B>,
        admits: Option<Admits<'a>>,
    ) -> impl Future<Output = Response> + Send + 'a {
        let (mut parts, body) = request.into_parts();
        let body: Vec<u8> = body.into();
        let pipeline = &self.pipeline;
        let id = pipeline.id(&parts.headers);
        let watching = pipeline.watching(&mut parts, id.as_ref());
        let method = parts.method.clone();
        let path = parts.uri.path().to_owned();
        let mut crossing = self.guards.crossing(&parts);
        let preflight = crossing
            .as_mut()
            .and_then(|crossing| crossing.preflight.take());
        let stopped = self.stopped(&parts, body.len(), preflight);
        #[cfg(feature = "limit")]
        let asked = self.guards.asked(&parts);
        async move {
            let (answered, route) = if let Some(answered) = stopped {
                (answered, None)
            } else {
                #[cfg(feature = "limit")]
                let limited = self
                    .guards
                    .limit(&asked, &pipeline.logs, id.as_ref())
                    .await
                    .err();
                #[cfg(not(feature = "limit"))]
                let limited: Option<Refusal> = None;
                match limited {
                    Some(refusal) => (refusal.answer(), None),
                    None => match self.begin(parts, body, id.clone(), admits).await {
                        Ok((answered, template)) => (answered, Some(template)),
                        Err(refusal) => (refusal.answer(), None),
                    },
                }
            };
            let routed = match &route {
                Some(template) => template.as_str().to_owned(),
                None => path,
            };
            let said = Said {
                method: &method,
                routed: &routed,
                id: id.as_ref(),
            };
            let mut response = pipeline.finish(answered, &said);
            if let Some(crossing) = crossing {
                crossing.carry(response.headers_mut());
            }
            let ended = Ended::Answered {
                status: response.status(),
                route: route.as_deref(),
            };
            watch::ended(watching, &ended);
            response
        }
    }

    /// What the guards the application declared make of `request`, which
    /// its host hands to something other than a route: a connection it
    /// holds by means of its own, which the application opens for it.
    ///
    /// It is held as [`App::answer`] holds every request, before any route
    /// would see it: one sent elsewhere or from a page of another site is
    /// refused, a browser's preflight is answered, and the rate limits are
    /// asked, so that a connection opened past the router is guarded as
    /// any request is. Where it passes, each admission the application
    /// took puts beside it what it found, as [`App::admitting`] says, each
    /// [`App::before`] is asked of it, and may answer it, and its id is
    /// put beside it too, for [`App::refuse`]: so whatever holds
    /// the connection reads who opened it from its extensions, as a
    /// handler's extractors do. The answer is then the headers that
    /// whatever answers it carries, its id and what its CORS says of it;
    /// where it does not pass, the response that answers it in its place,
    /// its line written to the log.
    ///
    /// # Errors
    ///
    /// The response a guard or an [`App::before`] answers the request
    /// with in place of whatever the host would hand it to.
    pub fn admit<'a>(
        &'a self,
        request: &'a mut Parts,
    ) -> impl Future<Output = Result<http::HeaderMap, Response>> + Send + 'a {
        let pipeline = &self.pipeline;
        let id = pipeline.id(&request.headers);
        let method = request.method.clone();
        let path = request.uri.path().to_owned();
        let mut crossing = self.guards.crossing(request);
        let preflight = crossing
            .as_mut()
            .and_then(|crossing| crossing.preflight.take());
        let stopped = self.stopped(request, 0, preflight);
        #[cfg(feature = "limit")]
        let asked = self.guards.asked(request);
        async move {
            #[cfg(feature = "limit")]
            let stopped = match stopped {
                Some(answered) => Some(answered),
                None => self
                    .guards
                    .limit(&asked, &pipeline.logs, id.as_ref())
                    .await
                    .err()
                    .map(Answer::answer),
            };
            let stopped = if stopped.is_some() {
                stopped
            } else {
                self.admissions.admit(request).await;
                self.middleware.before(request).await.err()
            };
            if let Some(answered) = stopped {
                let said = Said {
                    method: &method,
                    routed: &path,
                    id: id.as_ref(),
                };
                let mut response = pipeline.finish(answered, &said);
                if let Some(crossing) = crossing {
                    crossing.carry(response.headers_mut());
                }
                return Err(response);
            }
            let mut headers = http::HeaderMap::new();
            pipeline.identify(&mut headers, id.as_ref());
            if let Some(crossing) = crossing {
                crossing.carry(&mut headers);
            }
            if let Some(id) = id {
                request.extensions.insert(id);
            }
            Ok(headers)
        }
    }

    /// The answer to the request of `request`, which [`App::admit`] let
    /// past, refused by whatever its host handed it to, as a connection's
    /// own check refuses one whose bearer token does not hold.
    ///
    /// It is answered as [`App::answer`] answers a refusal: as a problem
    /// document, with the request's id that [`App::admit`] put beside it
    /// and what its CORS says of it, and with its line in the log.
    #[must_use]
    pub fn refuse(&self, request: &Parts, refusal: Refusal) -> Response {
        let said = Said {
            method: &request.method,
            routed: request.uri.path(),
            id: request.extensions.get::<RequestId>(),
        };
        let mut response = self.pipeline.finish(refusal.answer(), &said);
        if let Some(crossing) = self.guards.crossing(request) {
            crossing.carry(response.headers_mut());
        }
        response
    }

    /// The answer to the request of `request` with a body of `length`
    /// bytes that its guards give before any route or rate limit is asked,
    /// where they give one: its refusal where it was sent elsewhere or its
    /// body is past the limit, and else the answer to its `preflight`,
    /// where it is a browser's.
    fn stopped(
        &self,
        request: &http::request::Parts,
        length: usize,
        preflight: Option<Result<http::HeaderMap, crate::CorsRefused>>,
    ) -> Option<Answered> {
        if let Err(refusal) = self.guards.here(request) {
            return Some(refusal.answer());
        }
        if let Some(refusal) = self.pipeline.oversized(&request.headers, length) {
            return Some(refusal.answer());
        }
        match preflight? {
            Ok(allowed) => {
                let mut answer = empty(StatusCode::NO_CONTENT);
                *answer.headers_mut() = allowed;
                Some(answer.answer())
            }
            Err(refused) => Some(Refusal::Preflight { refused }.answer()),
        }
    }

    /// The handler's answer to the request of `parts` and `body` with the
    /// id `id`, once each admission put beside it what it found, each
    /// [`App::before`] let it past and `admits`, where there is one, let
    /// it in, and its route's template; the answer of a `before` in the
    /// handler's place; or the refusal of a path no route answers, or of
    /// `admits`.
    async fn begin(
        &self,
        mut parts: Parts,
        body: Vec<u8>,
        id: Option<RequestId>,
        admits: Option<Admits<'_>>,
    ) -> Result<(Answered, Arc<PathTemplate>), Refusal> {
        let route = match self.router.find(&parts.method, parts.uri.path(), &mut 0) {
            Found::Route(route) => route,
            Found::Unrouted => return Err(Refusal::NotFound),
            Found::Unallowed(allowed) => return Err(Refusal::MethodNotAllowed { allowed }),
        };
        let values = route
            .template
            .matches(parts.uri.path())
            .unwrap_or_default()
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        let template = Arc::clone(&route.template);
        self.admissions.admit(&mut parts).await;
        if let Err(answered) = self.middleware.before(&mut parts).await {
            return Ok((answered, template));
        }
        if let Some(admits) = admits {
            admits(&parts)?;
        }
        let logger = Logger::new(Arc::clone(&self.pipeline.logs), id);
        let limits = self.pipeline.limits;
        let incoming = Incoming::new(parts, body, Arc::clone(&template), values, logger, limits);
        Ok(((route.handler)(incoming, &self.context).await, template))
    }
}

/// What lets a request into a connection its host holds, once the
/// admissions put who sent it beside it, as [`App::answer_admitting`] asks.
type Admits<'a> = &'a (dyn Fn(&Parts) -> Result<(), Refusal> + Sync);

/// How many routes it has; its context is the application's to show.
impl<C, K: Hold> fmt::Debug for App<C, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("App")
            .field("routes", &self.router.routes().count())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
