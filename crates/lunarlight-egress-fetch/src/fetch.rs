//! Requests sent with `fetch`.

use std::future::Future;

use js_sys::{Array, Error, Function, Object, Promise, Reflect, Uint8Array};
use lunarlight_egress::{Egress, HostedError, Policy, Timed, Timeout, as_judged, timer_millis};
use lunarlight_http::{
    BodyPieces, Headers, Http, HttpError, Request, Response, ShownHeaders, Streamed, StreamedHttp,
    UnansweredKind,
};
use lunarlight_secret::SecretText;
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

use crate::limits::{unsendable, without_url};
use crate::timer::FetchTimer;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = AbortController)]
    type Aborter;

    #[wasm_bindgen(constructor, js_class = "AbortController")]
    fn new() -> Aborter;

    #[wasm_bindgen(method, getter)]
    fn signal(this: &Aborter) -> Limit;

    #[wasm_bindgen(method)]
    fn abort(this: &Aborter);

    #[wasm_bindgen(js_name = AbortSignal)]
    type Limit;

    #[wasm_bindgen(method, getter)]
    fn reason(this: &Limit) -> JsValue;

    /// `then` is any function, of whatever arity it was bound down to.
    #[wasm_bindgen(js_name = setTimeout)]
    fn set_timeout(then: &JsValue, milliseconds: i32) -> JsValue;

    #[wasm_bindgen(js_name = clearTimeout)]
    fn clear_timeout(timer: &JsValue);

    #[wasm_bindgen(js_name = Request)]
    type Asked;

    #[wasm_bindgen(constructor, js_class = "Request", catch)]
    fn new(url: &str, with: &JsValue) -> Result<Asked, JsValue>;

    #[wasm_bindgen(method, getter)]
    fn url(this: &Asked) -> String;

    #[wasm_bindgen(js_name = Response)]
    type Answered;

    #[wasm_bindgen(catch)]
    async fn fetch(asked: &Asked) -> Result<Answered, JsValue>;

    #[wasm_bindgen(method, getter)]
    fn status(this: &Answered) -> u16;

    #[wasm_bindgen(method, getter)]
    fn headers(this: &Answered) -> JsValue;

    #[wasm_bindgen(method, getter)]
    fn body(this: &Answered) -> Option<Stream>;

    #[wasm_bindgen(js_name = ReadableStream)]
    type Stream;

    #[wasm_bindgen(method, js_name = getReader)]
    fn reader(this: &Stream) -> Reader;

    #[wasm_bindgen(js_name = ReadableStreamDefaultReader)]
    type Reader;

    /// The next part, as the promise of it, which is kept where whoever
    /// waited gives up: the part it comes to is out of the stream by then.
    #[wasm_bindgen(method)]
    fn read(this: &Reader) -> Promise;

    type Part;

    #[wasm_bindgen(method, getter)]
    fn value(this: &Part) -> Option<Uint8Array>;
}

/// [`Http`] and [`StreamedHttp`] over the `fetch` of the host this runs in, or over one it was
/// handed.
///
/// It is made by [`client`] and [`client_through`] alone, behind the policy:
/// `fetch` goes wherever a URL leads, and there is nothing on a request it
/// could be held to.
#[derive(Debug, Clone)]
pub struct FetchHttp {
    idle: Timeout,
    total: Option<Timeout>,
    /// The `fetch` it sends through where it was handed one, and the host's
    /// own otherwise. The host runs one thread, which the function is never
    /// sent from.
    through: Option<SendWrapper<Function>>,
    /// The headers of an answer that are shown where it is printed.
    shown: ShownHeaders,
}

/// A client that sends what `policy` allows, as far as `fetch` can keep it.
///
/// `Policy::STANDARD.outward(Outward::NamesUnchecked)` is the one for URLs
/// that anybody else may choose. A name that leads inward is not caught under it.
///
/// # Errors
///
/// When the policy asks what `fetch` cannot keep, as [`HostedError`] says. The
/// standard policy does, because it has names checked.
pub fn client(policy: Policy) -> Result<Egress<FetchHttp, Timed<FetchTimer>>, HostedError> {
    let http = FetchHttp {
        idle: policy.idle,
        total: policy.total,
        through: None,
        shown: policy.shown.clone(),
    };
    Egress::hosted_on(http, FetchTimer, policy)
}

/// The same client, sending through `fetch`: a function that takes a
/// `Request` and answers a `Response`, or a promise of one, as the host's
/// own `fetch` does. A host that hands its ports in, rather than have them
/// found by name, hands this one in so; a test hands in one of its own.
///
/// `fetch` is held to the policy as the host's is: it is handed only what
/// the policy let through, and the URL it is handed is judged again.
///
/// # Errors
///
/// When the policy asks what `fetch` cannot keep, as [`HostedError`] says.
pub fn client_through(
    policy: Policy,
    fetch: Function,
) -> Result<Egress<FetchHttp, Timed<FetchTimer>>, HostedError> {
    let http = FetchHttp {
        idle: policy.idle,
        total: policy.total,
        through: Some(SendWrapper::new(fetch)),
        shown: policy.shown.clone(),
    };
    Egress::hosted_on(http, FetchTimer, policy)
}

/// The whole of what is streamed, so that one path sends both.
impl Http for FetchHttp {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        self.stream(request).await?.whole().await
    }
}

impl StreamedHttp for FetchHttp {
    /// The future is made and awaited on one thread, which in a Worker is the
    /// only one there is. That makes it `Send`, as the port asks, although the
    /// JavaScript values in it are not.
    fn stream(&self, request: Request) -> impl Future<Output = Result<Streamed, HttpError>> + Send {
        let (idle, total) = (self.idle, self.total);
        let through = self.through.as_deref().cloned();
        let shown = self.shown.clone();
        SendWrapper::new(async move { sent(request, idle, total, through.as_ref(), &shown).await })
    }
}

/// What `request` is answered with, where `fetch` can send it, its body
/// still to be read, within `total` where there is one, and with nothing
/// coming back for no more than `idle`; sent through `through` where it is
/// handed one, and through the host's own `fetch` otherwise. The headers of
/// the answer that are shown are those of `shown`.
pub(crate) async fn sent(
    request: Request,
    idle: Timeout,
    total: Option<Timeout>,
    through: Option<&Function>,
    shown: &ShownHeaders,
) -> Result<Streamed, HttpError> {
    if let Some(refused) = unsendable(&request) {
        return Err(refused);
    }
    exchange(
        &request,
        timer_millis(idle),
        total.map(timer_millis),
        through,
        shown,
    )
    .await
    .map_err(|(unanswered, why)| HttpError::new(unanswered, &request.url, why))
}

/// The timers a request is given up on by, which abort it through one
/// signal: one for the whole, where the policy has a total, and one for the
/// idle, set again each time something comes back. `fetch` has no clock
/// between two parts of an answer, so this is it. Each aborts with why it
/// went off, so the signal tells which one did.
struct Timers {
    aborter: Aborter,
    /// The aborter's `abort`, bound to it and to why the idle ran out, as
    /// the idle's timer calls it.
    abort: JsValue,
    idle: i32,
    whole: Option<JsValue>,
    quiet: JsValue,
    /// Whether the request came to its end, answered or failed.
    ended: bool,
}

impl Timers {
    /// The timers of a request that may take `total` milliseconds, where
    /// there is a total, and `idle` with nothing coming back, both set from
    /// now.
    fn set(idle: i32, total: Option<i32>) -> Result<Self, JsValue> {
        let aborter = Aborter::new();
        let abort = Reflect::get(&aborter, &"abort".into())?.dyn_into::<Function>()?;
        let whole = total.map(|total| {
            let abort = abort.bind1(&aborter, &Policy::TOTAL_PASSED.into());
            set_timeout(&abort, total)
        });
        let abort = abort.bind1(&aborter, &Policy::IDLE_PASSED.into()).into();
        Ok(Self {
            whole,
            quiet: set_timeout(&abort, idle),
            aborter,
            abort,
            idle,
            ended: false,
        })
    }

    /// Sets the idle's timer, from now.
    fn listen(&mut self) {
        clear_timeout(&self.quiet);
        self.quiet = set_timeout(&self.abort, self.idle);
    }

    /// Lets the idle be while nothing is waited for: what reads a body may
    /// take longer over a part than the next one takes to come.
    fn rest(&self) {
        clear_timeout(&self.quiet);
    }

    /// Why the request was given up on, where either timer went off: what
    /// that timer aborted with, which a signal holds once it is aborted and
    /// not before.
    fn ran_out(&self) -> Option<String> {
        self.aborter.signal().reason().as_string()
    }
}

/// A request that has ended leaves no timer behind to go off, and one given
/// up on before its end, as a deadline over the whole gives one up, is
/// aborted: the host would send and read it on otherwise.
impl Drop for Timers {
    fn drop(&mut self) {
        if !self.ended {
            self.aborter.abort();
        }
        if let Some(whole) = &self.whole {
            clear_timeout(whole);
        }
        clear_timeout(&self.quiet);
    }
}

/// The idle's timer, set while this is held.
struct Listening<'t>(&'t mut Timers);

impl<'t> Listening<'t> {
    fn to(timers: &'t mut Timers) -> Self {
        timers.listen();
        Self(timers)
    }
}

impl Drop for Listening<'_> {
    fn drop(&mut self) {
        self.0.rest();
    }
}

/// How far a request got, and why no further.
type Failure = (UnansweredKind, String);

/// Why a request whose answer, or a part of it, was `thrown` in place of
/// went no further, without `url`, which the host may quote.
///
/// `fetch` does not say whether it connected, so a request it failed on may
/// have been acted on.
fn ended(thrown: &JsValue, timers: &Timers, url: &str) -> Failure {
    if let Some(why) = timers.ran_out() {
        return (UnansweredKind::TimedOut, why);
    }
    let said = thrown.dyn_ref::<Error>();
    let said = said.map(|error| String::from(error.message()));
    let said = without_url(&said.unwrap_or_default(), url);
    (UnansweredKind::Broken, said)
}

/// What `request`, which may be sent, is answered with, within `total`
/// milliseconds where there is a total, and with nothing coming back for no
/// more than `idle`, through `through` where there is one, its headers held
/// as `shown` shows them.
async fn exchange(
    request: &Request,
    idle: i32,
    total: Option<i32>,
    through: Option<&Function>,
    shown: &ShownHeaders,
) -> Result<Streamed, Failure> {
    let unsent = |_| {
        let why = "its URL or one of its headers cannot be sent";
        (UnansweredKind::Refused, why.to_owned())
    };
    let mut timers = Timers::set(idle, total).map_err(|_| {
        let why = "this host gives no way to give a request up";
        (UnansweredKind::Refused, why.to_owned())
    })?;
    // What the host says of a request it does not take quotes the header it
    // stumbled on, which may hold a credential.
    let asked = asked(request, &timers.aborter.signal()).map_err(unsent)?;
    // `fetch` reads the URL again, by a reader of the host's: what it
    // reads as leading elsewhere than the policy judged is not sent.
    as_judged(&request.url.expose(), asked.url())
        .map_err(|why| (UnansweredKind::Refused, why.to_owned()))?;
    let url = asked.url();
    let listening = Listening::to(&mut timers);
    let answer = answered(&asked, through).await;
    drop(listening);
    let answer = answer.map_err(|thrown| {
        timers.ended = true;
        ended(&thrown, &timers, &url)
    })?;
    let headers = Array::from(&answer.headers());
    let headers = headers.iter().filter_map(|pair| {
        let pair = Array::from(&pair);
        Some((pair.get(0).as_string()?, pair.get(1).as_string()?))
    });
    let head = Response::new(
        answer.status(),
        Headers::received_showing(headers, shown),
        Vec::new(),
    )
    .within(request.reads());
    match answer.body() {
        Some(body) if request.method.answered_with_body() => {
            let arriving = Arriving {
                reader: body.reader(),
                reading: None,
                part: None,
                timers,
                spelled: url,
                url: request.url.clone(),
            };
            Ok(Streamed::new(head, Pieces(SendWrapper::new(arriving))))
        }
        _ => {
            timers.ended = true;
            Ok(Streamed::bare(head))
        }
    }
}

/// `request` as `fetch` takes one. A redirect is the answer: whether it is
/// followed is for what checks the next host.
fn asked(request: &Request, limit: &Limit) -> Result<Asked, JsValue> {
    let headers: Array = request
        .headers
        .iter()
        .map(|(name, value)| Array::of2(&name.into(), &value.expose().as_str().into()))
        .collect();
    let body = match request.body.as_slice() {
        [] => JsValue::UNDEFINED,
        body => Uint8Array::from(body).into(),
    };
    let with = Object::new();
    for (name, value) in [
        ("method", request.method.as_str().into()),
        ("headers", headers.into()),
        ("body", body),
        ("redirect", "manual".into()),
        ("signal", limit.into()),
    ] {
        Reflect::set(&with, &name.into(), &value)?;
    }
    Asked::new(&request.url.expose(), &with)
}

/// What the host answers `asked` with, its head there and its body still to
/// come.
async fn answered(asked: &Asked, through: Option<&Function>) -> Result<Answered, JsValue> {
    match through {
        // What a function answers is read as a promise of it, so a `fetch`
        // that answers at once is taken as one that answers later; and as a
        // `Response`, as the host's own is, whatever it was made by.
        Some(fetch) => {
            let answer = Promise::resolve(&fetch.call1(&JsValue::UNDEFINED, asked)?);
            Ok(JsFuture::from(answer).await?.unchecked_into::<Answered>())
        }
        None => fetch(asked).await,
    }
}

/// The most of a part that is copied in at once. A host may hand a whole
/// body over as one part, and what is past the most that is read is not
/// copied.
const MOST_PIECE: u32 = 65_536;

/// A body as `fetch` hands it over. Its request is aborted where it is
/// dropped before its end, so what is left of it is given up. A length
/// announced with a coding is none, as `fetch` hands over the body it
/// decoded.
struct Arriving {
    reader: Reader,
    /// A part asked for and not yet handed over, kept where whoever waited
    /// for it gave up.
    reading: Option<JsFuture>,
    /// What is left of the part that came last, and where it is left off.
    part: Option<(Uint8Array, u32)>,
    timers: Timers,
    /// The URL as the host spells it, which a failure may quote.
    spelled: String,
    url: SecretText,
}

impl Arriving {
    /// The next piece of the body.
    async fn piece(&mut self) -> Result<Option<Vec<u8>>, JsValue> {
        loop {
            if let Some((part, at)) = self.part.take() {
                let to = at.saturating_add(MOST_PIECE).min(part.length());
                let piece = part.subarray(at, to).to_vec();
                if to < part.length() {
                    self.part = Some((part, to));
                }
                return Ok(Some(piece));
            }
            let _listening = Listening::to(&mut self.timers);
            let reader = &self.reader;
            let reading = self
                .reading
                .get_or_insert_with(|| JsFuture::from(reader.read()));
            let read = reading.await;
            self.reading = None;
            match read?.unchecked_into::<Part>().value() {
                Some(part) => self.part = Some((part, 0)),
                None => return Ok(None),
            }
        }
    }
}

/// An [`Arriving`] on the one thread its JavaScript values are of, as the
/// future that asked for it is.
struct Pieces(SendWrapper<Arriving>);

impl BodyPieces for Pieces {
    fn piece(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, HttpError>> + Send {
        SendWrapper::new(async move {
            let arriving = &mut *self.0;
            let piece = arriving.piece().await;
            // Ended or failed, the request has nothing left to abort.
            arriving.timers.ended = !matches!(piece, Ok(Some(_)));
            piece.map_err(|thrown| {
                let (unanswered, why) = ended(&thrown, &arriving.timers, &arriving.spelled);
                HttpError::new(unanswered, &arriving.url, why)
            })
        })
    }
}
