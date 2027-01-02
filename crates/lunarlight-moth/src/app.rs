//! An application: its context, its routes, and how it answers a request.

use std::any::TypeId;
use std::fmt;
use std::future::Future;
use std::marker::PhantomData;
use std::sync::{Arc, Mutex, PoisonError};

use http::request::Parts;
use http::{Method, Request};
use lunarlight_http::PathTemplate;
use lunarlight_port::{Boxed, all};

use crate::admission::Admissions;
use crate::after::{Afters, Then};
use crate::answer::Response;
use crate::before::Middleware;
use crate::first::First;
use crate::group::Scope;
use crate::guard::Guards;
use crate::handler::Answering;
use crate::held::{Hold, Unheld};
use crate::hosted::{Features, Runs};
use crate::incoming::Incoming;
#[cfg(feature = "schedule")]
use crate::jobs::Job;
use crate::later::{Leftovers, Unfinished};
use crate::pipeline::{Pipeline, Stage};
use crate::refusal::Refusal;
use crate::router::Router;
use crate::start::{self, StartError, Step};
use crate::taken::Taken;
use crate::unread::Unread;
use crate::wake::{self, Wake};
use crate::wiring::{Changes, Unwired};
use lunarlight_log::{Level, Line};

mod admitting;
mod answering;
mod building;
mod carrying;
mod handing;
mod routed;
mod routes;
#[cfg(feature = "schedule")]
mod scheduled;
pub(crate) mod streaming;

use self::answering::Arrived;

/// A handler with its arguments' types forgotten.
pub(crate) type Erased<C> = Box<dyn Fn(Incoming, &Arc<C>) -> Answering + Send + Sync>;

/// What answers the requests of a route, as the table holds it, or those no
/// route matches.
pub(crate) struct Answers<C> {
    pub(crate) handler: Erased<C>,
    /// The types whose values beside a request it reads, the admissions that
    /// are run for it among them.
    pub(crate) asks: Vec<TypeId>,
}

/// An application: its context `C`, the ports and the config its handlers
/// use, and its routes.
///
/// It is made with [`App::new`] and its builders, and a host hands it each
/// request with [`App::answer`]. The compiler checks what a handler takes of
/// the context: one that asks for a part the context does not hold does
/// not build. What it takes of the request that something else has to put
/// there, a session or a parameter of the path, is checked as the
/// application starts, by what each extractor says in its
/// [`Extract::wiring`](crate::Extract::wiring), and never while a request
/// is answered.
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
    pub(crate) router: Router<Answers<C>>,
    /// What answers each path no route matches, where it has one.
    pub(crate) fallback: Option<Answers<C>>,
    /// What it asks of each request before it looks for a route, where it
    /// asks anything.
    pub(crate) first: Option<First<C>>,
    pub(crate) pipeline: Pipeline,
    /// What holds each request before any route sees it.
    guards: Guards,
    /// What finds who sent each request before its handler runs.
    pub(crate) admissions: Admissions,
    /// What it asks of each request before its handler runs.
    pub(crate) middleware: Middleware,
    /// What each route added now shares: the groups it is added inside.
    pub(crate) scope: Scope,
    /// What its routes take that neither they nor their groups give, which
    /// its start asks of the admissions and the middleware it took.
    pub(crate) unwired: Vec<Unwired>,
    /// What it holds a route that changes something or holds a connection
    /// to, which its start asks.
    pub(crate) changes: Changes,
    /// The types whose values beside a request are read of a connection its
    /// host opens.
    connecting: Vec<TypeId>,
    /// The steps it runs as it starts. A future that can be sent need not
    /// be shared, so they are behind a lock, which the application's
    /// builders and its start reach through `&mut` alone, for the
    /// application to be shared across threads as a host serves it.
    steps: Mutex<Vec<Step>>,
    /// What the feature crates added to it.
    pub(crate) features: Features,
    /// Its jobs, in the order they were added.
    #[cfg(feature = "schedule")]
    jobs: Vec<Job<C>>,
    /// What it does once it has answered, in the order it was handed it.
    afters: Afters,
    /// The work its handlers leave, where it was handed a
    /// [`Later`](crate::Later).
    pub(crate) later: Option<Arc<Leftovers>>,
    /// Whether it holds a connection: a type alone, which a host's `serve`
    /// is held to.
    holding: PhantomData<fn() -> K>,
}

impl<C: Send + Sync + 'static> App<C> {
    /// The application of `context`, with no route and every stage of its
    /// pipeline on: a body of at most [`Limits::new`](crate::Limits::new)'s
    /// bound, each request's id read from `x-request-id` or counted out until
    /// a host gives it a source to draw from, and lines through a redactor of
    /// every rule that ships, written nowhere until it or its host names a
    /// sink.
    #[must_use]
    pub fn new(context: C) -> Self {
        Self {
            context: Arc::new(context),
            router: Router::new(),
            fallback: None,
            first: None,
            pipeline: Pipeline::new(),
            guards: Guards::default(),
            admissions: Admissions::default(),
            middleware: Middleware::default(),
            scope: Scope::default(),
            unwired: Vec::new(),
            changes: Changes::default(),
            connecting: Vec::new(),
            steps: Mutex::new(Vec::new()),
            features: Features::default(),
            #[cfg(feature = "schedule")]
            jobs: Vec::new(),
            afters: Afters::default(),
            later: None,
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
            fallback: self.fallback,
            first: self.first,
            pipeline: self.pipeline,
            guards: self.guards,
            admissions: self.admissions,
            middleware: self.middleware,
            scope: self.scope,
            unwired: self.unwired,
            changes: self.changes,
            connecting: self.connecting,
            steps: self.steps,
            features: self.features,
            #[cfg(feature = "schedule")]
            jobs: self.jobs,
            afters: self.afters,
            later: self.later,
            holding: PhantomData,
        }
    }

    /// The application, its start steps run, on a host that runs `runs` of
    /// it beside its requests: what a host awaits once, before it hands the
    /// application a request.
    ///
    /// Each route is asked first whether something gives it what its
    /// handler takes, each part a feature crate added whether its host runs
    /// it, and each route its contract describes whether the refusal of whom
    /// [`App::admitting_first`] turns away is named there, so an application
    /// that would leave any of it undone runs no step. The steps then run in the order they were added, and the first
    /// that fails stops the rest.
    ///
    /// # Errors
    ///
    /// [`StartError::Unwired`] where a route's handler takes what nothing
    /// gives it, [`StartError::Unrun`] where the application keeps work that
    /// `runs` does not name, [`StartError::Unnamed`] where its contract leaves
    /// a refusal out, [`StartError::Unlistened`] where it holds a connection
    /// and checks no `Origin`, and [`StartError::Failed`] where a step failed,
    /// its own error the source.
    pub fn start(mut self, runs: Runs) -> impl Future<Output = Result<Self, StartError>> + Send {
        let steps = self.steps.get_mut().unwrap_or_else(PoisonError::into_inner);
        let steps = std::mem::take(steps);
        async move {
            self.wired(&runs)?;
            self.run_by(&runs)?;
            self.told()?;
            if runs.is_packing() {
                self.pipeline.take_out(Stage::Compression);
            }
            self.pipeline.streams = runs.is_streaming();
            start::run(steps).await?;
            Ok(self)
        }
    }

    /// Whether `stage` of its pipeline is on.
    #[must_use]
    pub fn is_on(&self, stage: Stage) -> bool {
        self.pipeline.is_on(stage)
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

    /// Whether it does any work once it has answered, which its host is to
    /// ask for.
    pub(crate) fn has_afters(&self) -> bool {
        !self.afters.is_empty() || self.later.is_some()
    }

    /// The work it does now that it has answered, each [`After`](crate::After)'s beside
    /// the others, or `None` where none has any: what its host runs where it
    /// can do work that answers no one, `then` saying whether the host goes
    /// on once it is done.
    ///
    /// The work its handlers left through a [`Leave`](crate::Leave), each
    /// piece not yet started, is started among it, as
    /// [`leftover`](Self::leftover) starts it.
    #[must_use]
    pub fn afterwards(&self, then: Then) -> Option<Boxed<'static, ()>> {
        let works: Vec<Boxed<'static, ()>> = self
            .leftover()
            .into_iter()
            .chain(self.afters.work(then))
            .collect();
        match works.len() {
            0 | 1 => works.into_iter().next(),
            _ => Some(Box::pin(all(works))),
        }
    }

    /// The work its handlers left that no host started yet, started now, as
    /// many pieces beside each other as
    /// [`Later::most_running`](crate::Later::most_running) says and each cut
    /// at its deadline, or `None` where there is none.
    ///
    /// A piece that panics, where the process unwinds, ends alone: the
    /// application logs what it said, it lets go of its place, and is told
    /// [`Undone::Panicked`](crate::Undone::Panicked).
    ///
    /// [`afterwards`](Self::afterwards) starts it too. A host that asks for
    /// that work at a pace of its own, a native process each second, starts
    /// this as soon as [`left`](Self::left) says there is some, so that the
    /// work after an answer gathers as it did and the work a handler left
    /// does not wait.
    #[must_use]
    pub fn leftover(&self) -> Option<Boxed<'static, ()>> {
        let later = self.later.as_ref()?;
        later.started(&self.pipeline.logger(None, None))
    }

    /// Has `keep` take the job each piece of work its handlers left wakes, and
    /// awaits it before the piece counts as done: what a host that runs a woken
    /// job calls once, as it starts to serve. Where none does, each is not
    /// run, and is logged as [`unwoken`](Self::unwoken) says.
    pub fn waking_left(&self, keep: impl Fn(Wake) -> Boxed<'static, ()> + Send + Sync + 'static) {
        if let Some(later) = &self.later {
            later.waking(Arc::new(keep));
        }
    }

    /// Done once a handler left work that no host started yet: at once
    /// where some waits, and never where the application was handed no
    /// [`Later`](crate::Later).
    pub fn left(&self) -> Boxed<'static, ()> {
        match &self.later {
            Some(later) => later.left(),
            None => Box::pin(std::future::pending()),
        }
    }

    /// What a stop leaves undone of the work its handlers left: each piece
    /// not yet done, by its name, in the order it was left, and the work
    /// that tells each it is [`Undone::Stopped`](crate::Undone::Stopped).
    /// A host that stops calls it once it can wait for the work no longer,
    /// writes each name into its log, and runs the telling.
    ///
    /// A piece that had not started never starts, and one that runs is told
    /// as it runs, so whatever gives the work back, a delivery let go of for
    /// its sender to send again, is done before the host is gone. Each is
    /// named and told once. A host whose platform gives it no stop, one that
    /// ends its work by a time of its own, leaves the deadline to bound it.
    pub fn undone(&self) -> Unfinished {
        match &self.later {
            Some(later) => later.undone(),
            None => Unfinished::none(),
        }
    }

    /// A line of its host's own, `text` at `level`, through the redactor
    /// its lines pass through, for the host to write where it writes its
    /// own, as [`host_line`](crate::host_line) says.
    #[must_use]
    pub fn host_line(&self, level: Level, text: &str) -> Line {
        self.pipeline.logs.host_line(level, text)
    }

    /// Logs that `wake`, which an answer or a job left, is not done: what a
    /// host that waits for no instant calls in place of running its job. It is
    /// a warning among the application's own lines, as a job's run is.
    pub fn unwoken(&self, wake: &Wake) {
        wake::unwoken(&self.pipeline.logger(None, None), wake);
    }

    /// Whether it checks where a request was sent and from which page, as
    /// [`App::listening`] says.
    pub(crate) const fn listens(&self) -> bool {
        self.guards.listening.is_some()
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
    /// It passes through the pipeline: its id is read or drawn, and each watch
    /// is told it began. The guards the application declared hold it first: one
    /// sent elsewhere is refused, a body longer than the limit is refused
    /// `413`, a browser's preflight is answered, and the rate limits are asked.
    /// What [`App::admitting_first`] takes, where the application takes
    /// anything, is taken before anything is told of its route.
    /// The route its method and its path find answers it, once each admission
    /// its handler reads has put beside it what it found, as [`App::admitting`]
    /// says, and each [`App::before`] and each guard of its group let it past;
    /// a path no route matches is answered by the handler of [`App::fallback`],
    /// behind the same, or `404` where there is none, and one routed for other
    /// methods alone `405`, with an `Allow` that names them. The body is
    /// whatever the host read of it, whole. A refusal and a problem are
    /// answered as problem documents, the answer carries the request's id, its
    /// security headers and what its CORS says of it, the request and its
    /// answer are logged, and each watch is told how it was answered. The
    /// answer to a `HEAD` has no body.
    pub fn answer<B: Into<Vec<u8>>>(
        &self,
        request: Request<B>,
    ) -> impl Future<Output = Response> + Send + '_ {
        let routed = self.routed(request.method(), request.uri());
        let request = request.map(|body| Ok(Arrived::Whole(body.into())));
        self.answering(request, None, routed)
    }

    /// The answer to `request`, which opens a connection its host holds for
    /// whatever the application says, such as a room of a Durable Object's:
    /// answered as [`App::answer`] answers it, but where its route is found and
    /// each admission that is read has put beside it what it found, what
    /// [`App::connecting`] names among them, `admits` says whether it may open
    /// the connection, and a refusal of it is answered in the handler's place.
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
        let routed = self.routed(request.method(), request.uri());
        let request = request.map(|body| Ok(Arrived::Whole(body.into())));
        self.answering(request, Some(admits), routed)
    }

    /// The answer to `request`, whose head a host received and whose body
    /// it could not read whole, as `unread` says: the refusal
    /// [`Refusal::Late`] or [`Refusal::Broken`], answered as
    /// [`App::answer`] answers any refusal, and logged and told to each
    /// watch as one. The body is left out, whatever the host read of it,
    /// and no route, no [`App::before`] and no handler sees the request.
    ///
    /// The guards hold it first: one sent elsewhere is refused as that, and
    /// one whose `Content-Length` announces more than the application reads
    /// as too large. A browser's preflight is refused as any other request
    /// is. The rate limits are not asked, and nothing is taken from them, as
    /// for any request a guard refuses before them: no handler is reached,
    /// so no limit is got past, and a client that breaks off its bodies
    /// costs the limits' store nothing.
    pub fn answer_unread(
        &self,
        request: Request<()>,
        unread: Unread,
    ) -> impl Future<Output = Response> + Send + '_ {
        let routed = self.routed(request.method(), request.uri());
        self.answering(request.map(|()| Err(unread)), None, routed)
    }
}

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
