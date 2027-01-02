//! What the runtime's events are handed to: a request, a cron trigger's
//! firing, a batch of messages, a run of a workflow's instance, and the
//! calls of the Durable Object, each in a file of its own, and here what they
//! share. It compiles only for a Worker, and is proved by the example Worker,
//! which tests/workerd.mjs serves in workerd.

mod fetch;
mod held;
mod queue;
mod scheduled;
mod workflow;

use std::rc::Rc;
use std::sync::PoisonError;

use http::header::{CONNECTION, SEC_WEBSOCKET_ACCEPT, UPGRADE};
use http::request::Parts;
use js_sys::BigInt;
use lunarlight_apart::{apart, apart_in_object};
use lunarlight_http::isomorphic;
use lunarlight_moth::handover::HandoverError;
use lunarlight_moth::{Accepted, Events, Lasting, Response as Answer, Then, Wake};
use lunarlight_moth_fetch_handler::{Admits, Answered, Carried, Over, respond, woke};
use lunarlight_secret::SecretText;
use send_wrapper::SendWrapper;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{future_to_promise, spawn_local};
use worker::web_sys::{Headers, Request, Response, ResponseInit, TransformStream};
use worker::worker_sys::ext::ResponseInitExt;
use worker::worker_sys::{Context, FixedLengthStream, WebSocketPair};

use crate::pure::application::Application;
use crate::pure::incoming::trusted;
use crate::pure::unserved::Unserved;
use crate::wasm::console::{VOICE, said};
use crate::wasm::host::Host;
use crate::wasm::timer::WorkersTimer;

pub use self::fetch::fetch;
pub use self::held::Held;
pub use self::queue::queue;
pub use self::scheduled::scheduled;
pub use self::workflow::workflow;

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

/// Does the work the application of `host` does once it has answered, as
/// [`worked`] says, as all that is held: the platform may evict an isolate once
/// its events are done.
fn afterwards(host: &Rc<Host>, kept: &Kept) {
    let (host, again) = (Rc::clone(host), kept.again());
    kept.until(async move { worked(&host, &again).await });
}

/// The head of `request`, as the `http` crate holds one, its client the
/// one Cloudflare's edge names.
fn head_of(request: &Request) -> Result<Parts, HandoverError> {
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
