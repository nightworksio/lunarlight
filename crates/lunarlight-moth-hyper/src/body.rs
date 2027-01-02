//! A request's body read within the application's limit, and a response's
//! body handed to `hyper`: whole, or a stream of events as it is written.
//! A body its handler reads, or writes, piece by piece is handed on as `hyper`
//! has it and as it is written.
//! A request upgraded to a WebSocket leaves the socket's work with the
//! connection, which runs it once `hyper` hands the connection back.

use std::future::poll_fn;
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::Duration;

use http::header::CONNECTION;
use http::request::Parts;
use http::{HeaderValue, Request, Response, Version};
use hyper::body::{Body, Bytes, Frame, SizeHint};
use hyper::upgrade::OnUpgrade;
use lunarlight_clock::SystemClock;
use lunarlight_moth::handover::HostBody;
use lunarlight_moth::{
    App, BodyError, BodySource, Connection, Hold, PiecesWriting, Refusal, Taken, Unread, Unserved,
    Wake, Writing,
};
use lunarlight_native::clients::Seat;
use lunarlight_port::{Boxed, Raced, first};
use lunarlight_secret::SecretText;
use tokio::sync::watch;

use crate::ahead::Ahead;
use crate::jobs;
use crate::notes::Notes;
use crate::open::{Holding, Open};
use crate::places::{Place, Places};
use crate::socket::served;
use crate::task::stopped;
use crate::timer::TokioTimer;
use crate::wakes::Wakes;

/// What a connection carries on past an answer that holds it: the stop
/// that ends a stream or closes a socket, and the socket's work, which
/// the connection runs once `hyper` hands it back.
#[derive(Clone)]
pub(crate) struct Carrying {
    /// Whether the process stops.
    pub(crate) told: watch::Receiver<bool>,
    /// How long a request's body may take to arrive.
    pub(crate) body: Duration,
    /// How long a message of a WebSocket may take to be written.
    pub(crate) message: Duration,
    /// The streams the connection holds open.
    pub(crate) holding: Holding,
    /// The places of what the process holds open.
    pub(crate) held: Arc<Places>,
    /// The work over the socket the connection was upgraded to, where it
    /// was.
    pub(crate) socket: Arc<Mutex<Option<Boxed<'static, ()>>>>,
    /// The place the client of the one request it is handed with holds, where
    /// a proxy named that client and its places are bounded.
    pub(crate) seat: Option<Arc<Seat>>,
    /// Where the job its answer wakes is left.
    pub(crate) wakes: Wakes,
    pub(crate) notes: Notes,
}

impl Carrying {
    /// What carries on the answers of a connection of a process that `told`
    /// says stops, each request's body waited `body` for and each message of a
    /// WebSocket written within `message`, and what holds a connection open given one of the places `held`, a job an answer wakes
    /// left in `wakes`.
    pub(crate) fn new(
        told: watch::Receiver<bool>,
        body: Duration,
        message: Duration,
        held: Arc<Places>,
        wakes: Wakes,
        notes: Notes,
    ) -> Self {
        Self {
            told,
            body,
            message,
            holding: Holding::none(),
            held,
            socket: Arc::default(),
            seat: None,
            wakes,
            notes,
        }
    }

    /// The socket's work, where the connection was upgraded.
    pub(crate) fn socket(&self) -> Option<Boxed<'static, ()>> {
        self.socket
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Leaves `wake`, which an answer carries, for its job to be run.
    ///
    /// It is left by a task of its own, as `hyper` lets go of the answer where
    /// its client goes: what the handler did is done by then, so the job it
    /// wakes for it is woken all the same.
    async fn left(&self, wake: Wake) {
        let (wakes, notes) = (self.wakes.clone(), self.notes.clone());
        let leaving = async move { wakes.leave(&wake, jobs::read(&SystemClock), &notes).await };
        tokio::spawn(leaving).await.ok();
    }
}

/// The answer to `request`, as `app` answers it once its body is read.
///
/// The body is read as the application reads one (`App::taken`): a byte
/// past the limit at most, so that the application refuses it as too
/// large, and none of a body whose `Content-Length` announces more than
/// the limit, which the application refuses by that header. A client that
/// asked to be told to go on before it sends its body is then never told
/// so, and sends none. Where the application takes its limit out, the body
/// is read whole.
///
/// A body that cannot be read, cut short or written wrongly, is the
/// application's to refuse, as [`Unread::Broken`], and reaches no handler:
/// one handed half a body would act on what was never sent. So is one that
/// has not arrived in the time `carrying` gives it, as [`Unread::Late`].
///
/// A body its handler reads piece by piece is not read here: the handler
/// asks `hyper` for each piece, within the time and the size its application
/// gives such a body, and a connection that is old is let go of after it.
///
/// An answer that holds a stream of events is sent as the stream is
/// written, paced by tokio's timer, and ends as the process stops. One
/// that upgrades the request to a WebSocket leaves its work in
/// `carrying`, to be run over the connection `hyper` hands back. Either
/// of the two takes a place among those the process holds open, and where none is
/// free the host answers [`Unserved::Crowded`]: the application answered
/// by then, so its own line in the log says so, and the host's the rest.
/// One written piece by piece keeps its connection no longer than its own
/// time, whatever its client takes of it, and so takes none.
///
/// The job an answer wakes is taken off it, and the answer is sent once that is
/// left where `carrying` says: a client that has its answer has its job kept.
pub(crate) async fn respond<C, K, B>(
    app: &App<C, K>,
    mut request: Request<B>,
    carrying: &Carrying,
) -> Response<Sent>
where
    C: Send + Sync + 'static,
    K: Hold,
    B: Body<Data = Bytes, Error: Send> + Send + 'static,
{
    // Taken before the request is handed on, as what upgrades it is kept
    // beside it; a request that is not upgraded lets it go unused.
    let upgrade = hyper::upgrade::on(&mut request);
    let place = SecretText::plain(request.uri().path());
    let (parts, body) = request.into_parts();
    let written = Written {
        within: app.most_written().within(),
        alone: parts.version < Version::HTTP_2,
    };
    let version = parts.version;
    let body = Given {
        body,
        holding: &carrying.holding,
        read_within: app.most_read().within(),
        late: carrying.body,
    };
    let handed = app.answer_from(parts, body, TokioTimer, None).await;
    let mut response = handed.response;
    if let Some(wake) = Wake::taken(&mut response) {
        carrying.left(wake).await;
    }
    // What is left of a late body is never read, so nothing can be sent after
    // it: the client is told, in HTTP/1.1. HTTP/2 lets go of the one request,
    // and has no such header.
    if handed.unread == Some(Unread::Late) && version != Version::HTTP_2 {
        let close = HeaderValue::from_static("close");
        response.headers_mut().insert(CONNECTION, close);
    }
    carried(response, carrying, upgrade, place, &written)
}

/// The answer `ahead` gives `request`, which it takes, its body read as
/// [`respond`] reads one for `app`: within the application's limit and the
/// time `carrying` gives it, and refused as the application refuses one
/// that cannot be read, or one longer than its limit or announced so.
/// What `ahead` is handed is never past the limit, as no handler's body is.
pub(crate) async fn taken<C, K, B>(
    app: &App<C, K>,
    ahead: &dyn Ahead,
    request: Request<B>,
    carrying: &Carrying,
) -> Response<Sent>
where
    C: Send + Sync + 'static,
    K: Hold,
    B: Body<Data = Bytes> + Send + 'static,
{
    let (parts, body) = request.into_parts();
    let taken = app.taken(&parts.headers);
    let announced_over = taken.announced_over();
    let response = match arrived(body, taken, carrying.body).await {
        Ok(bytes) => match app
            .most_body()
            .filter(|most| announced_over || bytes.len() > *most)
        {
            Some(most) => app.refuse(&parts, Refusal::TooLarge { most }),
            None => ahead.answer(Request::from_parts(parts, bytes)).await,
        },
        Err(unread) => refused(app, parts, unread).await,
    };
    response.map(Sent::whole)
}

/// The bytes of `body`, read into `taken` within `within`.
///
/// # Errors
///
/// [`Unread::Broken`] where it cannot be read, cut short or written wrongly,
/// and [`Unread::Late`] where it has not arrived in time.
async fn arrived<B: Body<Data = Bytes>>(
    body: B,
    taken: Taken,
    within: Duration,
) -> Result<Vec<u8>, Unread> {
    // The time is asked for once the body is waited for, so a request whose
    // body is there, or has none, sets no timer.
    let late = async { tokio::time::sleep(within).await };
    match first(read(body, taken), late).await {
        Raced::One(arrived) => arrived.map_err(|_| Unread::Broken),
        Raced::Other(()) => Err(Unread::Late),
    }
}

/// `app`'s refusal of the request of `parts`, whose body was `unread`.
async fn refused<C: Send + Sync + 'static, K: Hold>(
    app: &App<C, K>,
    parts: Parts,
    unread: Unread,
) -> Response<Vec<u8>> {
    // What is left of a late body is never read, so nothing can be sent
    // after it: the client is told, in HTTP/1.1. HTTP/2 lets go of the one
    // request, and has no such header.
    let closes = unread == Unread::Late && parts.version != Version::HTTP_2;
    let head = Request::from_parts(parts, ());
    let mut refused = app.answer_unread(head, unread).await;
    if closes {
        let close = HeaderValue::from_static("close");
        refused.headers_mut().insert(CONNECTION, close);
    }
    refused
}

/// How an answer written piece by piece is held to its time.
struct Written {
    /// How long the whole of it may take.
    within: Duration,
    /// Whether it has its connection to itself, as an answer has in every
    /// version before HTTP/2: the connection then ends with its time.
    alone: bool,
}

/// `response`, to the request at `place`, as `hyper` sends it, what it holds
/// open carried on by `carrying`: a WebSocket over what `upgrade` hands back,
/// and a body written piece by piece for as long as `written` says.
fn carried(
    mut response: Response<Vec<u8>>,
    carrying: &Carrying,
    upgrade: OnUpgrade,
    place: SecretText,
    written: &Written,
) -> Response<Sent> {
    let Some(connection) = Connection::taken(&mut response) else {
        return response.map(Sent::whole);
    };
    let held = || carrying.held.held(&carrying.notes);
    let crowded = || Unserved::Crowded.response().map(Sent::whole);
    match connection {
        Connection::Events(events) => {
            let Some(held) = held() else {
                return crowded();
            };
            let streamed = Sent::Streamed {
                writing: events.writing(TokioTimer),
                stop: Box::pin(stopped(carrying.told.clone())),
                _kept: (carrying.holding.open(), held, carrying.seat.clone()),
            };
            response.map(|_| streamed)
        }
        Connection::Socket(accepted) => {
            let Some(held) = held() else {
                return crowded();
            };
            let (told, message) = (carrying.told.clone(), carrying.message);
            let (notes, seat) = (carrying.notes.clone(), carrying.seat.clone());
            let work = async move {
                served(upgrade, accepted, told, message, place, notes).await;
                drop((held, seat));
            };
            *carrying
                .socket
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(Box::pin(work));
            response.map(Sent::whole)
        }
        Connection::Body(pieces) => {
            let kept = if written.alone {
                carrying.holding.answer_within(written.within)
            } else {
                carrying.holding.open_within(written.within)
            };
            let sent = Sent::Written {
                writing: pieces.writing(TokioTimer),
                _kept: (kept, carrying.seat.clone()),
            };
            response.map(|_| sent)
        }
    }
}

/// A request's body as `hyper` holds it, not read yet.
struct Given<'c, B> {
    body: B,
    /// What a body read as its handler asks holds open.
    holding: &'c Holding,
    /// How long such a body may hold its connection.
    read_within: Duration,
    /// How long a body read whole may take to arrive.
    late: Duration,
}

impl<B: Body<Data = Bytes, Error: Send> + Send + 'static> HostBody for Given<'_, B> {
    type Pieces = Asked<B>;

    fn whole(self, taken: Taken) -> impl Future<Output = Result<Vec<u8>, Unread>> + Send {
        let Self { body, late, .. } = self;
        async move {
            // The time is asked for once the body is waited for, so a request
            // whose body is there, or has none, sets no timer.
            let late = async { tokio::time::sleep(late).await };
            match first(read(body, taken), late).await {
                Raced::One(arrived) => arrived.map_err(|_| Unread::Broken),
                Raced::Other(()) => Err(Unread::Late),
            }
        }
    }

    fn pieces(self) -> Asked<B> {
        Asked {
            body: Box::pin(self.body),
            _kept: self.holding.open_within(self.read_within),
        }
    }
}

/// A request's body, which `hyper` is asked for as its handler asks.
struct Asked<B> {
    body: Pin<Box<B>>,
    /// What keeps the connection past its life until the body is let go of, or
    /// its time is over.
    _kept: Open,
}

impl<B: Body<Data = Bytes> + Send + 'static> BodySource for Asked<B> {
    fn poll_piece(&mut self, context: &mut Context<'_>) -> Poll<Option<Result<Vec<u8>, Unread>>> {
        // What is no data is the trailers, which hold no byte of the body.
        self.body.as_mut().poll_frame(context).map(|frame| {
            let data = frame?.map(|frame| frame.into_data().unwrap_or_default());
            Some(data.map(Vec::from).map_err(|_| Unread::Broken))
        })
    }
}

/// The bytes of `body`, read into `taken` as far as it wants them.
///
/// # Errors
///
/// The body's own, where it cannot be read.
async fn read<B: Body<Data = Bytes>>(body: B, mut taken: Taken) -> Result<Vec<u8>, B::Error> {
    let mut body = pin!(body);
    while taken.wanted().is_some() {
        let Some(frame) = poll_fn(|context| body.as_mut().poll_frame(context)).await else {
            break;
        };
        if let Ok(data) = frame?.into_data() {
            taken.took(&data);
        }
    }
    Ok(taken.into_body())
}

/// A response's body, handed to `hyper`.
pub(crate) enum Sent {
    /// In one frame, or none where it is empty.
    Whole(Option<Bytes>),
    /// A stream of events, a frame each piece written, until it ends or
    /// `stop` is done.
    Streamed {
        writing: Writing,
        stop: Boxed<'static, ()>,
        /// What keeps the connection past its life until the stream ends,
        /// the stream's place among those held, and its client's.
        _kept: (Open, Place, Option<Arc<Seat>>),
    },
    /// A body its handler writes piece by piece, a frame each.
    Written {
        writing: PiecesWriting,
        /// What keeps the connection past its life until the answer ends, or
        /// its time is over, and its client's place.
        _kept: (Open, Option<Arc<Seat>>),
    },
}

impl std::fmt::Debug for Sent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Whole(bytes) => f
                .debug_tuple("Whole")
                .field(&bytes.as_ref().map_or(0, Bytes::len))
                .finish(),
            Self::Streamed { writing, .. } => f.debug_tuple("Streamed").field(writing).finish(),
            Self::Written { writing, .. } => f.debug_tuple("Written").field(writing).finish(),
        }
    }
}

impl Sent {
    /// The body `bytes`, in one frame; none at all where they are empty.
    pub(crate) fn whole(bytes: Vec<u8>) -> Self {
        Self::Whole((!bytes.is_empty()).then(|| Bytes::from(bytes)))
    }
}

impl Body for Sent {
    type Data = Bytes;
    /// Why an answer written piece by piece broke off, on which `hyper` breaks
    /// off its connection, or its stream in HTTP/2.
    type Error = BodyError;

    fn poll_frame(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, BodyError>>> {
        let sent = self.get_mut();
        match sent {
            Self::Whole(bytes) => Poll::Ready(bytes.take().map(|bytes| Ok(Frame::data(bytes)))),
            Self::Streamed { writing, stop, .. } => {
                // A stream ends as the process stops, so that its
                // connection is let go of within the grace; the stop is
                // dropped with it, as a stop that is done is never asked
                // again.
                if stop.as_mut().poll(context).is_ready() {
                    *sent = Self::Whole(None);
                    return Poll::Ready(None);
                }
                writing
                    .poll_piece(context)
                    .map(|piece| piece.map(|bytes| Ok(Frame::data(Bytes::from(bytes)))))
            }
            // A piece that shares its bytes is sent from where they are
            // kept, and copied by nothing here.
            Self::Written { writing, .. } => writing.poll_piece(context).map(|piece| {
                piece.map(|piece| piece.map(|piece| Frame::data(Bytes::from_owner(piece))))
            }),
        }
    }

    fn is_end_stream(&self) -> bool {
        matches!(self, Self::Whole(None))
    }

    fn size_hint(&self) -> SizeHint {
        match self {
            Self::Whole(bytes) => {
                let length = bytes.as_ref().map_or(0, Bytes::len);
                SizeHint::with_exact(u64::try_from(length).unwrap_or(u64::MAX))
            }
            Self::Streamed { .. } | Self::Written { .. } => SizeHint::default(),
        }
    }
}

#[cfg(test)]
mod tests;
