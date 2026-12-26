//! A request's body read within the application's limit, and a response's
//! body handed to `hyper`: whole, or a stream of events as it is written.
//! A request upgraded to a WebSocket leaves the socket's work with the
//! connection, which runs it once `hyper` hands the connection back.

use std::convert::Infallible;
use std::future::poll_fn;
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::Duration;

use http::header::CONNECTION;
use http::{HeaderValue, Request, Response, Version};
use hyper::body::{Body, Bytes, Frame, SizeHint};
use lunarlight_moth::{App, Connection, Hold, Taken, Unread, Unserved, Writing};
use lunarlight_port::{Boxed, Raced, first};
use lunarlight_secret::SecretText;
use tokio::sync::watch;

use crate::notes::Notes;
use crate::open::{Holding, Open};
use crate::places::{Place, Places};
use crate::socket::served;
use crate::task::stopped;
use crate::timer::TokioTimer;

/// What a connection carries on past an answer that holds it: the stop
/// that ends a stream or closes a socket, and the socket's work, which
/// the connection runs once `hyper` hands it back.
#[derive(Clone)]
pub(crate) struct Carrying {
    /// Whether the process stops.
    pub(crate) told: watch::Receiver<bool>,
    /// How long a request's body may take to arrive.
    pub(crate) body: Duration,
    /// The streams the connection holds open.
    pub(crate) holding: Holding,
    /// The places of what the process holds open.
    pub(crate) held: Arc<Places>,
    /// The work over the socket the connection was upgraded to, where it
    /// was.
    pub(crate) socket: Arc<Mutex<Option<Boxed<'static, ()>>>>,
    pub(crate) notes: Notes,
}

impl Carrying {
    /// What carries on the answers of a connection of a process that `told`
    /// says stops, each request's body waited `body` for, and what holds a
    /// connection open given one of the places `held`.
    pub(crate) fn new(
        told: watch::Receiver<bool>,
        body: Duration,
        held: Arc<Places>,
        notes: Notes,
    ) -> Self {
        Self {
            told,
            body,
            holding: Holding::none(),
            held,
            socket: Arc::default(),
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
/// An answer that holds a stream of events is sent as the stream is
/// written, paced by tokio's timer, and ends as the process stops. One
/// that upgrades the request to a WebSocket leaves its work in
/// `carrying`, to be run over the connection `hyper` hands back. Either
/// takes a place among those the process holds open, and where none is
/// free the host answers [`Unserved::Crowded`]: the application answered
/// by then, so its own line in the log says so, and the host's the rest.
pub(crate) async fn respond<C, K, B>(
    app: &App<C, K>,
    mut request: Request<B>,
    carrying: &Carrying,
) -> Response<Sent>
where
    C: Send + Sync + 'static,
    K: Hold,
    B: Body<Data = Bytes>,
{
    // Taken before the request is handed on, as what upgrades it is kept
    // beside it; a request that is not upgraded lets it go unused.
    let upgrade = hyper::upgrade::on(&mut request);
    let place = SecretText::plain(request.uri().path());
    let (parts, body) = request.into_parts();
    let taken = app.taken(&parts.headers);
    // The time is asked for once the body is waited for, so a request whose
    // body is there, or has none, sets no timer.
    let late = async { tokio::time::sleep(carrying.body).await };
    let arrived = match first(read(body, taken), late).await {
        Raced::One(arrived) => arrived.map_err(|_| Unread::Broken),
        Raced::Other(()) => Err(Unread::Late),
    };
    let mut response = match arrived {
        Ok(bytes) => app.answer(Request::from_parts(parts, bytes)).await,
        Err(unread) => {
            // What is left of a late body is never read, so nothing can be
            // sent after it: the client is told, in HTTP/1.1. HTTP/2 lets
            // go of the one request, and has no such header.
            let closes = unread == Unread::Late && parts.version != Version::HTTP_2;
            let head = Request::from_parts(parts, ());
            let mut refused = app.answer_unread(head, unread).await;
            if closes {
                let close = HeaderValue::from_static("close");
                refused.headers_mut().insert(CONNECTION, close);
            }
            refused
        }
    };
    let Some(connection) = Connection::taken(&mut response) else {
        return response.map(Sent::whole);
    };
    let Some(held) = carrying.held.held(&carrying.notes) else {
        return Unserved::Crowded.response().map(Sent::whole);
    };
    match connection {
        Connection::Events(events) => {
            let streamed = Sent::Streamed {
                writing: events.writing(TokioTimer),
                stop: Box::pin(stopped(carrying.told.clone())),
                _kept: (carrying.holding.open(), held),
            };
            response.map(|_| streamed)
        }
        Connection::Socket(accepted) => {
            let told = carrying.told.clone();
            let notes = carrying.notes.clone();
            let work = async move {
                served(upgrade, accepted, told, place, notes).await;
                drop(held);
            };
            *carrying
                .socket
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(Box::pin(work));
            response.map(Sent::whole)
        }
        // An application that writes one starts on a host that says it streams.
        Connection::Body(_) => response.map(Sent::whole),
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
        /// and the stream's place among those held.
        _kept: (Open, Place),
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
    type Error = Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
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
            Self::Streamed { .. } => SizeHint::default(),
        }
    }
}

#[cfg(test)]
mod tests;
