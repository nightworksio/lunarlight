//! What an application is served with on a Worker, and the one that each
//! isolate starts and keeps.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use http::request::Parts;
use lunarlight_clock::{Clock, SystemClock};
use lunarlight_log::{Line, Log as _};
use lunarlight_moth::{App, Hold, JobError, StartError, Unheld, Wake, note_panics};
use lunarlight_moth_fetch_handler::{Build, Console, Erased, Gate, told};
use lunarlight_moth_queue::AppQueues as _;
use lunarlight_queue::{Backlog, Once};
use lunarlight_rand::SystemRandom;
use lunarlight_store::{Current, Kv};

use crate::pure::application::{Application, runs};
use crate::pure::jobs::{Crons, MINUTE};
use crate::pure::polling::Polling;
use crate::pure::settle::Marked;
use crate::wasm::connections::Connections;
use crate::wasm::console::said;
use crate::wasm::env::Env;
use crate::wasm::objects::{Alarm, Answers, Calls};

/// Writes `line` on the console: one function, so that a panic of an isolate that
/// serves several applications is written once.
fn console(line: &Line) {
    Console.write(line);
}

/// An application as a Worker serves it: the application, and what the
/// Worker does beside it with its cron trigger, its queues and its Durable
/// Object.
///
/// The function a Worker's crate hands `serve!` builds one, with the
/// Worker's `Env`, at once or once it has asked what it needs.
pub struct Worker<C, K: Hold = Unheld> {
    app: App<C, K>,
    every: Duration,
    crons: Crons,
    once: Option<Box<dyn Marked>>,
    dead_letters: Option<String>,
    polled: Option<Polling>,
    forward: Option<Forward>,
    connections: Option<Box<dyn Connections>>,
    calls: Option<Box<dyn Answers>>,
    alarm: Option<Box<dyn Alarm>>,
}

impl<C, K: Hold> fmt::Debug for Worker<C, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Worker")
            .field("every", &self.every)
            .field("dead_letters", &self.dead_letters)
            .finish_non_exhaustive()
    }
}

impl<C: Send + Sync + 'static, K: Hold> Worker<C, K> {
    /// `app`, served with each request's id drawn from the runtime's random
    /// bytes, its log timed by the runtime's clock, its jobs fired by a cron
    /// trigger of every minute, its messages set aside retried for want of a
    /// dead-letter queue, and no Durable Object.
    #[must_use]
    pub fn new(app: App<C, K>) -> Self {
        Self {
            app: app.random(SystemRandom).clock(SystemClock),
            every: MINUTE,
            crons: Crons::default(),
            once: None,
            dead_letters: None,
            polled: None,
            forward: None,
            connections: None,
            calls: None,
            alarm: None,
        }
    }

    /// The same, its cron trigger firing every `every`: each firing runs
    /// the jobs that fell due since the one before it.
    ///
    /// It is the one trigger of every job that [`cron`](Self::cron) names no
    /// other for: with two such, both would run what fell due.
    #[must_use]
    pub const fn every(mut self, every: Duration) -> Self {
        self.every = every;
        self
    }

    /// The same, `job` fired by the cron trigger written `cron` alone, for the
    /// instant that trigger fires at: for a Worker whose cron expressions are
    /// the choice of whoever deploys it, read from its settings.
    ///
    /// The schedule the application gave the job is then of no effect here.
    /// Several jobs may name one trigger, and run in the order they were
    /// named. `cron` is what the deployment writes under `triggers.crons`,
    /// character for character, as the runtime says which fired by that text.
    ///
    /// ```ignore
    /// // triggers.crons = ["* * * * *", "0 3 * * *"]
    /// Worker::new(app).cron(settings.nightly, "tidy")?
    /// ```
    ///
    /// # Errors
    ///
    /// [`JobError::Unknown`] where the application has no job of the name,
    /// and [`JobError::Repeated`] where a trigger of its own fires it already.
    pub fn cron(mut self, cron: impl Into<String>, job: &str) -> Result<Self, JobError> {
        let jobs = self.app.jobs().map(|(name, _)| name);
        self.crons = self.crons.firing(cron.into(), job, jobs)?;
        Ok(self)
    }

    /// The same, each message of its queues done once by the marks `once`
    /// keeps, as Workers Queues may deliver a message twice.
    #[must_use]
    pub fn once<S, T>(mut self, once: Once<S, T>) -> Self
    where
        S: Kv + Current + Send + 'static,
        T: Clock + Send + 'static,
    {
        self.once = Some(Box::new(once));
        self
    }

    /// The same, a message set aside sent as a letter to the queue whose
    /// producer binding is `binding`, and acknowledged once it was.
    #[must_use]
    pub fn dead_letters(mut self, binding: impl Into<String>) -> Self {
        self.dead_letters = Some(binding.into());
        self
    }

    /// The same, `queue` polled at each firing of the cron trigger once the
    /// jobs ran, again while a queue gave a whole batch, `rounds` times at
    /// most: for a Worker with no Workers Queues, whose application keeps its
    /// queues itself, in a table of D1 as `lunarlight_queue`'s `SqlQueue` or
    /// in a key-value store as its `KvQueue`. The application's context holds
    /// a clone it sends with.
    ///
    /// A message so waits for the next firing, a minute at most where the
    /// trigger fires each minute.
    ///
    /// One kept in the isolate's memory is refused as the application starts:
    /// each event may reach another isolate, and the messages one holds are
    /// lost with it.
    #[must_use]
    pub fn polling<B: Backlog + Send + 'static>(mut self, queue: Arc<B>, rounds: u32) -> Self {
        self.app = self.app.over_lasting(&*queue);
        self.polled = Some(Polling { queue, rounds });
        self
    }

    /// The same, each request `by` names an object for sent on to that
    /// object of the Durable Object namespace bound as `binding`, whose
    /// class is `Held`: a request whose connection the object holds.
    ///
    /// The object is named by what `by` answers, as one room's sockets are
    /// all held by the object of its name.
    #[must_use]
    pub fn forward(
        mut self,
        binding: impl Into<String>,
        by: impl Fn(&Parts) -> Option<String> + 'static,
    ) -> Self {
        self.forward = Some(Forward {
            binding: binding.into(),
            by: Box::new(by),
        });
        self
    }

    /// The same, the requests the Durable Object is sent opened as
    /// `connections` say.
    #[must_use]
    pub fn connections(mut self, connections: impl Connections) -> Self {
        self.app = self.app.connecting(connections.wiring());
        self.connections = Some(Box::new(connections));
        self
    }

    /// The same, a call a Worker makes to an object of its class `Held`
    /// answered as `calls` say. [`Env::calls`] is the other end.
    #[must_use]
    pub fn calls(mut self, calls: impl Calls) -> Self {
        self.calls = Some(Box::new(calls));
        self
    }

    /// The same, `alarm` the work of the alarm an object of its class `Held`
    /// set with `Object::wake_at`.
    #[must_use]
    pub fn alarm(mut self, alarm: impl Alarm) -> Self {
        self.alarm = Some(Box::new(alarm));
        self
    }

    /// The same, started: its start steps run.
    async fn start(self) -> Result<Host, StartError> {
        let app = self.app.start(runs()).await?;
        app.note_panics(console);
        let left = Arc::new(Mutex::new(Vec::new()));
        let keeps = Arc::clone(&left);
        app.waking_left(move |wake| {
            let mut keeps = keeps.lock().unwrap_or_else(PoisonError::into_inner);
            keeps.push(wake);
            Box::pin(std::future::ready(()))
        });
        Ok(Host {
            app: Box::new(app),
            left,
            every: self.every,
            crons: self.crons,
            once: self.once,
            dead_letters: self.dead_letters,
            polled: self.polled,
            forward: self.forward,
            connections: self.connections,
            calls: self.calls,
            alarm: self.alarm,
        })
    }
}

/// What names the object a request is sent on to, where it is sent on.
pub(crate) type Naming = dyn Fn(&Parts) -> Option<String>;

/// Which requests are sent on to a Durable Object, and the namespace of
/// the objects.
pub(crate) struct Forward {
    /// The binding of the namespace.
    pub(crate) binding: String,
    /// The object a request is sent on to, where it is sent on.
    pub(crate) by: Box<Naming>,
}

/// A started application, and what the Worker does beside it.
pub(crate) struct Host {
    pub(crate) app: Box<dyn Application>,
    /// The jobs the work its handlers left wakes, which no event took yet.
    pub(crate) left: Arc<Mutex<Vec<Wake>>>,
    pub(crate) every: Duration,
    pub(crate) crons: Crons,
    pub(crate) once: Option<Box<dyn Marked>>,
    pub(crate) dead_letters: Option<String>,
    pub(crate) polled: Option<Polling>,
    pub(crate) forward: Option<Forward>,
    pub(crate) connections: Option<Box<dyn Connections>>,
    pub(crate) calls: Option<Box<dyn Answers>>,
    pub(crate) alarm: Option<Box<dyn Alarm>>,
}

/// Why the application an isolate serves is not started.
pub(crate) enum Unstarted {
    /// The function `serve!` was handed answered an error, and why, where
    /// it is a [`Told`](lunarlight_moth_fetch_handler::Told).
    Unbuilt(Option<&'static str>),
    /// A start step failed.
    Failed(StartError),
}

/// A start under way, its context's type forgotten.
type Starting<'a> = Pin<Box<dyn Future<Output = Result<Host, Unstarted>> + 'a>>;

/// What builds the application with a Worker's `Env` and starts it, its
/// context's type forgotten.
pub(crate) trait Starts {
    /// The application built with `env` and started.
    fn starting<'a>(&'a self, env: &'a Env) -> Starting<'a>;
}

/// A build of `Worker<C, K>`, of the kind `M`, as [`Starts`].
impl<B, C, K, M> Starts for Erased<B, Worker<C, K>, M>
where
    B: Build<Env, Worker<C, K>, M>,
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
{
    fn starting<'a>(&'a self, env: &'a Env) -> Starting<'a> {
        Box::pin(async move {
            let worker = self
                .build()
                .build(env)
                .await
                .map_err(|failed| Unstarted::Unbuilt(told(&failed)))?;
            worker.start().await.map_err(Unstarted::Failed)
        })
    }
}

thread_local! {
    /// The application this isolate serves, once it started.
    ///
    /// It is the one state of the process in Moth, and the platform forces
    /// it: the runtime hands each event to a function the module exports,
    /// and nothing of one event to the next, so what is to outlive an event
    /// is kept by the module or built again for each. It is read by
    /// [`started`] alone, which hands the application on as a value; no
    /// other code finds it here. An isolate is one thread, so a state of the
    /// thread is a state of the isolate, and two isolates share none.
    static STARTED: Rc<Gate<Rc<Host>>> = Rc::new(Gate::new());
}

/// The application this isolate serves, built with `env` and started by
/// the first event that finds none, as `Gate` says; `None` where it could
/// not be built or did not start, which the event that tried logged.
///
/// A build's error is not written, but for a
/// [`Told`](lunarlight_moth_fetch_handler::Told), whose words are the
/// application's own: any other's may quote whatever a binding answered.
/// A start's names its step and not its error, as Moth's own
/// explanation of a start withholds it.
pub(crate) async fn started(env: &Env, build: &dyn Starts) -> Option<Rc<Host>> {
    let gate = STARTED.with(Rc::clone);
    gate.started(|| async {
        // The rules of each application that started take this over.
        note_panics(console);
        match build.starting(env).await {
            Ok(host) => Some(Rc::new(host)),
            Err(Unstarted::Unbuilt(None)) => {
                said(None, "the application could not be built");
                None
            }
            Err(Unstarted::Unbuilt(Some(why))) => {
                said(
                    None,
                    format_args!("the application could not be built: {why}"),
                );
                None
            }
            Err(Unstarted::Failed(failed)) => {
                said(
                    None,
                    format_args!("the application did not start: {failed}"),
                );
                None
            }
        }
    })
    .await
}
