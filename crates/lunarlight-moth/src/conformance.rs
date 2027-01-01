//! The application every host is held to by the shared suite of
//! `vectors/moth/hosts/`.
//!
//! An application that runs on every host is a thing tested, not hoped
//! for: each host serves this one application, in the test's process
//! through [`TestHost`](crate::TestHost), natively, in `workerd`, in Spin,
//! in Viceroy and in Lambda's runtime interface emulator, and the suite asks
//! each the same requests and holds each to the same answers. The
//! application is written once, here, so that no host serves a copy of its
//! own that drifts from the others'.
//!
//! A host outside this repository is held to it alike. Its test serves this
//! application and hands its script [`SUITE`], the suite's own script, which
//! imports what asks each case, says each answer that was another, and starts
//! a host on a free port:
//!
//! ```js
//! // tests/conformance.mjs, run as `node conformance.mjs "$SUITE"`
//! const suite = await import(pathToFileURL(process.argv[2]));
//! const send = suite.overHttp(port);
//! await suite.listening(send);
//! suite.said(await suite.conform(send, { clients: false, leave: false }));
//! ```
//!
//! The options of `conform` say what a host has not: `unwinds`, `packs`,
//! `streams`, `holds`, `files`, `clients`, for one that is told no address of a
//! request's client, and `leave`. A case that needs what a host has not is
//! not asked of it. It is asked instead what a host without it answers, where
//! the suite says.
//!
//! A host that runs a job an answer wakes serves [`waking`] too, and asks
//! `waking(send, log)` of the suite, which answers what of it did not run at
//! its instant. One that waits for no instant says so in its documentation,
//! and logs so through [`App::unwoken`].
//!
//! What it answers:
//!
//! - `GET /hello`, `hello`; a `HEAD` of it answered by its `GET`, and
//!   any other method `405`.
//! - `GET /items/{id}`, the `id` the path names.
//! - `POST /echo`, the body it was sent, of at most [`MOST_BODY`] bytes.
//! - `GET /peer`, `known` where its host put the client beside the
//!   request, and `unknown` where it did not.
//! - `GET /client`, the client's address: loopback's, or the one a
//!   `Forwarded` names, as it trusts a proxy on this machine to name one.
//! - `GET /limited`, `counted`, to [`BURST`] requests of one client a
//!   minute, and `429` past them: the limit holds the client by the
//!   [`Peer`] its host names, or that proxy does, and holds no other route.
//!   Its answers say what is left.
//! - `GET /page`, the nonce of its answer, as `text/html`; and `GET
//!   /framed`, `framed`, which a page of its own origin may frame, and no
//!   page may frame any other answer.
//! - `GET /retired`, `retired`, which is deprecated since 2026, goes in
//!   2100, and is followed by `/hello`.
//! - `GET /kept`, `kept`, which any cache may keep a minute, of the version
//!   `"v1"`: `304` to whoever holds it, and `412` to who asks for another.
//! - `GET /long`, a line sixty-four times over, long enough to be packed for
//!   a client that reads gzip, of the version `"v1"`; `GET /own`, the same,
//!   which its handler says is never to be.
//! - `GET /greeting`, `welcome`, which sets a cookie, and so is kept by no
//!   cache that several clients share, though it says otherwise.
//! - `POST /receipts`, `201` and `receipt for` with the body it was sent,
//!   carried out once for each `Idempotency-Key` of a client's, by the
//!   [`Peer`] too. Its answer sets a cookie, which one given again leaves
//!   out: that is how a client tells the two apart.
//! - Where [`streaming`] added them, for a host that streams bodies: `POST
//!   /measured`, how many bytes it was sent, read piece by piece, at most
//!   [`MOST_STREAMED`]; `POST /copied`, what it was sent, each piece as it
//!   comes; `GET /numbers`, one to three, a line each, written so; `GET
//!   /sized`, the same, its length said in its head; and `GET /large`,
//!   [`LARGE`] bytes, for a client that takes none of them.
//! - Where [`waking`] added them, for a host that fires a job an answer
//!   wakes: `POST /wake`, `woken`, which wakes the job `tick` at the instant
//!   its query's `at` names, in whole milliseconds since the epoch, as
//!   JavaScript counts one; and `POST /wake/chime`, the same of the job
//!   `chime`, which writes `chimed` and wakes `tick` in its turn. `tick` writes `ticked` as it runs, and the work
//!   after the answer it ran beside writes `after the tick`: before it ran
//!   there is no work after an answer, so a host that does the work after a
//!   job an answer woke is told apart from one that leaves it.
//! - Where [`later`] added them, as every host's test does: `POST /later`,
//!   `left`, which leaves a piece of work to be done once it is answered;
//!   and `POST /later/twice`, which asks for two places where [`PLACES`]
//!   holds one, and is answered `503` as `busy`, with a `Retry-After`.
//!   `POST /later/panicked` leaves a piece that panics, and
//!   `GET /later/told` answers why it was told it is not done, `panicked`,
//!   or `nothing` until it is: a host whose process unwinds is asked both.
//! - Where [`holding`] added them, for a host that holds a connection open:
//!   `GET /ticks`, a stream of the events `one`, `two` and `three`; and `GET
//!   /talk`, a WebSocket that says back each text it is told.
//! - `GET /panicking`, which panics, on a host whose process unwinds.
//! - `GET /staff`, `desk`, and `GET /staff/{name}`, the `name` the path
//!   names: the routes of a group, behind its guard, which hides them,
//!   `404`, from a request that carries no `x-staff`. The group's
//!   middleware answers one that carries `x-leave` with `409` and `on
//!   leave`, once the guard let it past.
//!
//! - `GET /noted`, the `note` its query names; without one, the
//!   application writes the refusal itself, `400` and `a note is missing`,
//!   and any other refusal is a problem document's.
//! - Any method of a path under `/elsewhere/`, which no route matches: its
//!   fallback answers with the method, the rest of the path and how many
//!   bytes of a body it was sent, and refuses every other path no route
//!   matches, `404`.
//!
//! It asks who sent a request before it looks for a route: one that carries
//! `x-stranger` is told `401` and `who are you?`, whatever it asks for, but
//! at `/greeting`, which anyone may see.
//!
//! Its middleware answers a request that carries `x-closed` with `410`
//! and `closed`, in its handler's place, the fallback's among them.
//!
//! Its guards: it listens at port 80 on this machine alone, so a request
//! whose `Host` is `localhost` is let in and one that names another host is
//! `misdirected`; and its CORS lets in a page of every origin, which may
//! send a `PUT` and the header `x-note` besides what every page may, and
//! read the answer's `x-request-id`.

use std::hint::black_box;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use http::header::{CACHE_CONTROL, CONTENT_TYPE, SET_COOKIE};
use http::request::Parts;
use http::{HeaderName, HeaderValue, Method, Request, StatusCode};
use lunarlight_clock::Clock;
use lunarlight_http::proxy::Forwarding;
use lunarlight_http::{CacheControl, Listening, Nonce, Retirement, SecurityHeaders};
use lunarlight_rand::Random;
use lunarlight_store::{Kv, Limit, Limiter, Once, Rate};

use crate::{
    Admission, Answer, AnswerStream, Answered, App, Before, Body, BodyFault, BodyStream, Cors,
    Extract, Fails, File, FileAsked, Group, Idempotent, Incoming, Later, Leave, Limits, Need,
    Packed, Path, Peer, Pieces, Query, RateLimits, Refusal, Response, RouteError, StreamBounds,
    TrustedProxies, Undone, Wiring, before_fn,
};

/// The path of the script that asks a host the shared suite, in the checkout
/// this crate was built from, for a host's own test to hand its script.
///
/// It is there where the crate is taken from the repository, by a path or by
/// `git`, as the suite's cases are the repository's: a crate taken from a
/// registry holds neither.
pub const SUITE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/hosts.mjs");

/// The most bytes of a body it reads.
pub const MOST_BODY: usize = 16;

/// The most bytes of a body it reads piece by piece.
pub const MOST_STREAMED: u64 = 64;

/// How many bytes `GET /large` answers with, the most of an answer it writes
/// piece by piece: more than whatever lies between a host and a client that
/// reads nothing holds.
pub const LARGE: u64 = 16 << 20;

/// How long an answer it writes piece by piece may take, which a client that
/// reads nothing of `GET /large` is held to.
pub const WRITTEN_WITHIN: Duration = Duration::from_secs(5);

/// How long a body may take to arrive, read whole or piece by piece, unless
/// the host's test asks for less with [`reading_within`].
pub const READ_WITHIN: Duration = Duration::from_secs(60);

/// How many requests to `GET /limited` one client may send a minute.
pub const BURST: u32 = 2;

/// How many pieces of work its handlers may leave and not yet have done,
/// where [`later`] added them.
pub const PLACES: NonZeroUsize = NonZeroUsize::MIN;

/// The port it listens at, which a `Host` with no port names.
const PORT: u16 = 80;

/// The application, its rate limit kept through `limiter`, and the keys of
/// its receipts through `once`.
///
/// A host whose store must be laid out before it is used adds that as a
/// start step of the application this answers.
///
/// # Errors
///
/// [`RouteError`] where a route or its fallback cannot be added, which none
/// of them is.
pub fn application<K, C, S, T, R>(
    limiter: Limiter<K, C>,
    once: Once<S, T, R>,
) -> Result<App<()>, RouteError>
where
    K: Kv + Send + 'static,
    C: Clock + Send + 'static,
    S: Kv + Send + 'static,
    T: Clock + Send + 'static,
    R: Random + Send + 'static,
{
    reading_within(limiter, once, READ_WITHIN)
}

/// The same application, a body given `within` to arrive rather than
/// [`READ_WITHIN`]: for a host's test of a body that trickles in past that
/// time, which then ends soon.
///
/// # Errors
///
/// As [`application`].
pub fn reading_within<K, C, S, T, R>(
    limiter: Limiter<K, C>,
    once: Once<S, T, R>,
    within: Duration,
) -> Result<App<()>, RouteError>
where
    K: Kv + Send + 'static,
    C: Clock + Send + 'static,
    S: Kv + Send + 'static,
    T: Clock + Send + 'static,
    R: Random + Send + 'static,
{
    let per_client = Limit::new(
        "per-client",
        Rate::every(Duration::from_secs(60)).burst(BURST),
    );
    let limits = RateLimits::new(limiter).limit(per_client, Fails::Closed, limited);
    let cors = Cors::any()
        .methods([Method::PUT])
        .headers([HeaderName::from_static("x-note")])
        .exposed([HeaderName::from_static("x-request-id")]);
    // Each is a range as it is written, and neither is every address, so
    // both are trusted; the vectors hold that they are.
    let here = ["127.0.0.0/8", "::1/128"].into_iter();
    let here = here.filter_map(|range| range.parse().ok());
    let here = TrustedProxies::new(Forwarding::Forwarded, here);
    let app = here.into_iter().fold(App::new(()), App::trusting);
    let framed = SecurityHeaders::strict().framed_by_own_pages();
    let office = Group::new("/staff")
        .guard(staff)
        .before(before_fn(on_leave));
    let of_whom = |peer: Option<Peer>| peer.map(Peer::subject);
    let receipts = Group::new("/receipts").idempotent(Idempotent::new(once, of_whom));
    app.listening(Listening::here(PORT))
        .cors(cors)
        .rate_limits(limits)
        .limits(
            Limits::new()
                .body(MOST_BODY)
                .reading(StreamBounds::new(MOST_STREAMED, within))
                .writing(StreamBounds::new(LARGE, WRITTEN_WITHIN)),
        )
        .admitting(Acquaintances)
        .admitting_first::<Acquaintance>(&["/greeting"])?
        .before(Closed)
        .refusals(written)
        .get("/hello", hello)?
        .get("/items/{id}", item)?
        .post("/echo", echo)?
        .get("/peer", peer)?
        .get("/client", client)?
        .get("/page", page)?
        .get("/kept", kept)?
        .get("/long", long)?
        .get("/own", own)?
        .get("/greeting", greeting)?
        .get("/panicking", || async {
            panicking::panicking(black_box(false))
        })?
        .get("/limited", counted)?
        .get("/noted", noted)?
        .fallback(elsewhere)?
        .group(office, |app| app.get("", desk)?.get("/{name}", member))?
        .group(Group::new("/framed").security_headers(framed), |app| {
            app.get("", || async { "framed" })
        })?
        .group(receipts, |app| app.post("", receipt))?
        .group(retiring(), |app| app.get("", || async { "retired" }))
}

/// `app`, that of [`application`], with the routes of a host that reads a
/// body, and answers with one, piece by piece. A host that does neither starts
/// no application that has them, and serves it without.
///
/// # Errors
///
/// [`RouteError`] where one cannot be added, which none of them is.
pub fn streaming(app: App<()>) -> Result<App<()>, RouteError> {
    app.post("/measured", measured)?
        .post("/copied", copied)?
        .get("/numbers", numbers)?
        .get("/sized", sized)?
        .get("/large", large)
}

/// `app`, with a stream of events and a socket: for a host that holds a
/// connection open past its answer. It is added last, as what it answers is
/// an application that holds one.
///
/// # Errors
///
/// [`RouteError`] where one cannot be added, which none of them is.
#[cfg(all(feature = "sse", feature = "socket"))]
pub fn holding<K: crate::Hold>(app: App<(), K>) -> Result<App<(), crate::Held>, RouteError> {
    app.events("/ticks", held::ticks)?
        .socket("/talk", held::talk)
}

/// `app`, its handlers' work after their answers held to [`PLACES`], with
/// the route that leaves a piece of it and the one that finds no place.
/// Every host does the work after an answer, so every host's test adds
/// them, and none writes a copy of its own.
///
/// # Errors
///
/// [`RouteError`] where one cannot be added, which none of them is.
pub fn later(app: App<()>) -> Result<App<()>, RouteError> {
    let told = Told::default();
    let telling = Arc::clone(&told);
    app.later(Later::new(PLACES))
        .post("/later", left)?
        .post("/later/twice", twice)?
        .post("/later/panicked", move |leave: Leave| {
            std::future::ready(failing(&leave, Arc::clone(&telling)))
        })?
        .get("/later/told", move || {
            let why = *told.lock().unwrap_or_else(PoisonError::into_inner);
            std::future::ready(why.map_or("nothing", Undone::kind))
        })
}

/// Why the piece of work that panics was told it is not done, once it was.
type Told = Arc<Mutex<Option<Undone>>>;

/// Leaves a piece of work that panics, and writes into `told` why it was not
/// done.
fn failing(leave: &Leave, told: Told) -> Result<&'static str, Refusal> {
    let work = async {
        panicking::panicking(black_box(false));
    };
    leave
        .place()?
        .leave("conformance", work, move |why| async move {
            *told.lock().unwrap_or_else(PoisonError::into_inner) = Some(why);
        });
    Ok("left")
}

/// Leaves a piece of work, which is done at once.
async fn left(leave: Leave) -> Result<&'static str, Refusal> {
    leave.place()?.leave("conformance", async {}, |_| async {});
    Ok("left")
}

/// Asks for two places at once, which its bound has not.
async fn twice(leave: Leave) -> Result<&'static str, Refusal> {
    let first = leave.place()?;
    let second = leave.place();
    drop(first);
    Ok(second.map(|_| "two places")?)
}

/// How many bytes its body has, none of them kept.
async fn measured(mut body: BodyStream) -> Result<String, BodyFault> {
    while body.piece().await?.is_some() {}
    Ok(format!("{} bytes", body.read()))
}

/// Its body, each piece sent back before the next is read.
async fn copied(mut body: BodyStream, answer: AnswerStream) -> Pieces {
    answer.produced(1, |mut writer| async move {
        while let Some(piece) = body.piece().await? {
            writer.send(piece).await?;
        }
        writer.end()
    })
}

/// One to three, a line each.
async fn numbers(answer: AnswerStream) -> Pieces {
    let numbers = answer.produced(1, |mut writer| async move {
        for number in 1..=3 {
            writer.send(format!("{number}\n")).await?;
        }
        writer.end()
    });
    numbers.media(HeaderValue::from_static("text/plain; charset=utf-8"))
}

/// The same lines, and how many bytes they are.
async fn sized(answer: AnswerStream) -> Pieces {
    let numbers = answer.sized(1, 6, |mut writer| async move {
        writer.send("1\n2\n3\n").await?;
        writer.end()
    });
    numbers.media(HeaderValue::from_static("text/plain; charset=utf-8"))
}

/// [`LARGE`] bytes, a mebibyte at a time.
async fn large(answer: AnswerStream) -> Pieces {
    answer.sized(1, LARGE, |mut writer| async move {
        for _ in 0..16 {
            writer.send(vec![b'a'; 1 << 20]).await?;
        }
        writer.end()
    })
}

/// The group of the one route that is going. What it says is a retirement
/// as it is written, so it is always said.
fn retiring() -> Group {
    let going = Retirement::read("2026-06-30T00:00:00Z", Some("2100-01-01T00:00:00Z"));
    let going = going.and_then(|going| going.followed_by("/hello"));
    let group = Group::new("/retired");
    going.into_iter().fold(group, Group::retired)
}

/// The middleware of the group `/staff`: a request that carries `x-leave`
/// is answered `409` in its handler's place.
fn on_leave(request: &mut Parts) -> Result<(), Answered> {
    if request.headers.contains_key("x-leave") {
        Err((StatusCode::CONFLICT, "on leave").answer())
    } else {
        Ok(())
    }
}

/// The application's admission: whoever sends no `x-stranger` is known.
struct Acquaintances;

impl Admission for Acquaintances {
    fn admit(&self, request: &mut Parts) -> impl Future<Output = ()> + Send {
        if !request.headers.contains_key("x-stranger") {
            request.extensions.insert(Acquaintance);
        }
        std::future::ready(())
    }
}

/// That whoever sent a request is known.
#[derive(Clone)]
struct Acquaintance;

impl<C> Extract<C> for Acquaintance {
    type Refused = (StatusCode, &'static str);

    fn wiring() -> Wiring {
        Wiring::of(Need::admission::<Acquaintances>(
            "whoever sent it",
            "`Acquaintances`",
        ))
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Self::Refused> {
        let found = incoming.extensions().get::<Self>().cloned();
        found.ok_or((StatusCode::UNAUTHORIZED, "who are you?"))
    }
}

/// The application's middleware: a request that carries `x-closed` is
/// answered `410` in its handler's place.
struct Closed;

impl Before for Closed {
    fn before(&self, request: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
        let answer = if request.headers.contains_key("x-closed") {
            Err((StatusCode::GONE, "closed").answer())
        } else {
            Ok(())
        };
        std::future::ready(answer)
    }
}

/// The guard of the group `/staff`: a request that carries `x-staff` is
/// let past, and any other is told there is nothing there.
fn staff(request: &Parts) -> Result<(), Refusal> {
    if request.headers.contains_key("x-staff") {
        Ok(())
    } else {
        Err(Refusal::NotFound)
    }
}

/// The subject `GET /limited` is held to, the client's, and none of any
/// other route.
fn limited(request: &Parts) -> Option<String> {
    if request.uri.path() == "/limited" {
        Peer::subject_of(request)
    } else {
        None
    }
}

async fn hello() -> &'static str {
    "hello"
}

async fn item(path: Path) -> String {
    path.get("id").unwrap_or_default().to_owned()
}

async fn echo(body: Body) -> Vec<u8> {
    body.into_vec()
}

async fn peer(peer: Option<Peer>) -> &'static str {
    if peer.is_some() { "known" } else { "unknown" }
}

async fn client(peer: Option<Peer>) -> String {
    peer.map(|peer| peer.address().to_string())
        .unwrap_or_default()
}

/// A page that holds the nonce of its answer and nothing else.
async fn page(nonce: Nonce) -> Response {
    let mut page = Response::new(nonce.as_str().as_bytes().to_vec());
    let html = HeaderValue::from_static("text/html; charset=utf-8");
    page.headers_mut().insert(CONTENT_TYPE, html);
    page
}

/// How long an answer that any cache may keep is kept.
const MINUTE: &str = "public, max-age=60";

/// A file any cache may keep, of one version. What it says is read as it is
/// written, so it is always said.
async fn kept(asked: FileAsked) -> Result<File, Refusal> {
    let file = File::new("kept").media("text/plain; charset=utf-8");
    let file = file.and_then(|file| file.etag("\"v1\""))?;
    let minute = CacheControl::read(MINUTE).unwrap_or_else(CacheControl::unkept);
    Ok(file.kept(minute).asked(asked))
}

/// A file long enough to be packed. What it says is read as it is written,
/// so it is always said.
async fn long(asked: FileAsked) -> Result<File, Refusal> {
    let file = File::new("a line that repeats\n".repeat(64));
    let file = file.media("text/plain; charset=utf-8");
    let file = file.and_then(|file| file.etag("\"v1\""))?;
    Ok(file.asked(asked))
}

/// The same file, never packed.
async fn own(asked: FileAsked) -> Result<Packed<File>, Refusal> {
    long(asked).await.map(Packed::never)
}

/// An answer that sets a cookie and says any cache may keep it.
async fn greeting() -> Response {
    let mut greeting = Response::new(b"welcome".to_vec());
    let headers = greeting.headers_mut();
    let cookie = HeaderValue::from_static("greeted=yes; Path=/; Secure; HttpOnly");
    headers.insert(SET_COOKIE, cookie);
    headers.insert(CACHE_CONTROL, HeaderValue::from_static(MINUTE));
    greeting
}

/// The receipt of what it was sent, and a cookie, which is left out of the
/// answer to the same request sent again.
async fn receipt(body: Body) -> Response {
    let mut said = b"receipt for ".to_vec();
    said.extend_from_slice(&body);
    let mut receipt = Response::new(said);
    *receipt.status_mut() = StatusCode::CREATED;
    let headers = receipt.headers_mut();
    headers.insert(SET_COOKIE, HeaderValue::from_static("receipt=1"));
    let text = HeaderValue::from_static("text/plain; charset=utf-8");
    headers.insert(CONTENT_TYPE, text);
    receipt
}

async fn counted() -> &'static str {
    "counted"
}

async fn noted(query: Query) -> Result<String, Refusal> {
    query.parse("note")
}

/// The application's own answer to a request of `/noted` that names no
/// `note`, and none to any other refusal.
fn written(refusal: &Refusal, _: &Parts, _: Option<&dyn crate::Reader>) -> Option<Response> {
    if !matches!(refusal, Refusal::Missing { .. }) {
        return None;
    }
    http::Response::builder()
        .status(refusal.status())
        .header(CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(b"a note is missing".to_vec())
        .ok()
}

/// What answers each path no route matches.
async fn elsewhere(request: Request<Body>) -> Result<String, Refusal> {
    let rest = request.uri().path().strip_prefix("/elsewhere/");
    let rest = rest.ok_or(Refusal::NotFound)?;
    let (method, length) = (request.method(), request.body().len());
    Ok(format!("{method} {rest} of {length} bytes"))
}

async fn desk() -> &'static str {
    "desk"
}

async fn member(path: Path) -> String {
    path.get("name").unwrap_or_default().to_owned()
}

#[cfg(all(feature = "sse", feature = "socket"))]
mod held;
mod panicking;

#[cfg(test)]
mod tests;
#[cfg(feature = "schedule")]
mod waking;
#[cfg(feature = "schedule")]
pub use waking::waking;
