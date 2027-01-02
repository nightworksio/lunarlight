//! A host in the test's own process.

use std::collections::VecDeque;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr};
use std::task::{Context, Poll};
use std::time::Duration;

use http::{Method, Request};
use lunarlight_clock::Timer;

pub use self::answer::{TestAnswer, Unmet};
pub use self::request::{Actor, AskError, TestRequest};
#[cfg(feature = "socket")]
pub use self::socket::TestSocket;
use crate::handover::HostBody;
use crate::held;
use crate::{
    App, BodySource, Connection, Hold, Peer, Response, Runs, StartError, Taken, Then, Unheld,
    Unread,
};

mod answer;
mod request;
#[cfg(feature = "socket")]
mod socket;

/// A host that runs an application in the test's own process, as every
/// real host runs it, with no runtime, no socket and no platform: the
/// ports are whatever the application's context was built with, such as
/// `lunarlight-testkit`'s fakes and a `lunarlight-cassette` replay of
/// recorded exchanges.
///
/// What it does is what every host does, so that what a test proves of the
/// application holds on a real host too: the start steps run once before
/// the first request; each request's body is read through [`Taken`](crate::Taken)
/// as far as the application reads one; a [`Peer`] is put beside each
/// request, loopback's unless the test names another or none; and the
/// work the application does after an answer is done, whole, before the
/// answer is handed back, as a host that may stop once it is done does it
/// ([`Then::Stops`]), so that a test sees what that work did.
///
/// A future made of fakes answers when it is first polled, so a test
/// polls each future here once, with `lunarlight-testkit`'s `answered`,
/// and needs no executor.
///
/// ```
/// use std::task::Poll;
///
/// use lunarlight_moth::{App, TestHost};
///
/// async fn hello() -> &'static str {
///     "hello"
/// }
///
/// let app = App::new(()).get("/hello", hello)?;
/// let Poll::Ready(host) = lunarlight_port::poll_once(TestHost::start(app)) else {
///     return Err("an application with no start steps starts when it is first polled".into());
/// };
/// let request = http::Request::get("/hello").header("host", "localhost").body(Vec::new())?;
/// let Poll::Ready(answer) = lunarlight_port::poll_once(host?.answer(request)) else {
///     return Err("a handler that answers at once answers when it is first polled".into());
/// };
/// assert_eq!(answer.status(), 200);
/// assert_eq!(answer.body(), b"hello");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # A request written part by part
///
/// [`TestHost::get`], [`TestHost::post`] and their like begin a
/// [`TestRequest`], which a test gives a query, headers, a body of JSON,
/// of a form's fields or of a form's parts, and an [`Actor`] it is made
/// as. What it is answered is a [`TestAnswer`], whose checks each say what
/// was expected and show the answer where it is another:
///
/// ```
/// use lunarlight_moth::{App, Json, Query, TestHost};
/// use serde_json::json;
///
/// async fn find(query: Query) -> Json<serde_json::Value> {
///     let tags: Vec<&str> = query.all("tag").collect();
///     Json(json!({"tags": tags}))
/// }
///
/// let app = App::new(()).get("/notes", find)?;
/// let std::task::Poll::Ready(host) = lunarlight_port::poll_once(TestHost::start(app)) else {
///     return Err("an application with no start steps starts when it is first polled".into());
/// };
/// let host = host?;
/// let answer = host.get("/notes").query("tag", "a b").query("tag", "c&d").answer()?;
/// answer.status(200)?.json_at("/tags", &json!(["a b", "c&d"]))?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct TestHost<C, K: Hold = Unheld> {
    app: App<C, K>,
    peer: Option<Peer>,
}

impl<C: Send + Sync + 'static, K: Hold> TestHost<C, K> {
    /// `app`, its start steps run, as a host runs them once before it
    /// hands the application a request; each request it answers comes
    /// from loopback's IPv4 address.
    ///
    /// It fires no job and delivers no message of its own, and so refuses
    /// none: a test calls what it means to run, through [`TestHost::app`].
    ///
    /// # Errors
    ///
    /// [`StartError`] where a start step failed, as the application's
    /// [`App::start`] says.
    pub fn start(app: App<C, K>) -> impl Future<Output = Result<Self, StartError>> + Send {
        let started = app.start(Runs::everything());
        async move {
            Ok(Self {
                app: started.await?,
                peer: Some(Peer::new(IpAddr::V4(Ipv4Addr::LOCALHOST))),
            })
        }
    }

    /// The same, each request it answers from `peer`, or with no client
    /// put beside it where `peer` is `None`: a host that cannot say where a
    /// request came from.
    #[must_use]
    pub fn peer(mut self, peer: Option<Peer>) -> Self {
        self.peer = peer;
        self
    }

    /// The application it runs, whose context the test reads its ports
    /// back from, and whose jobs it fires with [`App::fire`].
    #[must_use]
    pub const fn app(&self) -> &App<C, K> {
        &self.app
    }

    /// A request made with `method` for `path`, for the test to add to
    /// and send.
    pub fn request(&self, method: Method, path: &str) -> TestRequest<'_, C, K> {
        TestRequest::new(self, method, path)
    }

    /// A `GET` for `path`.
    pub fn get(&self, path: &str) -> TestRequest<'_, C, K> {
        self.request(Method::GET, path)
    }

    /// A `POST` to `path`.
    pub fn post(&self, path: &str) -> TestRequest<'_, C, K> {
        self.request(Method::POST, path)
    }

    /// A `PUT` to `path`.
    pub fn put(&self, path: &str) -> TestRequest<'_, C, K> {
        self.request(Method::PUT, path)
    }

    /// A `PATCH` to `path`.
    pub fn patch(&self, path: &str) -> TestRequest<'_, C, K> {
        self.request(Method::PATCH, path)
    }

    /// A `DELETE` of `path`.
    pub fn delete(&self, path: &str) -> TestRequest<'_, C, K> {
        self.request(Method::DELETE, path)
    }

    /// The answer to `request`: its body read as far as the application
    /// reads one, its client put beside it, answered by the application,
    /// and the work the application does after an answer done before the
    /// answer is handed back.
    ///
    /// A body its handler takes piece by piece is handed over in pieces of
    /// 1 KiB, and an answer written piece by piece is read to its end and
    /// handed back whole: no time ends either. One that broke off has what was
    /// written before, and says why with
    /// [`TestAnswer::broke_off`](crate::TestAnswer::broke_off).
    ///
    /// A stream of events is read to its end too, and its body is what was
    /// written of it, with no heartbeat in it. One that ends only as the test
    /// has it end is opened with [`TestHost::opened`]. A socket is left open,
    /// for [`TestAnswer::socket`](crate::TestAnswer::socket).
    pub fn answer(&self, request: Request<Vec<u8>>) -> impl Future<Output = Response> + Send + '_ {
        self.answering(request, true)
    }

    /// The answer to `request` as [`TestHost::answer`] says, with a stream of
    /// events it holds left open: for a test that reads it, with
    /// [`TestAnswer::events`](crate::TestAnswer::events), beside what publishes
    /// to it.
    pub fn opened(&self, request: Request<Vec<u8>>) -> impl Future<Output = Response> + Send + '_ {
        self.answering(request, false)
    }

    /// The answer to `request`, an open stream of events read to its end
    /// where `ends`.
    fn answering(
        &self,
        request: Request<Vec<u8>>,
        ends: bool,
    ) -> impl Future<Output = Response> + Send + '_ {
        let (mut parts, body) = request.into_parts();
        if let Some(peer) = self.peer {
            parts.extensions.insert(peer);
        }
        let answering = self.app.answer_from(parts, Written(body), Unending, None);
        async move {
            let mut answer = answering.await.response;
            match (Connection::taken(&mut answer), ends) {
                (Some(Connection::Body(pieces)), _) => {
                    let mut writing = pieces.writing(Unending);
                    while let Some(piece) = writing.piece().await {
                        match piece {
                            Ok(piece) => answer.body_mut().extend_from_slice(&piece),
                            Err(fault) => {
                                answer.extensions_mut().insert(fault);
                            }
                        }
                    }
                }
                #[cfg(feature = "sse")]
                (Some(Connection::Events(events)), true) => {
                    let mut writing = events.writing(Unending);
                    while let Some(piece) = writing.piece().await {
                        answer.body_mut().extend_from_slice(&piece);
                    }
                }
                (Some(open), _) => held::hold(&mut answer, open),
                (None, _) => {}
            }
            if let Some(after) = self.app.afterwards(Then::Stops) {
                after.await;
            }
            answer
        }
    }
}

/// How many bytes of a body a handler that reads it so is handed at a time.
const PIECE: usize = 1024;

/// A test's body, as the test wrote it: there whole, and never late.
struct Written(Vec<u8>);

impl HostBody for Written {
    type Pieces = InPieces;

    fn whole(self, taken: Taken) -> impl Future<Output = Result<Vec<u8>, Unread>> + Send {
        taken.of_whole(&self.0)
    }

    fn pieces(self) -> InPieces {
        InPieces(self.0.chunks(PIECE).map(<[u8]>::to_vec).collect())
    }
}

/// A test's body, handed over a piece at a time.
struct InPieces(VecDeque<Vec<u8>>);

impl BodySource for InPieces {
    fn poll_piece(&mut self, _: &mut Context<'_>) -> Poll<Option<Result<Vec<u8>, Unread>>> {
        Poll::Ready(self.0.pop_front().map(Ok))
    }
}

/// A timer no wait of which ends.
#[derive(Clone, Copy)]
struct Unending;

impl Timer for Unending {
    fn sleep(&self, _: Duration) -> impl Future<Output = ()> + Send {
        std::future::pending()
    }
}

/// The application, and the client each request comes from; the
/// application's `Debug` says nothing of its context's ports.
impl<C, K: Hold> fmt::Debug for TestHost<C, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TestHost")
            .field("app", &self.app)
            .field("peer", &self.peer)
            .finish()
    }
}

#[cfg(test)]
mod tests;
