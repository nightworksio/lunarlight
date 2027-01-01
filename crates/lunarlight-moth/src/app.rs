//! An application: its context, its routes, and how it answers a request.

use std::any::TypeId;
use std::error::Error;
use std::fmt;
use std::future::Future;
use std::marker::PhantomData;
use std::sync::{Arc, Mutex, PoisonError};

use http::request::Parts;
use http::{Method, Request, StatusCode};
use lunarlight_clock::Clock;
use lunarlight_http::{Listening, PathTemplate};
use lunarlight_port::{Boxed, all};
#[cfg(feature = "problem")]
use lunarlight_problem::{Code, Explain};
use lunarlight_rand::Random;
use lunarlight_redact::Redactor;

use crate::admission::Admissions;
use crate::after::{After, Afters, Then};
use crate::answer::{Answer, Response};
use crate::before::Middleware;
use crate::carried::Carried;
use crate::cors::Cors;
use crate::first::First;
use crate::group::Scope;
use crate::guard::Guards;
use crate::handler::{Answering, Handler};
use crate::held::{Hold, Unheld};
use crate::hosted::{Features, Runs};
use crate::ids::{RequestId, RequestIds};
use crate::incoming::Incoming;
#[cfg(feature = "schedule")]
use crate::jobs::Job;
use crate::later::{Later, Leave, Leftovers, Unfinished};
#[cfg(feature = "limit")]
use crate::limit::RateLimits;
use crate::log::{Level, Line, Log, field};
#[cfg(feature = "limit")]
use crate::panics::caught_at_once;
use crate::panics::{Panic, caught};
use crate::pipeline::{Limits, Pipeline, Said, Stage};
use crate::reader::{Reader, Reading};
use crate::refusal::Refusal;
use crate::router::{RouteError, Router};
use crate::start::{self, StartError, Step};
use crate::taken::Taken;
use crate::unread::Unread;
use crate::wake::{self, Wake};
use crate::watch::Watch;
use crate::wiring::{Changes, Unwired, Wiring};

mod answering;
mod carrying;
mod handing;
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
    /// The work its handlers leave, where it was handed a [`Later`].
    pub(crate) later: Option<Arc<Leftovers>>,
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

    /// The application, drawing each new request id, and the nonce of each
    /// page that takes one, from `random`: the host's source of random
    /// bytes.
    #[must_use]
    pub fn random(mut self, random: impl Random + Send + 'static) -> Self {
        self.pipeline.ids.draw_from(Arc::new(random));
        self
    }

    /// The application, writing its lines to `sink`, and to each sink it
    /// was given before: its host's console and a collector, say. Each is
    /// handed the same line, in the order they were given.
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

    /// The application, timing what it logs by `clock`, its host's: when
    /// each line was written, and how long each request took to answer.
    #[must_use]
    pub fn clock(mut self, clock: impl Clock + Send + 'static) -> Self {
        self.pipeline.logs = Arc::new((*self.pipeline.logs).clone().timed(Arc::new(clock)));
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

    /// The application, doing `after`'s work once it has answered, beside
    /// the work it took before: what a watch kept, sent on, which no
    /// request waits for.
    #[must_use]
    pub fn after(mut self, after: impl After + Send + 'static) -> Self {
        self.afters.push(Box::new(after));
        self
    }

    /// Whether it does any work once it has answered, which its host is to
    /// ask for.
    pub(crate) fn has_afters(&self) -> bool {
        !self.afters.is_empty() || self.later.is_some()
    }

    /// The work it does now that it has answered, each [`After`]'s beside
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

    /// The application, keeping the work its handlers leave once their
    /// answers are written as `later` bounds it: how many pieces may be left
    /// and not yet done, and how long each may run.
    ///
    /// A handler takes a [`Leave`](crate::Leave) to hold a place and leave
    /// work in it, and its host starts the work among the work after its
    /// answers, as [`afterwards`](Self::afterwards) says; one that cannot
    /// work once an answer is written does not start the application.
    #[must_use]
    pub fn later(mut self, later: Later) -> Self {
        self.later = Some(Arc::new(Leftovers::new(later)));
        self
    }

    /// The application, doing the work left through `leave`, and through what
    /// its handlers take of it, held to the [`Later`] that was made with: what
    /// [`later`](Self::later) does, for an application part of whose work is
    /// left outside a request, by a job or a chat session.
    #[must_use]
    pub fn leaving(mut self, leave: &Leave) -> Self {
        self.later = Some(leave.leftovers());
        self
    }

    /// The work its handlers left that no host started yet, started now, as
    /// many pieces beside each other as [`Later::most_running`] says and each
    /// cut at its deadline, or `None` where there is none.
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
    /// [`Later`].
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

    /// The application, answering each refusal that `codes` names a code
    /// for as its own problem of that code, explained as the refusal
    /// explains itself, and logging the refusal and the problem each on a
    /// line of its own; a refusal it names none for is answered as a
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
    ///
    /// Its document says in `message` what each of its sentences does in no
    /// language, by ids such as `moth.explained.not_found.what`: a client
    /// tells it in its own language by them, and learns from them what the
    /// application is made with. An application that would not say so writes
    /// a form without them, by [`App::wire`].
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

    /// The application, answering each refusal that `write` answers as
    /// `write` answers it, in place of any it was given before: a page for
    /// a person, say, where a problem document is for a program.
    ///
    /// A refusal `write` answers `None` for is answered as [`App::codes`]
    /// and [`Stage::Problems`] say. `write` is asked whether or not that
    /// stage is on, of every refusal: the core's, a handler's and a feature
    /// crate's. It is handed the refusal, the head of the request it refuses,
    /// and who reads its answer where the application finds their language.
    ///
    /// The head is the request's as far as it came, so that a refusal may be
    /// worded by who asks. Beside it is what each admission that ran put there:
    /// those of [`admitting_first`](Self::admitting_first) for a path that no
    /// route answers or not by its method, and those of its route for a refusal
    /// of the route's handler. A guard and a rate limit refuse before either.
    /// What it holds of the client is the client's word, and its path and its
    /// headers may hold a secret, which an answer does not repeat.
    ///
    /// What it answers is sent as it is, its status with it, but for what a
    /// client needs whoever writes the refusal, which the pipeline puts in
    /// it: the `Allow` of a `405`, the `Retry-After` of a rate limit, a
    /// feature crate's headers, such as a challenge, each in place of one
    /// `write` named, the request's id, and what the application's CORS
    /// says. The answer to a `HEAD` has no body. The refusal's kind and its
    /// sentence are logged at the level of the refusal's own status, whatever
    /// `write` answers, so no fault of the application's is hidden by its
    /// page.
    ///
    /// What never reaches the application is not its to write: a request
    /// its host cannot hand it, which the host answers as an
    /// [`Unserved`](crate::Unserved).
    ///
    /// ```
    /// use std::task::Poll;
    ///
    /// use http::Response;
    /// use http::request::Parts;
    /// use lunarlight_moth::{App, Reader, Refusal};
    ///
    /// /// The page of an address that leads nowhere, for whoever reads pages.
    /// fn page(refusal: &Refusal, asked: &Parts, _: Option<&dyn Reader>) -> Option<Response<Vec<u8>>> {
    ///     let api = asked.uri.path().starts_with("/api/");
    ///     if api || !matches!(refusal, Refusal::NotFound) {
    ///         return None;
    ///     }
    ///     Response::builder()
    ///         .status(refusal.status())
    ///         .header("content-type", "text/html; charset=utf-8")
    ///         .body(b"<h1>There is no such page</h1>".to_vec())
    ///         .ok()
    /// }
    ///
    /// let app = App::new(()).refusals(page);
    ///
    /// let request = http::Request::get("/nowhere").body(Vec::<u8>::new())?;
    /// let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
    ///     return Err("a refusal is answered at once".into());
    /// };
    /// assert_eq!(response.status(), 404);
    /// assert_eq!(response.body(), b"<h1>There is no such page</h1>");
    /// assert!(response.headers().contains_key("x-request-id"));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn refusals(
        mut self,
        write: impl Fn(&Refusal, &Parts, Option<&dyn Reader>) -> Option<Response>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.pipeline.writer = Some(Box::new(write));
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

    /// Whether it checks where a request was sent and from which page, as
    /// [`App::listening`] says.
    pub(crate) const fn listens(&self) -> bool {
        self.guards.listening.is_some()
    }

    /// The application, letting a page of any site open the connections it
    /// holds where it says no [`App::listening`]: for a stream or a socket
    /// that carries nothing of whoever opens it, or that a client which is
    /// no browser opens with a token.
    ///
    /// An application that holds a connection, a route of `App::events`,
    /// `App::streamed` or `App::socket`, or one its host opens past the
    /// router, and says neither does not start, refused
    /// [`StartError::Unlistened`]: a browser opens a socket to any site a page
    /// asks it to, with that site's cookies, and asks no preflight. One whose
    /// connection reads a session still does not start, refused
    /// [`StartError::Unwired`]: the check of the `Origin` is the one that
    /// holds a page of another site from it.
    #[must_use]
    pub fn any_origin(mut self) -> Self {
        self.changes.any_origin = true;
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
        self.guards.limits = Some(Arc::new(limits));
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
    /// anything, is taken before its route is looked for.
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
        self.answering(request.map(|body| Ok(Arrived::Whole(body.into()))), None)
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
        self.answering(
            request.map(|body| Ok(Arrived::Whole(body.into()))),
            Some(admits),
        )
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
        self.answering(request.map(|()| Err(unread)), None)
    }

    /// The application, whose host asks what `wiring` says of each
    /// connection it opens: what [`App::admit`] finds of a request, and what
    /// the check of [`App::answer_admitting`] reads.
    ///
    /// A host that holds connections says it as it is handed what opens
    /// them. What the wiring keeps is its extractor's, and is not put beside
    /// a request.
    ///
    /// Such a connection is held as a route that holds one is: the
    /// application does not start where it checks no `Origin`, by
    /// [`App::listening`], unless [`App::any_origin`] says that a page of any
    /// may open it; and where what the wiring reads needs a check of a change,
    /// as a session does, only the `Origin`'s meets it.
    #[must_use]
    pub fn connecting(mut self, wiring: Wiring) -> Self {
        let wiring = wiring.holding();
        self.changes
            .route("a connection its host holds", false, &wiring);
        self.connecting.extend(wiring.asks());
        let Wiring { needs, .. } = wiring.settled();
        let route = "a connection its host holds";
        self.unwired.extend(Unwired::of(route, None, needs));
        self
    }

    /// What the guards the application declared make of `request`, which
    /// its host hands to something other than a route: a connection it
    /// holds by means of its own, which the application opens for it.
    ///
    /// It is held as [`App::answer`] holds every request, before any route
    /// would see it: one sent elsewhere or from a page of another site is
    /// refused, a browser's preflight is answered, and the rate limits are
    /// asked, so that a connection opened past the router is guarded as
    /// any request is, what [`App::admitting_first`] takes among it. Where it
    /// passes, each admission that
    /// [`App::connecting`] names, or middleware of the application's reads,
    /// puts beside it what it found, as [`App::admitting`] says, each
    /// [`App::before`] is asked of it, and may answer it, and its id is
    /// put beside it too, for [`App::refuse`]: so whatever holds
    /// the connection reads who opened it from its extensions, as a
    /// handler's extractors do. The answer is then the headers that
    /// whatever answers it carries, its id, its security headers and what
    /// its CORS says of it;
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
        let began = pipeline.logs.now();
        let id = pipeline.id(&request.headers);
        let carried = self.carrying(request);
        let reader = pipeline.reader(request);
        let logger = pipeline.logger(id.as_ref(), None);
        let method = request.method.clone();
        let path = request.uri.path().to_owned();
        let mut crossing = self.guards.crossing(request);
        let preflight = crossing
            .as_mut()
            .and_then(|crossing| crossing.preflight.take());
        let stopped = self.stopped(request, Ok(0), preflight);
        #[cfg(feature = "limit")]
        let asked = caught_at_once(|| self.guards.asked(request));
        async move {
            #[cfg(feature = "limit")]
            let stopped = match stopped {
                Some(answered) => Some(answered),
                None => self
                    .limited(asked, &logger, &carried)
                    .await
                    .map(Answer::answer),
            };
            let stopped = if stopped.is_some() {
                stopped
            } else {
                let passing = async {
                    let asked = match self.admitted_first(request, 0, &logger).await {
                        Ok(asked) => asked,
                        Err(answered) => return Some(answered),
                    };
                    self.admissions
                        .admit(&[self.connecting.as_slice()], asked, request)
                        .await;
                    self.middleware.before(request).await.err()
                };
                let refused = |panic: Panic| answering::panicked(&panic, &logger).answer();
                caught(passing)
                    .await
                    .unwrap_or_else(|panic| Some(refused(panic)))
            };
            if let Some(answered) = stopped {
                let said = Said {
                    method: &method,
                    path: &path,
                    route: None,
                    logger: &logger,
                    began,
                    reader,
                    head: Some(&*request),
                };
                let response = pipeline.finish(answered, &said);
                return Err(Self::sent(response, &method, crossing, &carried));
            }
            let mut headers = http::HeaderMap::new();
            pipeline.identify(&mut headers, id.as_ref());
            if let Some(crossing) = crossing {
                crossing.carry(&mut headers);
            }
            // Whatever answers it, it is sent nowhere else.
            carried.write(StatusCode::OK, &mut headers);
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
        let id = request.extensions.get::<RequestId>();
        let said = Said {
            method: &request.method,
            path: request.uri.path(),
            route: None,
            logger: &self.pipeline.logger(id, None),
            began: None,
            reader: Reading::of(request),
            head: Some(request),
        };
        let response = self.pipeline.finish(refusal.answer(), &said);
        let own = || self.carried(None);
        let carried = Carried::of(request).cloned().unwrap_or_else(own);
        let crossing = self.guards.crossing(request);
        Self::sent(response, &request.method, crossing, &carried)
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
