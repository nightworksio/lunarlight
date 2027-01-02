//! What the JavaScript in front of the application hands its events to: a
//! request, a job run by its name, and what it reads of the application
//! before it serves it. This file compiles only for wasm32-unknown-unknown,
//! and is proved by the example module, which tests/node.mjs serves in Node
//! and tests/workerd.mjs inside workerd.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::time::SystemTime;

use js_sys::{Array, Object, Promise, Reflect};
use lunarlight_apart::{apart, apart_in_object};
use lunarlight_clock::{Clock as _, SystemClock};
use lunarlight_egress_fetch::FetchTimer;
use lunarlight_log::{Line, Log as _};
use lunarlight_moth::{Hold, StartError, Then, Wake, next_look, note_panics};
use lunarlight_moth_fetch_handler::{
    Answered, Answering, Build, Carried, Console, Erased, Gate, Given, Over, Ports, Unserved,
    Voice, answered, head_of, instant, millis, respond, span_millis, told, woke,
};
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::future_to_promise;
use web_sys::Request;

use crate::host::{Fetch, Host};

/// Who speaks for this host.
const VOICE: Voice = Voice::of("lunarlight-moth-fetch");

/// What this host writes its answers with, of the ports handed in: the
/// runtime's `setTimeout`, and the pipe the ports make, the runtime's own
/// where they hand one in and Fetch's otherwise.
fn over(ports: &Ports) -> Over<FetchTimer, Ports> {
    Over {
        voice: VOICE,
        timer: FetchTimer,
        pipe: ports.clone(),
    }
}

/// What is thrown where an instant handed in is no time.
const UNTIMED: &str =
    "an instant was handed in that is no whole number of milliseconds since the epoch";

/// The instant `at` names in milliseconds since the epoch, or now where it
/// names none.
///
/// # Errors
///
/// What is thrown where `at` is no whole number of milliseconds since the
/// epoch; the clock tells no instant that is none.
fn at_or_now(at: &JsValue) -> Result<SystemTime, JsValue> {
    let at = match at.as_f64() {
        Some(at) => instant(at),
        None => SystemTime::try_from(SystemClock.now()).ok(),
    };
    at.ok_or_else(|| VOICE.thrown(&UNTIMED))
}

/// Why the application is not started.
enum Unstarted {
    /// The function `serve!` was handed answered an error, and why, where
    /// it is a [`Told`](lunarlight_moth_fetch_handler::Told).
    Unbuilt(Option<&'static str>),
    /// A start step failed.
    Failed(StartError),
}

/// What the host's line says of it.
impl fmt::Display for Unstarted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unbuilt(None) => f.write_str("the application could not be built"),
            Self::Unbuilt(Some(why)) => write!(f, "the application could not be built: {why}"),
            Self::Failed(failed) => write!(f, "the application did not start: {failed}"),
        }
    }
}

/// Writes `line` on the console: one function, so that a panic of a module that
/// serves several applications is written once.
fn console(line: &Line) {
    Console.write(line);
}

/// The promise of `work`, run by the event this is called in and by no other, a
/// call of a Durable Object where `object` says so.
fn promised(
    object: bool,
    work: impl Future<Output = Result<JsValue, JsValue>> + 'static,
) -> Promise {
    if object {
        future_to_promise(apart_in_object(work))
    } else {
        future_to_promise(apart(work))
    }
}

/// A start under way, its context's type forgotten.
type Starting<'a> = Pin<Box<dyn Future<Output = Result<Host, Unstarted>> + 'a>>;

/// What builds the application with the ports handed in and starts it, its
/// context's type forgotten.
trait Starts {
    /// The application built with `ports` and started.
    fn starting<'a>(&'a self, ports: &'a Ports) -> Starting<'a>;
}

/// A build of `Fetch<C, K>`, of the kind `M`, as [`Starts`].
impl<B, C, K, M> Starts for Erased<B, Fetch<C, K>, M>
where
    B: Build<Ports, Fetch<C, K>, M>,
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
{
    fn starting<'a>(&'a self, ports: &'a Ports) -> Starting<'a> {
        Box::pin(async move {
            let fetch = self
                .build()
                .build(ports)
                .await
                .map_err(|failed| Unstarted::Unbuilt(told(&failed)))?;
            fetch
                .started(ports.packs(), |app| app.note_panics(console))
                .await
                .map_err(Unstarted::Failed)
        })
    }
}

/// An application served with one set of ports: what the class `Moth` of
/// the module hands each of its calls to.
///
/// The JavaScript makes one for each set of ports and holds it, so which
/// application an event reaches is what it was handed to, and no state of
/// the process. A Durable Object with a database of its own is served by an
/// application of its own beside the one of its Worker.
///
/// A clone is one more holder of the same application, for a call that goes
/// on past the one that made it.
#[derive(Clone)]
pub struct Served {
    ports: Ports,
    build: Rc<dyn Starts>,
    gate: Rc<Gate<Rc<Host>>>,
}

impl Served {
    /// The application `build` makes with `ports`, not started yet.
    pub fn new<C, K, M, F>(ports: JsValue, build: F) -> Self
    where
        C: Send + Sync + 'static,
        K: Hold,
        M: 'static,
        F: Build<Ports, Fetch<C, K>, M>,
    {
        Self {
            ports: Ports::new(ports),
            build: Rc::new(Erased::<F, Fetch<C, K>, M>::new(build)),
            gate: Rc::new(Gate::new()),
        }
    }

    /// The application, built and started by the first event that finds it
    /// is not, as `Gate` says; `None` where it could not be built or did not
    /// start, which the event that tried logged.
    ///
    /// A build's error is not written, but for a
    /// [`Told`](lunarlight_moth_fetch_handler::Told), whose words are the
    /// application's own: any other's may quote whatever a port answered. A
    /// start's names its step and not its error, as Moth's own
    /// explanation of a start withholds it.
    async fn started(&self) -> Option<Rc<Host>> {
        self.gate
            .started(|| async {
                // The rules of each application that started take this over.
                note_panics(console);
                match self.build.starting(&self.ports).await {
                    Ok(host) => Some(Rc::new(host)),
                    Err(unstarted) => {
                        VOICE.said(None, unstarted);
                        None
                    }
                }
            })
            .await
    }

    /// The application, started.
    ///
    /// # Errors
    ///
    /// An error saying it did not start.
    async fn host(&self) -> Result<Rc<Host>, JsValue> {
        self.started()
            .await
            .ok_or_else(|| VOICE.thrown(&Unserved::Unstarted))
    }

    /// A request: `request`, answered by the application. The work it does
    /// once it has answered is handed to the `waitUntil` of `given`, and a
    /// job its answer wakes to the `wake` of `given`, as [`Given`] says. Work
    /// that goes on without its client is handed to that `waitUntil` before it
    /// begins.
    ///
    /// The promise is refused with what the runtime threw as the response was
    /// made.
    pub fn fetch(&self, request: Request, given: JsValue) -> Promise {
        let served = self.clone();
        let given = Given::new(given);
        let object = given.in_object();
        promised(object, async move {
            served.answer(&request, given).await.map(JsValue::from)
        })
    }

    async fn answer(&self, request: &Request, given: Given) -> Answered {
        let Some(host) = self.started().await else {
            return unserved(None, &Unserved::Unstarted);
        };
        let app = host.app.as_ref();
        let mut head = match head_of(request, &host.trusted, given.client()) {
            Ok(head) => head,
            Err(unreceived) => return unserved(Some(app), &Unserved::Head(unreceived)),
        };
        head.extensions.insert(given.lasting());
        let mut wake = None;
        let seen = |answer: &mut lunarlight_moth::Response| wake = Wake::taken(answer);
        let over = over(&self.ports);
        let carried = answered(&over, app, head, request, None, seen, |_| {}).await;
        let answer = match carried {
            Carried::Sent(answer) => answer,
            Carried::Socket { .. } => unserved(Some(app), &Unserved::Unheld),
        };
        let after = After {
            host: Rc::clone(&host),
            given,
            over,
        };
        after.worked();
        if let Some(wake) = wake {
            after.wakes(wake);
        }
        answer
    }

    /// A job run: `job` of the application, for the instant `due` names in
    /// milliseconds since the epoch, or for now where it names none; and then
    /// the work the application does once it has run, handed to the
    /// `waitUntil` of `given`. A job it wakes is handed to the `wake` of
    /// `given`, or run at its instant within its `waitUntil`, as one an answer
    /// wakes is.
    ///
    /// It is what a timer of the JavaScript's own calls at each instant a job
    /// is due, as `setInterval` runs a job of a period and a Worker's
    /// `scheduled` one of a cron trigger.
    ///
    /// A job of a moment is a look: its moment is asked of the application,
    /// and it runs for that moment where the moment has come by now, and not
    /// at all otherwise, whatever `due` says.
    ///
    /// The promise is refused where the application did not start, `due` is no
    /// instant, or the job is none of the application's or failed, naming it;
    /// the application logged what failed.
    pub fn run(&self, job: String, due: JsValue, given: JsValue) -> Promise {
        let served = self.clone();
        let given = Given::new(given);
        let object = given.in_object();
        promised(object, async move {
            served.ran(&job, &due, given).await?;
            Ok(JsValue::UNDEFINED)
        })
    }

    async fn ran(&self, job: &str, due: &JsValue, given: Given) -> Result<(), JsValue> {
        let host = self.host().await?;
        let due = at_or_now(due)?;
        let app = host.app.as_ref();
        let ran = if app.moments().iter().any(|moment| moment == job) {
            let now = at_or_now(&JsValue::UNDEFINED)?;
            match app.moment(job).await.filter(|moment| *moment <= now) {
                Some(moment) => app.fire(job, moment).await,
                None => Ok(None),
            }
        } else {
            app.fire(job, due).await
        };
        let after = After {
            host: Rc::clone(&host),
            given,
            over: over(&self.ports),
        };
        after.worked();
        let wake = ran.map_err(|failed| VOICE.thrown(&failed))?;
        if let Some(wake) = wake {
            after.wakes(wake);
        }
        Ok(())
    }

    /// The jobs of the application: an array of `{ name, every }`, `every` the
    /// milliseconds between two of its instants where it fires every so many
    /// minutes, and `undefined` otherwise.
    ///
    /// The promise is refused where the application did not start.
    pub fn jobs(&self) -> Promise {
        let served = self.clone();
        promised(false, async move {
            let host = served.host().await?;
            let jobs = host.app.jobs().into_iter().map(|job| {
                let every = job
                    .every
                    .map_or(JsValue::UNDEFINED, |every| span_millis(every).into());
                object(&[("name", job.name.into()), ("every", every)])
            });
            Ok(jobs.collect::<Array>().into())
        })
    }

    /// The job of the application that is due first after `after`,
    /// milliseconds since the epoch, or after now where it names none:
    /// `{ name, at }`, `at` in milliseconds since the epoch, or `undefined`
    /// where none is due.
    ///
    /// A job of a moment is due at the next look at it, as [`next_look`] says,
    /// so a timer that waits for the next job looks at its moment at least
    /// once a minute, and `run` fires it once its moment came.
    ///
    /// The promise is refused where the application did not start, or `after`
    /// is no instant.
    pub fn next(&self, after: JsValue) -> Promise {
        let served = self.clone();
        promised(false, async move { served.next_due(&after).await })
    }

    async fn next_due(&self, after: &JsValue) -> Result<JsValue, JsValue> {
        let host = self.host().await?;
        let now = at_or_now(&JsValue::UNDEFINED)?;
        // A first look, which follows no run, fires a moment that came before
        // it at once.
        let ran = if after.is_undefined() {
            None
        } else {
            Some(at_or_now(after)?)
        };
        let after = ran.unwrap_or(now);
        let app = host.app.as_ref();
        let mut due: Vec<_> = app.next_due(after).into_iter().collect();
        for name in app.moments() {
            let at = next_look(app.moment(&name).await, ran, now);
            due.push((name, at));
        }
        // The first of the soonest, so a job of a schedule comes before a job
        // of a moment due at the same instant, and each before those after it.
        let Some((name, at)) = due.into_iter().min_by_key(|(_, at)| *at) else {
            return Ok(JsValue::UNDEFINED);
        };
        Ok(object(&[("name", name.into()), ("at", millis(at).into())]))
    }

    /// The limits the application is served within:
    /// `{ body, connections, read, held }`, `body` the most bytes of a body it
    /// reads, `undefined` where it reads any, `read` and `held` in
    /// milliseconds, as [`HostLimits`](crate::HostLimits) says of each.
    ///
    /// The promise is refused where the application did not start.
    pub fn limits(&self) -> Promise {
        let served = self.clone();
        promised(false, async move {
            let limits = served.host().await?.limits();
            let body = limits.body.map_or(JsValue::UNDEFINED, |body| {
                let body = u32::try_from(body).unwrap_or(u32::MAX);
                JsValue::from(body)
            });
            Ok(object(&[
                ("body", body),
                ("connections", limits.connections.into()),
                ("read", span_millis(limits.read).into()),
                ("held", span_millis(limits.held).into()),
            ]))
        })
    }
}

/// What goes on after an event of the application: the work it does once it
/// has answered or a job has run, and the jobs that are woken, each as `given`
/// says.
#[derive(Clone)]
struct After {
    host: Rc<Host>,
    given: Given,
    over: Over<FetchTimer, Ports>,
}

impl After {
    /// Hands the work the application does once it has answered to `given`'s
    /// `waitUntil`, which keeps the runtime going until it is done, and has each
    /// job the work its handlers left wakes run.
    fn worked(&self) {
        let Some(work) = self.host.app.afterwards(Then::Stops) else {
            return;
        };
        let after = self.clone();
        self.given
            .wait_until(Box::pin(send_wrapper::SendWrapper::new(async move {
                work.await;
                for wake in after.host.woken() {
                    after.wakes(wake);
                }
            })));
    }

    /// Hands `wake` to `given`'s `wake`, or, where it has none, waits until its
    /// instant within `given`'s `waitUntil` and fires the job then, and the work
    /// after it, as `over` writes what the host says; and the same with the job
    /// that one wakes in its turn, for as long as the runtime goes on.
    fn wakes(&self, wake: Wake) {
        if self.given.woken(&wake) {
            return;
        }
        let after = self.clone();
        self.given
            .wait_until(Box::pin(send_wrapper::SendWrapper::new(async move {
                let mut next = Some(wake);
                while let Some(wake) = next {
                    next = woke(&after.over, after.host.app.as_ref(), &wake).await;
                    after.worked();
                    next = next.filter(|wake| !after.given.woken(wake));
                }
            })));
    }
}

/// An object of `members`.
fn object(members: &[(&str, JsValue)]) -> JsValue {
    let made = Object::new();
    for (name, value) in members {
        // An object made here takes every member it is given.
        let _set = Reflect::set(&made, &(*name).into(), value);
    }
    made.into()
}

/// The host's own answer, `unserved` says why, with a line on the console
/// through `app`'s redactor, where the host holds an application.
fn unserved(app: Option<&dyn Answering>, unserved: &Unserved) -> Answered {
    VOICE.said(app, unserved);
    respond(&unserved.sent())
}
