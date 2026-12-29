//! What the runtime's events are handed to: a request, a cron trigger's
//! firing, a batch of messages, a run of a workflow's instance, and the
//! calls of the Durable Object. This
//! file compiles only for a Worker, and is proved by the example Worker,
//! which tests/workerd.mjs serves in workerd.

use std::future::poll_fn;
use std::rc::Rc;

use http::header::{CONNECTION, CONTENT_LENGTH, SEC_WEBSOCKET_ACCEPT, UPGRADE};
use http::request::Parts;
use js_sys::{
    Array, ArrayBuffer, BigInt, JSON, Object as Dictionary, Promise, Reflect, Uint8Array,
};
use lunarlight_http::{isomorphic, isomorphic_bytes};
use lunarlight_moth::handover::{Sent, Unreceived};
use lunarlight_moth::{
    Accepted, BodySource, Connection, Events, Hold, Level, Log as _, Pieces, Response as Answer,
    Taken, Then,
};
use lunarlight_port::{Raced, first};
use lunarlight_queue::Polled;
use lunarlight_rand::SystemRandom;
use lunarlight_secret::SecretText;
use lunarlight_secret::withheld::Quoted;
use lunarlight_store_js::{member, message as thrown_message};
use lunarlight_workflow::{InstanceId, WorkflowName};
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, future_to_promise, spawn_local};
use worker::web_sys::{
    Headers, ReadableStream, ReadableStreamDefaultReader, Request, Response, ResponseInit,
    TransformStream, WebSocket, WritableStreamDefaultWriter,
};
use worker::worker_sys::ext::ResponseInitExt;
use worker::worker_sys::{
    Context, DurableObjectNamespace, DurableObjectState, FixedLengthStream, Message, MessageBatch,
    Queue, ScheduledEvent, WebSocketPair,
};

use crate::alarm::{Then as After, Woken, decided};
use crate::application::{Admits, Application};
use crate::asked::Asked;
use crate::called::refused;
use crate::connections::{Object, Opened, Said};
use crate::console::{Console, said};
use crate::env::Env;
use crate::host::{Build, Host, Worker, erased, started};
use crate::incoming::{head, upgrades};
use crate::jobs::{Firing, fire, instant};
use crate::outgoing::{fetched, is_packed};
use crate::sender::sent;
use crate::settle::{Consuming, First, Settled, letters, thrown_by};
use crate::timer::WorkersTimer;
use crate::unserved::Unserved;
use crate::workflows::Platform;

/// What a request is answered with: the application's answer, or the
/// host's own, or what the runtime threw.
type Answered = Result<Response, JsValue>;

/// The Worker's `fetch`: `request`, answered by the application that
/// `build` makes, or sent on to the Durable Object that holds its
/// connection. The work the application does once it has answered is
/// handed to `ctx`, the event's, which keeps the isolate running until it
/// is done.
///
/// # Errors
///
/// What the runtime threw as the response was made.
pub async fn fetch<C, K, E, F>(build: F, request: &Request, env: JsValue, ctx: &Context) -> Answered
where
    C: Send + Sync + 'static,
    K: Hold,
    F: Fn(&Env) -> Result<Worker<C, K>, E> + 'static,
{
    let env = Env::new(env);
    let Some(host) = started(&env, &*erased(build)).await else {
        return unserved(None, &Unserved::Unstarted);
    };
    let head = match head_of(request) {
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
    let answer = answered(host.app.as_ref(), head, request, None, |_| {}).await;
    afterwards(host.app.as_ref(), ctx);
    answer
}

/// The Worker's `scheduled`: the jobs of the application that `build`
/// makes that name the trigger that fired, or else those that fell due since
/// it last did, a poll of the queue the
/// Worker keeps itself, where it has one, and then the work the
/// application does once they have run, handed to `ctx`.
///
/// # Errors
///
/// An error naming the jobs that failed, so that the platform counts the
/// firing as failed, or saying that the queue could not be polled, or that
/// the application did not start.
pub async fn scheduled<C, K, E, F>(
    build: F,
    event: &ScheduledEvent,
    env: JsValue,
    ctx: &Context,
) -> Result<(), JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    F: Fn(&Env) -> Result<Worker<C, K>, E> + 'static,
{
    let env = Env::new(env);
    let host = started(&env, &*erased(build))
        .await
        .ok_or_else(|| thrown(&Unserved::Unstarted))?;
    let cron = event.cron()?;
    let firing = Firing {
        cron: &cron,
        milliseconds: event.scheduled_time()?,
    };
    let fired = fire(host.app.as_ref(), firing, &host.crons, host.every).await;
    let polled = polled(&host).await;
    afterwards(host.app.as_ref(), ctx);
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
pub async fn queue<C, K, E, F>(
    build: F,
    batch: &MessageBatch,
    env: JsValue,
    ctx: &Context,
) -> Result<(), JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    F: Fn(&Env) -> Result<Worker<C, K>, E> + 'static,
{
    let env = Env::new(env);
    let host = started(&env, &*erased(build))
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
    afterwards(host.app.as_ref(), ctx);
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
pub async fn workflow<C, K, E, F>(
    build: F,
    event: JsValue,
    step: JsValue,
    env: JsValue,
) -> Result<JsValue, JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    F: Fn(&Env) -> Result<Worker<C, K>, E> + 'static,
{
    let env = Env::new(env);
    let host = started(&env, &*erased(build))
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

/// Hands the work `app` does once it has answered to `ctx`, which keeps
/// the isolate running until it is done, as all that is held: the
/// platform may evict an isolate once its events are done.
fn afterwards(app: &dyn Application, ctx: &Context) {
    if let Some(work) = app.afterwards(Then::Stops) {
        let promise = future_to_promise(async move {
            work.await;
            Ok(JsValue::UNDEFINED)
        });
        // The work runs from the moment the promise is made; a runtime
        // that refuses to wait for it lets it run unwaited for, and an
        // isolate evicted before it is done cuts it with no word.
        ctx.wait_until(&promise).ok();
    }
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

/// The head of `request`, as the `http` crate holds one.
fn head_of(request: &Request) -> Result<Parts, Unreceived> {
    let headers = request
        .headers()
        .entries()
        .into_iter()
        .filter_map(Result::ok)
        .map(|entry| {
            let pair = Array::from(&entry);
            let name = pair.get(0).as_string().unwrap_or_default();
            let value = pair.get(1).as_string().unwrap_or_default();
            (name, value)
        });
    head(request.method(), request.url(), headers)
}

/// `app`'s answer to the request of `head`, its body read from `request`
/// as far as the application reads one, and let in by `admits` where it
/// opens a connection the host holds; a stream of events it answers with
/// is handed to `keep` before it is written. A body that broke off is
/// `app`'s to refuse, and a line of the host's says so; one its handler takes
/// piece by piece is asked of the runtime as the handler asks.
async fn answered(
    app: &dyn Application,
    head: Parts,
    request: &Request,
    admits: Option<Admits<'_>>,
    keep: impl FnOnce(&Events),
) -> Answered {
    let place = SecretText::plain(head.uri.path());
    if app.reads_pieces(&head) {
        let body: Box<dyn BodySource> = Box::new(Asked::of(request.body()));
        let asked = http::Request::from_parts(head, body);
        let answer = app.answer_pieces(asked, Box::new(WorkersTimer), admits);
        return carried(app, answer.await, place, keep);
    }
    let mut taken = app.taken(&head.headers);
    if taken.wanted().is_some()
        && let Some(body) = request.body()
        && read(&body, &mut taken).await.is_err()
    {
        said(Some(app), "the request's body broke off before it was read");
        let head = http::Request::from_parts(head, ());
        let refused = app
            .answer_unread(head, lunarlight_moth::Unread::Broken)
            .await;
        return respond(&fetched(refused));
    }
    let asked = http::Request::from_parts(head, taken.into_body());
    let response = match admits {
        Some(admits) => app.answer_admitting(asked, admits).await,
        None => app.answer(asked).await,
    };
    carried(app, response, place, keep)
}

/// The runtime's answer of `response`, `app`'s to the request at `place`, what
/// it holds open carried on beside it, a stream of events handed to `keep`
/// first.
fn carried(
    app: &dyn Application,
    mut response: Answer,
    place: SecretText,
    keep: impl FnOnce(&Events),
) -> Answered {
    match Connection::taken(&mut response) {
        Some(Connection::Events(events)) => {
            keep(&events);
            evented(events, response)
        }
        Some(Connection::Socket(accepted)) => upgraded(app, accepted, &response, place),
        Some(Connection::Body(pieces)) => written(pieces, response),
        None => respond(&fetched(response)),
    }
}

/// The answer `response` begins, whose body is the stream `events`,
/// written as it is published, paced by the runtime's timer, until it ends
/// or its client goes.
///
/// The stream is written into one end of a pipe whose other end is the
/// response's body: a write waits until the client took what was written
/// before, so a client that reads slowly holds its publishers back.
fn evented(events: Events, response: Answer) -> Answered {
    let (writer, answer) = piped(response)?;
    let mut writing = events.writing(WorkersTimer);
    spawn_local(async move {
        while let Some(piece) = writing.piece().await {
            if sent_on(&writer, &piece).await.is_err() {
                // The client went: the stream is dropped, which tells its
                // publishers so.
                return;
            }
        }
        let _closed = JsFuture::from(writer.close()).await;
    });
    Ok(answer)
}

/// The answer `response` begins, whose body is `pieces`, written as its
/// handler writes them, each once the client took what came before.
///
/// One that broke off ends the stream in an error, so that the runtime breaks
/// its connection off and no client takes a part for the whole. So does one
/// whose client takes nothing until the answer's time is over.
fn written(pieces: Pieces, response: Answer) -> Answered {
    let (writer, answer) = piped(response)?;
    let mut writing = pieces.writing(WorkersTimer);
    spawn_local(async move {
        while let Some(piece) = writing.piece().await {
            let sent = match piece {
                Ok(piece) => {
                    let late = poll_fn(|context| writing.poll_late(context));
                    match first(sent_on(&writer, &piece), late).await {
                        Raced::One(sent) => Ok(sent),
                        Raced::Other(late) => Err(late),
                    }
                }
                Err(fault) => Err(fault),
            };
            match sent {
                Ok(Ok(_)) => {}
                // The client went: what writes the answer is dropped.
                Ok(Err(_)) => return,
                Err(fault) => {
                    let why = JsValue::from(fault.to_string());
                    let _aborted = JsFuture::from(writer.abort_with_reason(&why)).await;
                    return;
                }
            }
        }
        let _closed = JsFuture::from(writer.close()).await;
    });
    Ok(answer)
}

/// The answer `response` begins, its body the readable end of a pipe, and
/// what writes to the other.
///
/// The runtime writes the `Content-Length` of a body in pieces itself, and of a
/// pipe of that length alone: one of any other is sent in chunks, whatever the
/// answer's headers say.
fn piped(response: Answer) -> Result<(WritableStreamDefaultWriter, Response), JsValue> {
    let length = response.headers().get(CONTENT_LENGTH);
    let length = length.and_then(|length| length.to_str().ok()?.parse::<u64>().ok());
    let pipe = match length {
        Some(length) => FixedLengthStream::new_big_int(BigInt::from(length))?.into(),
        None => TransformStream::new()?,
    };
    let writer = pipe.writable().get_writer()?;
    let init = init(&fetched(response))?;
    let body = pipe.readable();
    let answer = Response::new_with_opt_readable_stream_and_init(Some(&body), &init)?;
    Ok((writer, answer))
}

/// Writes `piece` to `writer`, once the client took what was written before.
///
/// # Errors
///
/// What the runtime threw, where the client went.
async fn sent_on(writer: &WritableStreamDefaultWriter, piece: &[u8]) -> Result<JsValue, JsValue> {
    JsFuture::from(writer.write_with_chunk(&Uint8Array::from(piece))).await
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
    spawn_local(accepted.run(socket));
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

/// Reads `body` into `taken`, chunk by chunk, until it ends or `taken`
/// holds the byte past the application's limit, when the rest is let go.
///
/// Each chunk is measured before it is copied, so a body far past the
/// limit costs no more than the limit and its one byte.
async fn read(body: &ReadableStream, taken: &mut Taken) -> Result<(), JsValue> {
    let reader: ReadableStreamDefaultReader = body.get_reader().unchecked_into();
    loop {
        let chunk = JsFuture::from(reader.read()).await?;
        if member(&chunk, "done").is_truthy() {
            return Ok(());
        }
        let bytes = Uint8Array::new(&member(&chunk, "value"));
        let length = usize::try_from(bytes.length()).unwrap_or(usize::MAX);
        let room = taken.wanted().map_or(0, |wanted| wanted.min(length));
        let room = u32::try_from(room).unwrap_or(u32::MAX);
        taken.took(&bytes.subarray(0, room).to_vec());
        if taken.wanted().is_none() {
            // The application refuses the body by what it holds, so the
            // rest is not read; a stream that cannot be cancelled is
            // dropped all the same.
            let _cancelled = JsFuture::from(reader.cancel()).await;
            return Ok(());
        }
    }
}

/// The `ResponseInit` of `sent`: its status and its headers.
fn init(sent: &Sent) -> Result<ResponseInit, JsValue> {
    let headers = Headers::new()?;
    for (name, value) in sent.texts() {
        headers.append(name, &value)?;
    }
    let mut init = ResponseInit::new();
    init.set_status(sent.status);
    init.set_headers(&headers);
    if is_packed(sent) {
        init.encode_body("manual")?;
    }
    Ok(init)
}

/// The runtime's response of `sent`.
fn respond(sent: &Sent) -> Answered {
    let init = init(sent)?;
    let Some(body) = &sent.body else {
        return Response::new_with_opt_str_and_init(None, &init);
    };
    let body = Uint8Array::from(body.as_slice());
    Response::new_with_opt_js_u8_array_and_init(Some(&body), &init)
}

/// The host's own answer, `unserved` says why, with a line on the console
/// through `app`'s redactor, where the isolate holds an application.
fn unserved(app: Option<&dyn Application>, unserved: &Unserved) -> Answered {
    said(app, unserved);
    respond(&unserved.sent())
}

/// What a handler of an event throws: an error that says why, which the
/// platform counts the event as failed by.
fn thrown(why: &impl std::fmt::Display) -> JsValue {
    js_sys::Error::new(&format!("lunarlight-moth-workers: {why}")).into()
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

/// The Durable Object that holds an application's connections: what the
/// class `Held` of [`ENTRY`](crate::ENTRY) hands each of its calls to.
pub struct Held {
    env: Env,
    object: Rc<Object>,
    build: Rc<Build>,
}

impl Held {
    /// The object of `state`, in the Worker of `env`, serving the
    /// application that `build` makes.
    pub fn new<C, K, E, F>(state: DurableObjectState, env: JsValue, build: F) -> Self
    where
        C: Send + Sync + 'static,
        K: Hold,
        F: Fn(&Env) -> Result<Worker<C, K>, E> + 'static,
    {
        Self {
            env: Env::new(env),
            object: Rc::new(Object::new(state)),
            build: erased(build),
        }
    }

    /// The parts of the object a call's work holds while it runs.
    fn parts(&self) -> (Env, Rc<Object>, Rc<Build>) {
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
        future_to_promise(async move {
            held_fetch(&env, &object, &*build, &request)
                .await
                .map(JsValue::from)
        })
    }

    /// A message `socket` sent.
    pub fn message(&self, socket: WebSocket, message: JsValue) -> Promise {
        let (env, object, build) = self.parts();
        future_to_promise(async move {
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
        future_to_promise(async move {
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
        future_to_promise(async move {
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
        future_to_promise(async move {
            let Some(host) = started(&env, &*build).await else {
                return Ok(refused("the application did not start").into());
            };
            let answer = match &host.calls {
                Some(calls) => calls.answer(&object, &asked).await,
                None => refused("the application takes no calls to its objects"),
            };
            begin(host.app.as_ref());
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
        future_to_promise(async move {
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
            begin(host.app.as_ref());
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
async fn held_fetch(env: &Env, object: &Object, build: &Build, request: &Request) -> Answered {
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
            answered(app, head, request, Some(&check), keep).await
        }
        Opened::Answer => answered(app, head, request, None, |_| {}).await,
    };
    begin(app);
    answer
}

/// Begins the work `app` does once an object answered, beside the answer: an
/// object runs until the work it began is done.
fn begin(app: &dyn Application) {
    if let Some(work) = app.afterwards(Then::Stops) {
        spawn_local(work);
    }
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
    build: &Build,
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
