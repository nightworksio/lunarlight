//! What the runtime's events are handed to: a request, a cron trigger's
//! firing, a batch of messages, a run of a workflow's instance, and the
//! calls of the Durable Object. This
//! file compiles only for a Worker, and is proved by the example Worker,
//! which tests/workerd.mjs serves in workerd.

use std::rc::Rc;
use std::sync::PoisonError;

use http::header::{CONNECTION, SEC_WEBSOCKET_ACCEPT, UPGRADE};
use http::request::Parts;
use js_sys::{ArrayBuffer, BigInt, JSON, Object as Dictionary, Promise, Reflect};
use lunarlight_http::{isomorphic, isomorphic_bytes};
use lunarlight_log::{Level, Log as _};
use lunarlight_moth::handover::Unreceived;
use lunarlight_moth::{Accepted, Events, Hold, Lasting, Response as Answer, Then, Wake};
use lunarlight_moth_fetch_handler::{
    Admits, Answered, Build, Carried, Console, Erased, Over, apart, apart_in_object, fetched,
    instant, respond, woke,
};
use lunarlight_queue::Polled;
use lunarlight_rand::SystemRandom;
use lunarlight_secret::SecretText;
use lunarlight_store_js::{member, message as thrown_message};
use lunarlight_withheld::Quoted;
use lunarlight_workflow::{InstanceId, WorkflowName};
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, future_to_promise, spawn_local};
use worker::web_sys::{Headers, Request, Response, ResponseInit, TransformStream, WebSocket};
use worker::worker_sys::ext::ResponseInitExt;
use worker::worker_sys::{
    Context, DurableObjectNamespace, DurableObjectState, FixedLengthStream, Message, MessageBatch,
    Queue, ScheduledEvent, WebSocketPair,
};

use crate::alarm::{Then as After, Woken, decided};
use crate::application::Application;
use crate::called::refused;
use crate::connections::{Object, Opened, Said};
use crate::console::{VOICE, said, thrown};
use crate::env::Env;
use crate::host::{Host, Starts, Worker, started};
use crate::incoming::{trusted, upgrades};
use crate::jobs::{Firing, fire};
use crate::sender::sent;
use crate::settle::{Consuming, First, Settled, letters, thrown_by};
use crate::timer::WorkersTimer;
use crate::unserved::Unserved;
use crate::workflows::Platform;

/// The Worker's `fetch`: `request`, answered by the application that
/// `build` makes, or sent on to the Durable Object that holds its
/// connection. The work the application does once it has answered is
/// handed to `ctx`, the event's, which keeps the isolate running until it
/// is done, and so is a job its answer woke, which runs at its instant.
///
/// # Errors
///
/// What the runtime threw as the response was made.
pub async fn fetch<C, K, M, F>(build: F, request: &Request, env: JsValue, ctx: &Context) -> Answered
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Env, Worker<C, K>, M>,
{
    let request = again(request);
    let ctx = again(ctx);
    apart(async move { fetch_apart::<C, K, M, F>(build, &request, env, &ctx).await }).await
}

/// What [`fetch`] answers, in the turn of its own event.
async fn fetch_apart<C, K, M, F>(
    build: F,
    request: &Request,
    env: JsValue,
    ctx: &Context,
) -> Answered
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Env, Worker<C, K>, M>,
{
    let env = Env::new(env);
    let Some(host) = started(&env, &Erased::<F, Worker<C, K>, M>::new(build)).await else {
        return unserved(None, &Unserved::Unstarted);
    };
    let mut head = match head_of(request) {
        Ok(head) => head,
        Err(unreceived) => {
            return unserved(Some(host.app.as_ref()), &Unserved::Head(unreceived));
        }
    };
    if let Some(forward) = &host.forward
        && let Some(object) = (forward.by)(&head)
    {
        let app = host.app.as_ref();
        return forwarded(app, &env, &forward.binding, &object, request).await;
    }
    let kept = Kept::by(ctx);
    head.extensions.insert(kept.lasting());
    let mut wake = None;
    let seen = |answer: &mut Answer| wake = Wake::taken(answer);
    let answer = answered(host.app.as_ref(), head, request, None, seen, |_| {}).await;
    afterwards(&host, &kept);
    if let Some(wake) = wake {
        woken(&host, wake, &kept);
    }
    answer
}

/// The same value of the runtime's, held by one more, for work that goes on past
/// what it was lent for.
fn again<V: JsCast>(value: &V) -> V {
    let value: &JsValue = value.as_ref();
    value.clone().unchecked_into()
}

/// What keeps the isolate going for work no request waits for.
enum Kept {
    /// An event, whose `waitUntil` it is handed to.
    Event(Context),
    /// A Durable Object, which runs until the work it began is done.
    Object,
}

impl Kept {
    /// That of the event of `ctx`.
    fn by(ctx: &Context) -> Self {
        Self::Event(again(ctx))
    }

    /// The same one again.
    fn again(&self) -> Self {
        match self {
            Self::Event(ctx) => Self::by(ctx),
            Self::Object => Self::Object,
        }
    }

    /// What a request is handed over with, so that work that goes on without its
    /// client is waited for from before it begins: the platform cuts a request whose
    /// client hung up, unless something of it is waited for.
    fn lasting(&self) -> Lasting {
        // The isolate has one thread, which it is never sent from.
        let kept = SendWrapper::new(self.again());
        Lasting::new(move |work| kept.until(work))
    }

    /// Runs `work`, and has it waited for.
    fn until(&self, work: impl Future<Output = ()> + 'static) {
        match self {
            Self::Event(ctx) => {
                let promise = future_to_promise(apart(async move {
                    work.await;
                    Ok(JsValue::UNDEFINED)
                }));
                // The work runs from the moment the promise is made; a runtime
                // that refuses to wait for it lets it run unwaited for, and an
                // isolate evicted before it is done cuts it with no word.
                ctx.wait_until(&promise).ok();
            }
            Self::Object => spawn_local(apart_in_object(work)),
        }
    }
}

/// Runs the job an answer, a job or left work woke at its instant, and then the
/// work the application does once it has run, and so the job that one wakes in
/// its turn, for as long as `kept` keeps the isolate going. A runtime keeps
/// an isolate for a bounded time after its answer, so a job whose
/// instant is further off is cut with no word; one that must run then is
/// left to a Durable Object's alarm, which the handler sets itself.
fn woken(host: &Rc<Host>, wake: Wake, kept: &Kept) {
    let host = Rc::clone(host);
    let again = kept.again();
    kept.until(async move {
        let mut next = Some(wake);
        while let Some(wake) = next {
            next = woke(&OVER, host.app.as_ref(), &wake).await;
            worked(&host, &again).await;
        }
    });
}

/// Does the work the application of `host` does once it has answered, or a job
/// has run, all that is held of it, and has each job the work its handlers left
/// wakes run at its instant, as `kept` keeps the isolate going.
async fn worked(host: &Rc<Host>, kept: &Kept) {
    if let Some(work) = host.app.afterwards(Then::Stops) {
        work.await;
    }
    let left = std::mem::take(&mut *host.left.lock().unwrap_or_else(PoisonError::into_inner));
    for wake in left {
        woken(host, wake, kept);
    }
}

/// The Worker's `scheduled`: the jobs of the application that `build`
/// makes that name the trigger that fired, or else those that fell due since
/// it last did, a poll of the queue the
/// Worker keeps itself, where it has one, and then the work the
/// application does once they have run, handed to `ctx`. Each job they wake
/// runs at its instant within `ctx`'s `waitUntil`, as one an answer wakes does.
///
/// # Errors
///
/// An error naming the jobs that failed, so that the platform counts the
/// firing as failed, or saying that the queue could not be polled, or that
/// the application did not start.
pub async fn scheduled<C, K, M, F>(
    build: F,
    event: &ScheduledEvent,
    env: JsValue,
    ctx: &Context,
) -> Result<(), JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Env, Worker<C, K>, M>,
{
    let event = again(event);
    let ctx = again(ctx);
    apart(async move { scheduled_apart::<C, K, M, F>(build, &event, env, &ctx).await }).await
}

/// What [`scheduled`] answers, in the turn of its own event.
async fn scheduled_apart<C, K, M, F>(
    build: F,
    event: &ScheduledEvent,
    env: JsValue,
    ctx: &Context,
) -> Result<(), JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Env, Worker<C, K>, M>,
{
    let env = Env::new(env);
    let host = started(&env, &Erased::<F, Worker<C, K>, M>::new(build))
        .await
        .ok_or_else(|| thrown(&Unserved::Unstarted))?;
    let cron = event.cron()?;
    let firing = Firing {
        cron: &cron,
        milliseconds: event.scheduled_time()?,
    };
    let mut wakes = Vec::new();
    let app = host.app.as_ref();
    let fired = fire(app, firing, &host.crons, host.every, &mut wakes).await;
    let polled = polled(&host).await;
    let kept = Kept::by(ctx);
    afterwards(&host, &kept);
    for wake in wakes {
        woken(&host, wake, &kept);
    }
    fired.map_err(|unfired| thrown(&unfired))?;
    polled
}

/// Polls the queue the Worker of `host` keeps itself, where it has one and
/// its application consumes any, and writes what came of it where a message
/// was handled.
async fn polled(host: &Host) -> Result<(), JsValue> {
    let (Some(polling), Some(queues)) = (&host.polled, host.app.queues()) else {
        return Ok(());
    };
    let (polled, broke) = polling.poll(queues).await;
    if polled != Polled::default() {
        Console.write(&host.app.host_line(Level::Info, &polled.to_string()));
    }
    let Some(broke) = broke else {
        return Ok(());
    };
    said(
        Some(host.app.as_ref()),
        format_args!("the queues could not be polled: {broke}"),
    );
    Err(thrown(&"the queues could not be polled"))
}

/// The Worker's `queue`: each message of `batch` handed to the consumer of
/// its queue in the application that `build` makes, and done with as it
/// said; and then the work the application does once it has handled them,
/// handed to `ctx`.
///
/// Each message is settled, and each letter sent, even after the runtime
/// threw at one: what was decided of the others stands, and is not spent
/// again on a batch delivered anew.
///
/// # Errors
///
/// An error saying that the application did not start, so that the
/// platform delivers the batch again; or the first that the runtime threw.
pub async fn queue<C, K, M, F>(
    build: F,
    batch: &MessageBatch,
    env: JsValue,
    ctx: &Context,
) -> Result<(), JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Env, Worker<C, K>, M>,
{
    let batch = again(batch);
    let ctx = again(ctx);
    apart(async move { queue_apart::<C, K, M, F>(build, &batch, env, &ctx).await }).await
}

/// What [`queue`] answers, in the turn of its own event.
async fn queue_apart<C, K, M, F>(
    build: F,
    batch: &MessageBatch,
    env: JsValue,
    ctx: &Context,
) -> Result<(), JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Env, Worker<C, K>, M>,
{
    let env = Env::new(env);
    let host = started(&env, &Erased::<F, Worker<C, K>, M>::new(build))
        .await
        .ok_or_else(|| thrown(&Unserved::Unstarted))?;
    let queue = String::from(batch.queue()?);
    let messages: Vec<Message> = batch
        .messages()?
        .iter()
        .map(JsCast::unchecked_into)
        .collect();
    let app = Some(host.app.as_ref());
    let Some(queues) = host.app.queues() else {
        said(
            app,
            format_args!(
                "the application consumes no queue, so a batch of `{queue}` is handed back"
            ),
        );
        return batch.retry_all(JsValue::UNDEFINED);
    };
    let consuming = Consuming {
        queues,
        once: host.once.as_deref(),
    };
    let mut settled = Vec::with_capacity(messages.len());
    for one in &messages {
        let id = one.id().map(String::from).unwrap_or_default();
        let body = one.body().ok().and_then(|body| text(&body));
        let attempts = one.attempts();
        settled.push(
            consuming
                .settle(&queue, &id, body.as_deref(), attempts)
                .await,
        );
    }
    let mut first = First::new();
    for (one, settled) in messages.iter().zip(&settled) {
        first.keep(match settled {
            Settled::Ack => one.ack(),
            Settled::Retry { delay } => one.retry(delayed(*delay)),
            Settled::Aside(_) => Ok(()),
        });
    }
    first.keep(set_aside(&host, &env, &messages, &settled).await);
    afterwards(&host, &Kept::by(ctx));
    first.into_result()
}

/// The run of `Flow` of [`ENTRY`](crate::ENTRY): the instance that `event`
/// names, of a workflow of the application that `build` makes, its steps
/// recorded as the platform's through `step`.
///
/// The platform calls it again after a restart, and as a sleep ends where it
/// let go of the run meanwhile, which it may or may not; each step recorded
/// answers its value, and the run goes on at the first that was not.
///
/// # Errors
///
/// An error saying why the run stopped, which ends the instance as failed:
/// the application did not start, the instance's
/// input is none this host wrote, or the workflow stopped it. Where the
/// run stopped because a step of the platform's threw, it throws what that
/// step threw, which the platform deals with as its own.
pub async fn workflow<C, K, M, F>(
    build: F,
    event: JsValue,
    step: JsValue,
    env: JsValue,
) -> Result<JsValue, JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Env, Worker<C, K>, M>,
{
    apart(async move { workflow_apart::<C, K, M, F>(build, event, step, env).await }).await
}

/// What [`workflow`] answers, in the turn of its own event.
async fn workflow_apart<C, K, M, F>(
    build: F,
    event: JsValue,
    step: JsValue,
    env: JsValue,
) -> Result<JsValue, JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Env, Worker<C, K>, M>,
{
    let env = Env::new(env);
    let host = started(&env, &Erased::<F, Worker<C, K>, M>::new(build))
        .await
        .ok_or_else(|| thrown(&Unserved::Unstarted))?;
    let app = host.app.as_ref();
    let workflows = app.workflows();
    let payload = member(&event, "payload");
    let read = |name: &str| member(&payload, name).as_string();
    let unread = || thrown(&"the instance's input is none this host wrote");
    let workflow = read("workflow").ok_or_else(unread)?;
    let workflow = WorkflowName::new(&workflow).map_err(|misnamed| thrown(&misnamed))?;
    let id = read("id").ok_or_else(unread)?;
    let id = InstanceId::new(&id).map_err(|misnamed| thrown(&misnamed))?;
    let input = read("input")
        .and_then(|input| isomorphic_bytes(&input).ok())
        .ok_or_else(unread)?;
    // The instant the platform made the instance at, in milliseconds: the
    // same on every run of it, and another for an instance made again
    // under its id, so it names the instance's start.
    let made = member(&event, "timestamp");
    let made = made
        .dyn_ref::<js_sys::Date>()
        .map(js_sys::Date::get_time)
        .or_else(|| made.as_f64())
        .filter(|millis| millis.is_finite())
        .ok_or_else(|| thrown(&"the platform gave no instant the instance was made at"))?;
    let told = Rc::clone(&host);
    let say = move |line: &str| said(Some(told.app.as_ref()), line);
    let platform = Platform::new(step, format!("{made:.0}"), Rc::new(say));
    let platform_threw = platform.thrown();
    let ran = workflows
        .run(&workflow, &id, &input, platform, SystemRandom)
        .await;
    ran.map(|()| JsValue::UNDEFINED).map_err(|stopped| {
        said(
            Some(app),
            format_args!("the workflow `{workflow}` stopped its instance `{id}`: {stopped}"),
        );
        // A run stopped because a step of the platform's threw throws what
        // the platform threw, so that the platform does with it what it
        // does with any error of its own, as a run over a store leaves a
        // store that did not answer to the next run; any other stop is
        // what the workflow finally did, and is thrown as itself.
        thrown_by(&stopped, platform_threw.replace(First::new()), || {
            thrown(&stopped)
        })
    })
}

/// Does the work the application of `host` does once it has answered, as
/// [`worked`] says, as all that is held: the platform may evict an isolate once
/// its events are done.
fn afterwards(host: &Rc<Host>, kept: &Kept) {
    let (host, again) = (Rc::clone(host), kept.again());
    kept.until(async move { worked(&host, &again).await });
}

/// The body of a message as text: itself where it is one, nothing where it
/// is bytes, and its JSON where it is another value, as a producer that
/// sends JSON sends it.
fn text(body: &JsValue) -> Option<String> {
    if let Some(text) = body.as_string() {
        return Some(text);
    }
    if body.is_instance_of::<ArrayBuffer>() || ArrayBuffer::is_view(body) {
        return None;
    }
    JSON::stringify(body).ok().and_then(|json| json.as_string())
}

/// The options of a retry held back `delay` seconds, or none, which holds
/// it back the delay its consumer is configured with.
fn delayed(delay: Option<u32>) -> JsValue {
    let Some(delay) = delay else {
        return JsValue::UNDEFINED;
    };
    let options = Dictionary::new();
    let set = Reflect::set(&options, &"delaySeconds".into(), &JsValue::from(delay));
    if set.is_err() {
        return JsValue::UNDEFINED;
    }
    options.into()
}

/// Sends the letter of each message of `messages` that was set aside to
/// the Worker's dead-letter queue, and acknowledges the message once its
/// letter was sent; a message whose letter was not sent is retried, so
/// that it is not lost.
///
/// # Errors
///
/// The first that the runtime threw, once every message is settled.
async fn set_aside(
    host: &Host,
    env: &Env,
    messages: &[Message],
    settled: &[Settled],
) -> Result<(), JsValue> {
    let app = Some(host.app.as_ref());
    let aside: Vec<usize> = settled
        .iter()
        .enumerate()
        .filter(|(_, one)| matches!(one, Settled::Aside(_)))
        .map(|(at, _)| at)
        .collect();
    if aside.is_empty() {
        return Ok(());
    }
    let mut first = First::new();
    let mut settle = |at: &[usize], sent: bool| {
        for one in at.iter().filter_map(|at| messages.get(*at)) {
            first.keep(if sent {
                one.ack()
            } else {
                one.retry(JsValue::UNDEFINED)
            });
        }
    };
    let Some(binding) = host.dead_letters.as_deref() else {
        said(
            app,
            format_args!(
                "the Worker names no dead-letter queue, so {} messages set aside are handed back",
                aside.len()
            ),
        );
        settle(&aside, false);
        return first.into_result();
    };
    let Ok(dead) = env.binding(binding) else {
        said(app, Unserved::Unbound(binding.to_owned()));
        settle(&aside, false);
        return first.into_result();
    };
    let dead: Queue = dead.unchecked_into();
    let letters = letters(settled);
    for (at, refused) in &letters.unsent {
        said(app, format_args!("a letter was not sent: {refused}"));
        settle(&[*at], false);
    }
    for (at, batch) in letters.batches {
        let failed = sent(&dead, &batch).await.err();
        if let Some(failed) = &failed {
            said(app, format_args!("the letters were not sent: {failed}"));
        }
        settle(&at, failed.is_none());
    }
    first.into_result()
}

/// The head of `request`, as the `http` crate holds one, its client the
/// one Cloudflare's edge names.
fn head_of(request: &Request) -> Result<Parts, Unreceived> {
    lunarlight_moth_fetch_handler::head_of(request, &trusted(), None)
}

/// The pipe a body written piece by piece is sent through.
///
/// The runtime writes the `Content-Length` of a body in pieces itself, and of a
/// pipe of that length alone: one of any other is sent in chunks, whatever the
/// answer's headers say.
fn pipe(length: Option<u64>) -> Result<TransformStream, JsValue> {
    match length {
        Some(length) => Ok(FixedLengthStream::new_big_int(BigInt::from(length))?.into()),
        None => TransformStream::new(),
    }
}

/// What a Worker writes its answers with: its voice, the runtime's timer, and
/// a pipe of the length the answer announces.
const OVER: Over<WorkersTimer> = Over {
    voice: VOICE,
    timer: WorkersTimer,
    pipe,
};

/// `app`'s answer to the request of `head`, read and written as on every
/// runtime of Fetch, and let in by `admits` where it opens a connection the
/// host holds; a stream of events it answers with is handed to `keep` before
/// it is written, and a WebSocket it accepts is upgraded to.
async fn answered(
    app: &dyn Application,
    head: Parts,
    request: &Request,
    admits: Option<Admits<'_>>,
    seen: impl FnOnce(&mut Answer),
    keep: impl FnOnce(&Events),
) -> Answered {
    let carried =
        lunarlight_moth_fetch_handler::answered(&OVER, app, head, request, admits, seen, keep);
    match carried.await {
        Carried::Sent(answer) => answer,
        Carried::Socket {
            accepted,
            response,
            place,
        } => upgraded(app, accepted, &response, place),
    }
}

/// The `101` `response` upgrades the request with, handing the client its
/// end of a `WebSocketPair` whose other end the socket's work is run
/// over, beside the answer.
///
/// The runtime writes the handshake's own headers, so the application's
/// `Upgrade`, `Connection` and `Sec-WebSocket-Accept` are left to it; its
/// sub-protocol, and every header else, is answered.
fn upgraded(
    app: &dyn Application,
    accepted: Accepted,
    response: &Answer,
    place: SecretText,
) -> Answered {
    let mut pair = WebSocketPair::new()?;
    let client = pair.client()?;
    let server = pair.server()?;
    let socket = match lunarlight_egress_workers::accepted(server.into(), accepted.most(), place) {
        Ok(socket) => socket,
        Err(refused) => {
            said(
                Some(app),
                format_args!("a WebSocket could not be taken: {refused}"),
            );
            return respond(&Unserved::Unheld.sent());
        }
    };
    spawn_local(apart(accepted.run(socket)));
    let headers = Headers::new()?;
    for (name, value) in response.headers() {
        if [UPGRADE, CONNECTION, SEC_WEBSOCKET_ACCEPT].contains(name) {
            continue;
        }
        headers.append(name.as_str(), &isomorphic(value.as_bytes()))?;
    }
    let mut init = ResponseInit::new();
    init.set_status(101);
    init.set_headers(&headers);
    init.websocket(&client)?;
    Response::new_with_opt_str_and_init(None, &init)
}

/// The host's own answer, `unserved` says why, with a line on the console
/// through `app`'s redactor, where the isolate holds an application.
fn unserved(app: Option<&dyn Application>, unserved: &Unserved) -> Answered {
    said(app, unserved);
    respond(&unserved.sent())
}

/// `request`, sent on to the object `object` of the namespace bound as
/// `binding`, and the object's answer; what went wrong is written through
/// `app`'s redactor.
async fn forwarded(
    app: &dyn Application,
    env: &Env,
    binding: &str,
    object: &str,
    request: &Request,
) -> Answered {
    let Ok(namespace) = env.binding(binding) else {
        return unserved(Some(app), &Unserved::Unbound(binding.to_owned()));
    };
    let namespace: DurableObjectNamespace = namespace.unchecked_into();
    let sending = namespace
        .get_by_name(object)
        .and_then(|stub| stub.fetch_with_request(request));
    let answer = match sending {
        Ok(sending) => JsFuture::from(sending).await,
        Err(thrown) => Err(thrown),
    };
    match answer {
        Ok(answer) => Ok(answer.unchecked_into()),
        Err(thrown) => {
            said(
                Some(app),
                format_args!(
                    "{}: {}",
                    Unserved::Unforwarded,
                    Quoted::new(thrown_message(&thrown))
                ),
            );
            respond(&Unserved::Unforwarded.sent())
        }
    }
}

/// The promise of `work`, a call of a Durable Object, run by that call and by no
/// other object's or event's.
fn called_in_object(work: impl Future<Output = Result<JsValue, JsValue>> + 'static) -> Promise {
    future_to_promise(apart_in_object(work))
}

/// The Durable Object that holds an application's connections: what the
/// class `Held` of [`ENTRY`](crate::ENTRY) hands each of its calls to.
pub struct Held {
    env: Env,
    object: Rc<Object>,
    build: Rc<dyn Starts>,
}

impl Held {
    /// The object of `state`, in the Worker of `env`, serving the
    /// application that `build` makes.
    pub fn new<C, K, M, F>(state: DurableObjectState, env: JsValue, build: F) -> Self
    where
        C: Send + Sync + 'static,
        K: Hold,
        M: 'static,
        F: Build<Env, Worker<C, K>, M>,
    {
        Self {
            env: Env::new(env),
            object: Rc::new(Object::new(state)),
            build: Rc::new(Erased::<F, Worker<C, K>, M>::new(build)),
        }
    }

    /// The parts of the object a call's work holds while it runs.
    fn parts(&self) -> (Env, Rc<Object>, Rc<dyn Starts>) {
        (
            self.env.clone(),
            Rc::clone(&self.object),
            Rc::clone(&self.build),
        )
    }

    /// A request sent on to the object: a connection opened, or the
    /// application's answer.
    pub fn fetch(&self, request: Request) -> Promise {
        let (env, object, build) = self.parts();
        called_in_object(async move {
            held_fetch(&env, &object, &*build, &request)
                .await
                .map(JsValue::from)
        })
    }

    /// A message `socket` sent.
    pub fn message(&self, socket: WebSocket, message: JsValue) -> Promise {
        let (env, object, build) = self.parts();
        called_in_object(async move {
            let host = started(&env, &*build)
                .await
                .ok_or_else(|| thrown(&Unserved::Unstarted))?;
            if let Some(connections) = &host.connections {
                let socket = object.socket(socket);
                connections.said(&object, socket, Said::of(&message)).await;
            }
            Ok(JsValue::UNDEFINED)
        })
    }

    /// `socket`, closed by its client with `code` and `reason`.
    pub fn close(&self, socket: WebSocket, code: u16, reason: String) -> Promise {
        let (env, object, build) = self.parts();
        called_in_object(async move {
            closed(&env, &object, &*build, &socket, code, &reason).await?;
            // A socket the client closed waits for the server's close
            // where the runtime does not answer one itself; one that is
            // closed already, or a code no endpoint sends, is refused,
            // which is nothing to act on.
            let _answered = socket.close_with_code_and_reason(code, &reason);
            Ok(JsValue::UNDEFINED)
        })
    }

    /// `socket`, broken off as `error` says: closed with `1006`, as a
    /// WebSocket reports a close that sent no frame.
    pub fn error(&self, socket: WebSocket, error: JsValue) -> Promise {
        let (env, object, build) = self.parts();
        called_in_object(async move {
            said(
                None,
                format_args!(
                    "a socket broke off: {}",
                    Quoted::new(thrown_message(&error))
                ),
            );
            closed(&env, &object, &*build, &socket, 1006, "").await?;
            Ok(JsValue::UNDEFINED)
        })
    }

    /// The answer to a call a Worker made to the object, as `called` writes
    /// it. An application that did not start did nothing, and says so.
    pub fn called(&self, asked: String) -> Promise {
        let (env, object, build) = self.parts();
        called_in_object(async move {
            let Some(host) = started(&env, &*build).await else {
                return Ok(refused("the application did not start").into());
            };
            let answer = match &host.calls {
                Some(calls) => calls.answer(&object, &asked).await,
                None => refused("the application takes no calls to its objects"),
            };
            afterwards(&host, &Kept::Object);
            Ok(answer.into())
        })
    }

    /// The object's alarm, fired as `info` says.
    ///
    /// Where its work is to be done again the promise is refused, or another
    /// alarm set, as `alarm` decides. An alarm the application has no work for
    /// is refused as well, so that a version that has may take it.
    pub fn alarm(&self, info: JsValue) -> Promise {
        let (env, object, build) = self.parts();
        called_in_object(async move {
            let host = started(&env, &*build)
                .await
                .ok_or_else(|| thrown(&Unserved::Unstarted))?;
            let app = Some(host.app.as_ref());
            let Some(alarm) = &host.alarm else {
                let why = "the application has no work for an object's alarm";
                said(app, why);
                return Err(thrown(&why));
            };
            let due = member(&info, "scheduledTime").as_f64().and_then(instant);
            let retries = member(&info, "retryCount").as_f64();
            // A count is whole, so its decimal writing is one of a `u32`.
            let retries = retries.and_then(|count| count.to_string().parse().ok());
            let woken = Woken::new(due, retries.unwrap_or(0));
            let (then, line) = decided(alarm.woken(&object, woken).await, woken);
            if let Some(line) = line {
                said(app, line);
            }
            afterwards(&host, &Kept::Object);
            match then {
                After::Rest => Ok(JsValue::UNDEFINED),
                After::Throw => Err(thrown(&"the work of an object's alarm failed")),
                After::Again(wait) => {
                    // One the work set itself stands. Where neither is kept,
                    // the platform fires this one again.
                    let kept = object.wakes_at().await.map_err(|unset| thrown(&unset))?;
                    if kept.is_none() {
                        let set = object.wake_after(wait).await;
                        set.map_err(|unset| thrown(&unset))?;
                    }
                    Ok(JsValue::UNDEFINED)
                }
            }
        })
    }

    /// The answer to the transaction a Worker sent the object's database,
    /// as `lunarlight-store-durable-object` writes it.
    ///
    /// # Errors
    ///
    /// An error where the object's storage cannot be reached.
    pub fn transaction(&self, asked: &JsValue) -> Result<JsValue, JsValue> {
        let sql = self
            .object
            .sql()
            .ok_or_else(|| thrown(&"the object's storage cannot be reached"))?;
        Ok(sql.answer(asked))
    }
}

/// `request`, sent on to `object`: the connection it opens, or the
/// application's answer.
async fn held_fetch(env: &Env, object: &Object, build: &dyn Starts, request: &Request) -> Answered {
    let Some(host) = started(env, build).await else {
        return unserved(None, &Unserved::Unstarted);
    };
    let app = host.app.as_ref();
    let mut head = match head_of(request) {
        Ok(head) => head,
        Err(unreceived) => return unserved(Some(app), &Unserved::Head(unreceived)),
    };
    let connections = host.connections.as_ref();
    let opened = connections.map_or(Opened::Answer, |connections| connections.opening(&head));
    // Every connection the object holds, a socket or a stream, opens only
    // where the connections let in who its admissions found, so a room
    // is held alike over both. An object holds one thread, which the
    // check is never sent from.
    let asked = SendWrapper::new(connections);
    let check = move |head: &Parts| asked.map_or(Ok(()), |connections| connections.admits(head));
    head.extensions.insert(Kept::Object.lasting());
    let mut wake = None;
    let seen = |answer: &mut Answer| wake = Wake::taken(answer);
    let answer = match opened {
        Opened::Socket { tags } => {
            // A socket the object holds is opened past the application's
            // router, so the application's guards hold its request first,
            // as they hold any: one sent elsewhere, or one opened from a
            // page of another site, is refused, and the rate limits are
            // asked. Its admissions then put who opened it beside it, for
            // the connections to say whether they let it open.
            let carried = match app.admit(&mut head).await {
                Err(refused) => return respond(&fetched(refused)),
                Ok(carried) => carried,
            };
            return match check(&head) {
                Err(refusal) => respond(&fetched(app.refuse(&head, refusal))),
                Ok(()) if upgrades(&head) => accepted(object, tags, &carried),
                Ok(()) => unserved(Some(app), &Unserved::Unupgraded),
            };
        }
        // A stream is the application's route's, answered through its
        // router as anywhere, its guards and admissions among it, and let
        // in by the connections before its handler runs; the object keeps
        // a publisher of it.
        Opened::Stream { tags } => {
            let keep = |events: &Events| object.hold(tags, events.publisher());
            answered(app, head, request, Some(&check), |_| {}, keep).await
        }
        Opened::Answer => answered(app, head, request, None, seen, |_| {}).await,
    };
    afterwards(&host, &Kept::Object);
    if let Some(wake) = wake {
        woken(&host, wake, &Kept::Object);
    }
    answer
}

/// A WebSocket the object accepts with `tags`, and the `101` that hands its
/// other end to the client, with the headers its guards `carried`.
fn accepted(object: &Object, tags: Vec<String>, carried: &http::HeaderMap) -> Answered {
    let mut pair = WebSocketPair::new()?;
    let client = pair.client()?;
    let server = pair.server()?;
    let tags = tags.into_iter().map(JsValue::from).collect();
    object.state().accept_websocket_with_tags(&server, tags)?;
    let headers = Headers::new()?;
    for (name, value) in carried {
        headers.append(name.as_str(), &isomorphic(value.as_bytes()))?;
    }
    let mut init = ResponseInit::new();
    init.set_status(101);
    init.set_headers(&headers);
    init.websocket(&client)?;
    Response::new_with_opt_str_and_init(None, &init)
}

/// Hands `socket`'s close to the application's connections.
async fn closed(
    env: &Env,
    object: &Object,
    build: &dyn Starts,
    socket: &WebSocket,
    code: u16,
    reason: &str,
) -> Result<(), JsValue> {
    let host = started(env, build)
        .await
        .ok_or_else(|| thrown(&Unserved::Unstarted))?;
    if let Some(connections) = &host.connections {
        let socket = object.socket(socket.clone());
        connections.closed(object, socket, code, reason).await;
    }
    Ok(())
}
