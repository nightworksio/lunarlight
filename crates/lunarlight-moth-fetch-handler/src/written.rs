//! A request read from Fetch and handed to the application, and its answer
//! written back as Fetch sends one: whole, as a stream of events, or piece by
//! piece. This file compiles only for wasm32-unknown-unknown, and is proved
//! by the shared suite every host is held to, which `lunarlight-moth-fetch`'s
//! tests ask in Node and inside workerd, and `lunarlight-moth-workers`' of a
//! Worker.

use std::future::poll_fn;
use std::time::{Duration, SystemTime};

use http::header::CONTENT_LENGTH;
use http::request::Parts;
use js_sys::{Array, Reflect, Uint8Array};
use lunarlight_apart::apart;
use lunarlight_clock::{Clock as _, SystemClock, Timer};
use lunarlight_moth::handover::{HandoverError, Sent, TrustedHeaders};
use lunarlight_moth::{
    Accepted, BodySource, Connection, Events, Pieces, Response as Answer, Taken, Unread, Wake,
};
use lunarlight_port::{Boxed, Raced, first};
use lunarlight_secret::SecretText;
use lunarlight_store_js::member;
use send_wrapper::SendWrapper;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    Headers, ReadableStream, ReadableStreamDefaultReader, Request, Response, ResponseInit,
    TransformStream, WritableStreamDefaultWriter,
};

use crate::answering::{Admits, Answering, DynHostBody};
use crate::asked::Asked;
use crate::incoming::head;
use crate::outgoing::{fetched, is_packed};
use crate::voice::Voice;

/// What a request is answered with: the application's answer, or the
/// host's own, or what the runtime threw.
pub type Answered = Result<Response, JsValue>;

/// What makes the pipe an answer's body is written into, the length the
/// answer announces handed to it where it announces one.
pub type Pipe = fn(Option<u64>) -> Result<TransformStream, JsValue>;

/// What makes the pipe an answer's body is written into: a [`Pipe`] a host
/// knows at build time, or what the JavaScript in front of it hands in, as
/// [`Ports`](crate::Ports) are.
pub trait Piping {
    /// The pipe of a body of `length` bytes, where the answer announces its
    /// length.
    ///
    /// # Errors
    ///
    /// What the runtime threw as it made it.
    fn pipe(&self, length: Option<u64>) -> Result<TransformStream, JsValue>;
}

impl<F: Fn(Option<u64>) -> Result<TransformStream, JsValue>> Piping for F {
    fn pipe(&self, length: Option<u64>) -> Result<TransformStream, JsValue> {
        self(length)
    }
}

/// A pipe of Fetch's own, a `TransformStream`, whatever the answer
/// announces: the runtime sends its body in chunks, or with the length its
/// headers say, as it does with any stream.
///
/// # Errors
///
/// What the runtime threw as it made it.
pub fn transform(_: Option<u64>) -> Result<TransformStream, JsValue> {
    TransformStream::new()
}

/// What a host over Fetch writes its answers with: its voice, the timer a
/// stream is paced and a body timed by, and the pipe a body written piece
/// by piece is sent through.
#[derive(Debug, Clone, Copy)]
pub struct Over<T, P = Pipe> {
    /// Who says what the host says.
    pub voice: Voice,
    /// The runtime's timer.
    pub timer: T,
    /// What makes the pipe of a body written piece by piece.
    pub pipe: P,
}

/// What the application's answer came to: a response the runtime sends, or a
/// WebSocket, which a host that holds one takes on.
pub enum Carried {
    /// The response, or what the runtime threw as it was made.
    Sent(Answered),
    /// A WebSocket the application accepted, with the answer that accepts it
    /// and the place it was asked at, which names it without its query.
    Socket {
        /// The application's end of the socket.
        accepted: Accepted,
        /// The `101` the application answered with.
        response: Answer,
        /// The path the socket was asked at.
        place: SecretText,
    },
}

/// The head of `request`, as the `http` crate holds one, sent from `client`
/// where the runtime said where from, and from the client a header
/// `trusted` names says.
///
/// # Errors
///
/// [`HandoverError`], for the request to be answered `400`.
pub fn head_of(
    request: &Request,
    trusted: &TrustedHeaders,
    client: Option<std::net::IpAddr>,
) -> Result<Parts, HandoverError> {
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
    head(request.method(), request.url(), headers, trusted, client)
}

/// `app`'s answer to the request of `head`, its body read from `request`
/// as the application reads one, and let in by `admits` where it opens a
/// connection the host holds; the answer is handed to `seen` before it is
/// written, and a stream of events it answers with to `keep`. A body that
/// broke off, or did not arrive within the time the application reads one
/// in, is `app`'s to refuse, and a line of the host's says so; one its
/// handler takes piece by piece is asked of the runtime as the handler asks.
pub async fn answered<T, P>(
    over: &Over<T, P>,
    app: &dyn Answering,
    head: Parts,
    request: &Request,
    admits: Option<Admits<'_>>,
    seen: impl FnOnce(&mut Answer),
    keep: impl FnOnce(&Events),
) -> Carried
where
    T: Timer + Clone + Send + Sync + 'static,
    P: Piping,
{
    let place = SecretText::plain(head.uri.path());
    let body = Box::new(Unasked {
        body: SendWrapper::new(request.body()),
        timer: over.timer.clone(),
        within: app.most_read().within(),
    });
    let timer = Box::new(over.timer.clone());
    let mut handed = app.answer_from(head, body, timer, admits).await;
    if let Some(unread) = handed.unread {
        over.voice.said(Some(app), went(unread));
    }
    seen(&mut handed.response);
    carried(over, handed.response, place, keep)
}

/// What the host's line says of a body it could not read, as `unread` says.
const fn went(unread: Unread) -> &'static str {
    match unread {
        Unread::Late => "the request's body did not arrive in time",
        _ => "the request's body broke off before it was read",
    }
}

/// A request's body as the runtime holds it, none where it gives it none:
/// read whole by `timer` within `within`, or asked for piece by piece.
///
/// The runtime runs JavaScript on one thread, so the stream, which is the
/// runtime's, is `Send` as the application asks.
struct Unasked<T> {
    body: SendWrapper<Option<ReadableStream>>,
    timer: T,
    within: Duration,
}

impl<T: Timer + Send + 'static> DynHostBody for Unasked<T> {
    fn whole(self: Box<Self>, mut taken: Taken) -> Boxed<'static, Result<Vec<u8>, Unread>> {
        let Self {
            body,
            timer,
            within,
        } = *self;
        let body = body.take();
        Box::pin(SendWrapper::new(async move {
            if taken.wanted().is_some()
                && let Some(body) = body
            {
                read_within(&timer, within, &body, &mut taken).await?;
            }
            Ok(taken.into_body())
        }))
    }

    fn pieces(self: Box<Self>) -> Box<dyn BodySource> {
        Box::new(Asked::of(self.body.take()))
    }
}

/// What `response`, `app`'s to the request at `place`, comes to, what it
/// holds open carried on beside it, a stream of events handed to `keep`
/// first.
fn carried<T, P>(
    over: &Over<T, P>,
    mut response: Answer,
    place: SecretText,
    keep: impl FnOnce(&Events),
) -> Carried
where
    T: Timer + Clone + Send + Sync + 'static,
    P: Piping,
{
    match Connection::taken(&mut response) {
        Some(Connection::Events(events)) => {
            keep(&events);
            Carried::Sent(evented(over, events, response))
        }
        Some(Connection::Socket(accepted)) => Carried::Socket {
            accepted,
            response,
            place,
        },
        Some(Connection::Body(pieces)) => Carried::Sent(written(over, pieces, response)),
        None => Carried::Sent(respond(&fetched(response))),
    }
}

/// The answer `response` begins, whose body is the stream `events`,
/// written as it is published, paced by the runtime's timer, until it ends
/// or its client goes.
///
/// The stream is written into one end of a pipe whose other end is the
/// response's body: a write waits until the client took what was written
/// before, so a client that reads slowly holds its publishers back.
fn evented<T, P>(over: &Over<T, P>, events: Events, response: Answer) -> Answered
where
    T: Timer + Clone + Send + Sync + 'static,
    P: Piping,
{
    let (writer, answer) = piped(over, response)?;
    let mut writing = events.writing(over.timer.clone());
    spawn_local(apart(async move {
        while let Some(piece) = writing.piece().await {
            if sent_on(&writer, &piece).await.is_err() {
                // The client went: the stream is dropped, which tells its
                // publishers so.
                return;
            }
        }
        let _closed = JsFuture::from(writer.close()).await;
    }));
    Ok(answer)
}

/// The answer `response` begins, whose body is `pieces`, written as its
/// handler writes them, each once the client took what came before.
///
/// One that broke off ends the stream in an error, so that the runtime breaks
/// its connection off and no client takes a part for the whole. So does one
/// whose client takes nothing until the answer's time is over.
fn written<T, P>(over: &Over<T, P>, pieces: Pieces, response: Answer) -> Answered
where
    T: Timer + Clone + Send + Sync + 'static,
    P: Piping,
{
    let (writer, answer) = piped(over, response)?;
    let mut writing = pieces.writing(over.timer.clone());
    spawn_local(apart(async move {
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
    }));
    Ok(answer)
}

/// The answer `response` begins, its body the readable end of a pipe
/// `over` makes, and what writes to the other.
fn piped<T, P>(
    over: &Over<T, P>,
    response: Answer,
) -> Result<(WritableStreamDefaultWriter, Response), JsValue>
where
    P: Piping,
{
    let length = response.headers().get(CONTENT_LENGTH);
    let length = length.and_then(|length| length.to_str().ok()?.parse::<u64>().ok());
    let pipe = over.pipe.pipe(length)?;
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

/// Reads `body` into `taken` by `timer` within `within`, the time the
/// application reads a body in.
///
/// # Errors
///
/// [`Unread::Broken`] where the body broke off, and [`Unread::Late`] where
/// it was still coming once the time was over, whose reader is cancelled so
/// that the runtime lets the client's stream go.
async fn read_within(
    timer: &impl Timer,
    within: Duration,
    body: &ReadableStream,
    taken: &mut Taken,
) -> Result<(), Unread> {
    let reader: ReadableStreamDefaultReader = body.get_reader().unchecked_into();
    match first(read(&reader, taken), timer.sleep(within)).await {
        Raced::One(Ok(())) => Ok(()),
        Raced::One(Err(_)) => Err(Unread::Broken),
        Raced::Other(()) => {
            let _cancelled = JsFuture::from(reader.cancel()).await;
            Err(Unread::Late)
        }
    }
}

/// Reads from `reader` into `taken`, chunk by chunk, until the body ends or
/// `taken` holds the byte past the application's limit, when the rest is
/// let go.
///
/// Each chunk is measured before it is copied, so a body far past the
/// limit costs no more than the limit and its one byte.
async fn read(reader: &ReadableStreamDefaultReader, taken: &mut Taken) -> Result<(), JsValue> {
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
///
/// A body the application packed is marked so, by `encodeBody: "manual"`,
/// which a Worker's runtime reads as told that it is packed, and packs it no
/// more; every other runtime reads no such member.
///
/// # Errors
///
/// What the runtime threw as it was made.
pub fn init(sent: &Sent) -> Result<ResponseInit, JsValue> {
    let headers = Headers::new()?;
    for (name, value) in sent.texts() {
        headers.append(name, &value)?;
    }
    let init = ResponseInit::new();
    init.set_status(sent.status);
    init.set_headers(&headers);
    if is_packed(sent) {
        Reflect::set(&init, &"encodeBody".into(), &"manual".into())?;
    }
    Ok(init)
}

/// The runtime's response of `sent`.
///
/// # Errors
///
/// What the runtime threw as it was made.
pub fn respond(sent: &Sent) -> Answered {
    let init = init(sent)?;
    let Some(body) = &sent.body else {
        return Response::new_with_opt_str_and_init(None, &init);
    };
    let body = Uint8Array::from(body.as_slice());
    Response::new_with_opt_js_u8_array_and_init(Some(&body), &init)
}

/// Waits on the runtime's timer until the instant of `wake`, and then fires
/// its job: what a host does with a job an answer woke where it has nothing
/// to leave it to, within the time the runtime keeps it going for the
/// request, as its `waitUntil` does. A job that failed is a line of the
/// host's, as the application logged what failed.
///
/// It answers the job that one wakes in its turn, where it wakes one, which the
/// host wakes alike. A job whose instant has passed is fired at once, for now.
pub async fn woke<T, P>(over: &Over<T, P>, app: &dyn Answering, wake: &Wake) -> Option<Wake>
where
    T: Timer + Clone + Send + Sync + 'static,
    P: Piping,
{
    let now = || SystemTime::try_from(SystemClock.now()).unwrap_or(SystemTime::UNIX_EPOCH);
    let due = wake.fires_at(now());
    // A runtime's timer goes for 24 days at most, and one may go off a moment
    // early, so the clock is read again after each wait.
    while let Ok(left) = due.duration_since(now())
        && !left.is_zero()
    {
        over.timer.sleep(left).await;
    }
    match app.fire(wake.job(), due).await {
        Ok(next) => next,
        Err(failed) => {
            over.voice
                .said(Some(app), format_args!("a job that was woken: {failed}"));
            None
        }
    }
}
