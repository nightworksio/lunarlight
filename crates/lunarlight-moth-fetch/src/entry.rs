//! What the JavaScript in front of the application hands its events to: a
//! request, a job run by its name, and what it reads of the application
//! before it serves it. This file compiles only for wasm32-unknown-unknown,
//! and is proved by the example module, which tests/node.mjs serves in Node
//! and tests/workerd.mjs inside workerd.

use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::time::SystemTime;

use js_sys::{Array, Object, Reflect};
use lunarlight_clock::{Clock as _, SystemClock};
use lunarlight_egress_fetch::FetchTimer;
use lunarlight_moth::{Hold, Log as _, StartError, Then, Wake, next_look, note_panics};
use lunarlight_moth_fetch_handler::{
    Answered, Answering, Build, Carried, Console, Erased, Gate, Given, Over, Ports, Unserved,
    Voice, answered, head_of, instant, millis, respond, span_millis, told, woke,
};
use wasm_bindgen::JsValue;
use web_sys::Request;

use crate::host::{Fetch, Host, Noted};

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
            // Each panic of the process is written through the
            // application's redactor once it started.
            let noted: Box<Noted> = Box::new(|line| Console.write(line));
            fetch
                .started(ports.packs(), Some(noted))
                .await
                .map_err(Unstarted::Failed)
        })
    }
}

thread_local! {
    /// The application this isolate or process serves, once it started.
    ///
    /// It is the one state of the process in Moth, and the runtime forces
    /// it: the JavaScript hands each event to a function the module exports,
    /// and nothing of one event to the next, so what is to outlive an event
    /// is kept by the module or built again for each. It is read by
    /// [`started`] alone, which hands the application on as a value; no other
    /// code finds it here. JavaScript runs on one thread, so a state of the
    /// thread is a state of the isolate or the process.
    static STARTED: Rc<Gate<Rc<Host>>> = Rc::new(Gate::new());
}

/// The application this isolate or process serves, built with `ports` and
/// started by the first event that finds none, as `Gate` says; `None` where
/// it could not be built or did not start, which the event that tried
/// logged.
///
/// A build's error is not written, but for a
/// [`Told`](lunarlight_moth_fetch_handler::Told), whose words are the
/// application's own: any other's may quote whatever a port answered. A
/// start's names its step and not its error, as Moth's own
/// explanation of a start withholds it.
async fn started(ports: &Ports, build: &dyn Starts) -> Option<Rc<Host>> {
    let gate = STARTED.with(Rc::clone);
    gate.started(|| async {
        // The application's own redactor takes this over once it started.
        note_panics(|line| Console.write(line));
        match build.starting(ports).await {
            Ok(host) => Some(Rc::new(host)),
            Err(Unstarted::Unbuilt(None)) => {
                VOICE.said(None, "the application could not be built");
                None
            }
            Err(Unstarted::Unbuilt(Some(why))) => {
                VOICE.said(
                    None,
                    format_args!("the application could not be built: {why}"),
                );
                None
            }
            Err(Unstarted::Failed(failed)) => {
                VOICE.said(
                    None,
                    format_args!("the application did not start: {failed}"),
                );
                None
            }
        }
    })
    .await
}

/// The application `build` makes, started with `ports`.
///
/// # Errors
///
/// An error saying it did not start.
async fn host_of<C, K, M, F>(build: F, ports: JsValue) -> Result<Rc<Host>, JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Ports, Fetch<C, K>, M>,
{
    let ports = Ports::new(ports);
    started(&ports, &Erased::<F, Fetch<C, K>, M>::new(build))
        .await
        .ok_or_else(|| VOICE.thrown(&Unserved::Unstarted))
}

/// A request: `request`, answered by the application that `build` makes
/// with `ports`. The work the application does once it has answered is
/// handed to the `waitUntil` of `given`, and a job its answer wakes to the
/// `wake` of `given`, as [`Given`] says.
///
/// # Errors
///
/// What the runtime threw as the response was made.
pub async fn fetch<C, K, M, F>(
    build: F,
    request: &Request,
    ports: JsValue,
    given: JsValue,
) -> Answered
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Ports, Fetch<C, K>, M>,
{
    let given = Given::new(given);
    let ports = Ports::new(ports);
    let Some(host) = started(&ports, &Erased::<F, Fetch<C, K>, M>::new(build)).await else {
        return unserved(None, &Unserved::Unstarted);
    };
    let app = host.app.as_ref();
    let head = match head_of(request, &host.trusted, given.client()) {
        Ok(head) => head,
        Err(unreceived) => return unserved(Some(app), &Unserved::Head(unreceived)),
    };
    let mut wake = None;
    let seen = |answer: &mut lunarlight_moth::Response| wake = Wake::taken(answer);
    let over = over(&ports);
    let carried = answered(&over, app, head, request, None, seen, |_| {}).await;
    let answer = match carried {
        Carried::Sent(answer) => answer,
        Carried::Socket { .. } => unserved(Some(app), &Unserved::Unheld),
    };
    afterwards(app, &given);
    if let Some(wake) = wake {
        woken(&host, &given, wake, over);
    }
    answer
}

/// Hands the work `app` does once it has answered to `given`'s `waitUntil`,
/// which keeps the runtime going until it is done.
fn afterwards(app: &dyn Answering, given: &Given) {
    if let Some(work) = app.afterwards(Then::Stops) {
        given.wait_until(work);
    }
}

/// Hands `wake` to `given`'s `wake`, or, where it has none, waits until its
/// instant within `given`'s `waitUntil` and fires the job then, and the work
/// after it, as `over` writes what the host says; and the same with the job
/// that one wakes in its turn, for as long as the runtime goes on.
fn woken(host: &Rc<Host>, given: &Given, wake: Wake, over: Over<FetchTimer, Ports>) {
    if given.woken(&wake) {
        return;
    }
    let host = Rc::clone(host);
    let after = given.clone();
    given.wait_until(Box::pin(send_wrapper::SendWrapper::new(async move {
        let app = host.app.as_ref();
        let mut next = Some(wake);
        while let Some(wake) = next {
            next = woke(&over, app, &wake).await;
            afterwards(app, &after);
            next = next.filter(|wake| !after.woken(wake));
        }
    })));
}

/// A job run: `job` of the application that `build` makes with `ports`, for
/// the instant `due` names in milliseconds since the epoch, or for now where
/// it names none; and then the work the application does once it has run,
/// handed to the `waitUntil` of `given`. A job it wakes is handed to the `wake`
/// of `given`, or run at its instant within its `waitUntil`, as one an answer
/// wakes is.
///
/// It is what a timer of the JavaScript's own calls at each instant a job is
/// due, as `setInterval` runs a job of a period and a Worker's `scheduled`
/// one of a cron trigger.
///
/// A job of a moment is a look: its moment is asked of the application, and
/// it runs for that moment where the moment has come by now, and not at all
/// otherwise, whatever `due` says.
///
/// # Errors
///
/// An error saying the application did not start, that `due` is no instant,
/// or that the job is none of the application's or failed, naming it; the
/// application logged what failed.
pub async fn run<C, K, M, F>(
    build: F,
    ports: JsValue,
    job: &str,
    due: JsValue,
    given: JsValue,
) -> Result<(), JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Ports, Fetch<C, K>, M>,
{
    let handed = Ports::new(ports.clone());
    let host = host_of(build, ports).await?;
    let due = at_or_now(&due)?;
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
    let given = Given::new(given);
    afterwards(app, &given);
    let wake = ran.map_err(|failed| VOICE.thrown(&failed))?;
    if let Some(wake) = wake {
        woken(&host, &given, wake, over(&handed));
    }
    Ok(())
}

/// The jobs of the application that `build` makes with `ports`: an array of
/// `{ name, every }`, `every` the milliseconds between two of its instants
/// where it fires every so many minutes, and `undefined` otherwise.
///
/// # Errors
///
/// An error saying the application did not start.
pub async fn jobs<C, K, M, F>(build: F, ports: JsValue) -> Result<JsValue, JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Ports, Fetch<C, K>, M>,
{
    let host = host_of(build, ports).await?;
    let jobs = host.app.jobs().into_iter().map(|job| {
        let every = job
            .every
            .map_or(JsValue::UNDEFINED, |every| span_millis(every).into());
        object(&[("name", job.name.into()), ("every", every)])
    });
    Ok(jobs.collect::<Array>().into())
}

/// The job of the application that `build` makes with `ports` that is due
/// first after `after`, milliseconds since the epoch, or after now where it
/// names none: `{ name, at }`, `at` in milliseconds since the epoch, or
/// `undefined` where none is due.
///
/// A job of a moment is due at the next look at it, as
/// [`next_look`] says, so a timer that waits for the next job looks at its
/// moment at least once a minute, and `run` fires it once its moment came.
///
/// # Errors
///
/// An error saying the application did not start, or that `after` is no
/// instant.
pub async fn next_due<C, K, M, F>(
    build: F,
    ports: JsValue,
    after: JsValue,
) -> Result<JsValue, JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Ports, Fetch<C, K>, M>,
{
    let host = host_of(build, ports).await?;
    let now = at_or_now(&JsValue::UNDEFINED)?;
    // A first look, which follows no run, fires a moment that came before
    // it at once.
    let ran = if after.is_undefined() {
        None
    } else {
        Some(at_or_now(&after)?)
    };
    let after = ran.unwrap_or(now);
    let app = host.app.as_ref();
    let mut due: Vec<_> = app.next_due(after).into_iter().collect();
    for name in app.moments() {
        let at = next_look(app.moment(&name).await, ran, now);
        due.push((name, at));
    }
    // The first of the soonest, so a job of a schedule comes before a job of
    // a moment due at the same instant, and each before those after it.
    let Some((name, at)) = due.into_iter().min_by_key(|(_, at)| *at) else {
        return Ok(JsValue::UNDEFINED);
    };
    Ok(object(&[("name", name.into()), ("at", millis(at).into())]))
}

/// The limits the application that `build` makes with `ports` is served
/// within: `{ body, connections, read, held }`, `body` the most bytes of a
/// body it reads, `undefined` where it reads any, `read` and `held` in
/// milliseconds, as [`HostLimits`](crate::HostLimits) says of each.
///
/// # Errors
///
/// An error saying the application did not start.
pub async fn limits<C, K, M, F>(build: F, ports: JsValue) -> Result<JsValue, JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Ports, Fetch<C, K>, M>,
{
    let host = host_of(build, ports).await?;
    let limits = host.limits();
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
