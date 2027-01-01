//! How an application is set up beside its routes: its limits, its lines, who
//! may ask it, and what it does as it starts and once it has answered.

use std::error::Error;
use std::future::Future;
use std::sync::{Arc, PoisonError};

use http::request::Parts;
use lunarlight_clock::Clock;
use lunarlight_http::{Listening, ShownHeaders};
use lunarlight_log::Log;
#[cfg(feature = "problem")]
use lunarlight_problem::{Code, Explain};
use lunarlight_rand::Random;
use lunarlight_redact::Redactor;

use super::App;
use crate::after::After;
#[cfg(feature = "problem")]
use crate::answer::Answer;
use crate::answer::Response;
use crate::cors::Cors;
use crate::held::Hold;
use crate::ids::RequestIds;
use crate::later::{Later, Leave, Leftovers};
#[cfg(feature = "limit")]
use crate::limit::RateLimits;
use crate::pipeline::{Limits, Stage};
use crate::reader::Reader;
use crate::refusal::Refusal;
use crate::start::Step;
use crate::watch::Watch;
use crate::wiring::{Unwired, Wiring};

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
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

    /// The application, with `stage` of its pipeline taken out.
    #[must_use]
    pub fn without(mut self, stage: Stage) -> Self {
        self.pipeline.take_out(stage);
        self
    }

    /// The application, reading as much of a request as `limits` say.
    #[must_use]
    pub fn limits(mut self, limits: Limits) -> Self {
        self.pipeline.limits = limits;
        self
    }

    /// The application, its requests printing the values of the headers of
    /// `shown`, and of no other: what the `lunarlight_http::Headers` a handler
    /// takes, and [`Incoming::received`](crate::Incoming::received), hold them
    /// by. It is [`ShownHeaders::STANDARD`] unless the application says so,
    /// and [`ShownHeaders`] says what no set of them shows.
    ///
    /// ```
    /// use lunarlight_http::{Headers, ShownHeaders};
    /// use lunarlight_moth::App;
    /// use lunarlight_testkit::answered;
    ///
    /// let shown = ShownHeaders::STANDARD.with("X-Served-By")?;
    /// let app = App::new(()).showing(shown);
    /// let app = app.get("/", |headers: Headers| async move { headers.to_string() })?;
    /// let request = http::Request::get("/").header("x-served-by", "edge-3");
    /// let answer = answered(app.answer(request.body(Vec::<u8>::new())?))?;
    /// assert_eq!(answer.body(), b"x-served-by: edge-3");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn showing(mut self, shown: ShownHeaders) -> Self {
        self.pipeline.shown = Arc::new(shown);
        self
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
        self.pipeline.writer = Some(Arc::new(write));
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

    /// The application, letting a page of any site open the connections it
    /// holds where it says no [`App::listening`]: for a stream or a socket
    /// that carries nothing of whoever opens it, or that a client which is
    /// no browser opens with a token.
    ///
    /// An application that holds a connection, a route of `App::events`,
    /// `App::streamed` or `App::socket`, or one its host opens past the
    /// router, and says neither does not start, refused
    /// [`StartError::Unlistened`](crate::StartError::Unlistened): a browser
    /// opens a socket to any site a page asks it to, with that site's cookies,
    /// and asks no preflight. One whose connection reads a session still does
    /// not start, refused [`StartError::Unwired`](crate::StartError::Unwired):
    /// the check of the `Origin` is the one that holds a page of another site
    /// from it.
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
}
