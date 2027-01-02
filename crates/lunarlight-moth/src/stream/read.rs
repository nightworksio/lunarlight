//! A request's body as its handler reads it: a piece at a time.

use std::fmt;
use std::future::{Future, poll_fn};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};

use http::HeaderMap;
use lunarlight_clock::Timer;
use lunarlight_port::Boxed;

use super::{BodyError, StreamBounds, counted};
use crate::extract::Extract;
use crate::incoming::Incoming;
use crate::refusal::Refusal;
use crate::taken::announced;
use crate::unread::Unread;
use crate::wiring::{Need, Wiring};

/// The body of a request a host reads as it is asked: what a host that
/// streams hands [`App::answer_pieces`](crate::App::answer_pieces).
///
/// It is polled for each piece and for none before, so a handler that reads
/// slowly holds its client back; and it is dropped as soon as nobody reads
/// more, read whole or not.
pub trait BodySource: Send + 'static {
    /// The next bytes of it, once there are any; nothing once it ended; and
    /// why no more can be read. It is not polled again after either.
    fn poll_piece(&mut self, context: &mut Context<'_>) -> Poll<Option<Result<Vec<u8>, Unread>>>;
}

/// A body whose kind is forgotten is one, for a host that hands an
/// application on with its context's type forgotten.
impl BodySource for Box<dyn BodySource> {
    fn poll_piece(&mut self, context: &mut Context<'_>) -> Poll<Option<Result<Vec<u8>, Unread>>> {
        (**self).poll_piece(context)
    }
}

/// A body its host reads as it is asked, and the time it is given.
pub(crate) struct Arriving {
    source: Box<dyn BodySource>,
    late: Boxed<'static, ()>,
}

impl Arriving {
    /// The body of `source`, waited for as long as `bounds` say by `timer`.
    pub(crate) fn new<T>(source: impl BodySource, bounds: StreamBounds, timer: T) -> Self
    where
        T: Timer + Send + 'static,
    {
        Self {
            source: Box::new(source),
            late: Box::pin(async move { timer.sleep(bounds.within()).await }),
        }
    }

    /// A body that is there whole, as one piece.
    pub(crate) fn whole(body: Vec<u8>) -> Self {
        Self {
            source: Box::new(Whole(Some(body))),
            late: Box::pin(std::future::pending()),
        }
    }
}

/// A body a host read whole.
struct Whole(Option<Vec<u8>>);

impl BodySource for Whole {
    fn poll_piece(&mut self, _: &mut Context<'_>) -> Poll<Option<Result<Vec<u8>, Unread>>> {
        Poll::Ready(self.0.take().filter(|body| !body.is_empty()).map(Ok))
    }
}

/// A request's body, read piece by piece: what a handler takes in place of a
/// [`Body`](crate::Body) that is held whole.
///
/// The handler runs once the request's head is there, so whatever refuses it
/// by its head, a guard, a limit, an admission or an argument before this
/// one, costs none of its body. Each piece is read as the handler asks for
/// it, and the client waits as long as it does not.
///
/// The body is held to the application's
/// [`Limits::reading`](crate::Limits::reading), and to less where the handler
/// says [`at_most`](Self::at_most). One that is longer, that takes too long,
/// that breaks off, or that is not as long as its `Content-Length` says is a
/// [`BodyError`], and so is every piece asked for after it. A request that
/// says its body is longer than the bound reaches no handler.
///
/// So a handler that keeps what it reads keeps it nowhere it is read from
/// until the body ended: half a body may be all there is.
///
/// # What cannot be had beside it
///
/// Whatever reads a body whole before the handler runs. An application whose
/// route takes both does not start, and says which: a [`Json`](crate::Json),
/// a form, a [`Text`](crate::Text), a webhook's signature, the fingerprint of
/// an `Idempotency-Key`, a CSRF field in the body.
///
/// Nor is it had on a host that is handed a request whole, as AWS Lambda is:
/// an application that takes one does not start there.
///
/// ```
/// use std::task::Poll;
///
/// use lunarlight_moth::{App, BodyError, BodyStream};
///
/// async fn measured(mut body: BodyStream) -> Result<String, BodyError> {
///     while body.piece().await?.is_some() {}
///     Ok(format!("{} bytes", body.read()))
/// }
///
/// let app = App::new(()).post("/measured", measured)?;
/// let request = http::Request::post("/measured").body(vec![7; 3000])?;
/// let Poll::Ready(answer) = lunarlight_port::poll_once(app.answer(request)) else {
///     return Err("a body that is there is read at once".into());
/// };
/// assert_eq!(answer.body(), b"3000 bytes");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct BodyStream {
    arriving: Arriving,
    announced: Option<u64>,
    most: u64,
    read: u64,
    /// How it ended, once it did.
    ended: Option<Result<(), BodyError>>,
}

/// How much was read of how much: never the bytes.
impl fmt::Debug for BodyStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BodyStream")
            .field("announced", &self.announced)
            .field("most", &self.most)
            .field("read", &self.read)
            .field("ended", &self.ended)
            .finish_non_exhaustive()
    }
}

impl BodyStream {
    /// The body `arriving` of a request of `headers`, of which `most` bytes
    /// are read.
    pub(crate) fn new(arriving: Arriving, headers: &HeaderMap, most: u64) -> Self {
        Self {
            arriving,
            announced: announced(headers),
            most,
            read: 0,
            ended: None,
        }
    }

    /// The same, held to `most` bytes where that is less than it is held to.
    #[must_use]
    pub fn at_most(mut self, most: u64) -> Self {
        self.most = self.most.min(most);
        self
    }

    /// How long its request says it is, in a `Content-Length`; none where it
    /// says nothing, as one sent in chunks does.
    #[must_use]
    pub const fn announced(&self) -> Option<u64> {
        self.announced
    }

    /// How many bytes of it were read.
    #[must_use]
    pub const fn read(&self) -> u64 {
        self.read
    }

    /// Its next bytes, and nothing once it ended whole.
    ///
    /// # Errors
    ///
    /// The [`BodyError`] it ended in, and the same again for each call after:
    /// [`TooLarge`](BodyError::TooLarge) past its bound, with nothing read
    /// where it says it is longer, [`Late`](BodyError::Late),
    /// [`Broken`](BodyError::Broken), and [`Shorter`](BodyError::Shorter) or
    /// [`Longer`](BodyError::Longer) than it said.
    pub fn piece(
        &mut self,
    ) -> impl Future<Output = Result<Option<Vec<u8>>, BodyError>> + Send + '_ {
        poll_fn(move |context| self.poll_piece(context))
    }

    /// Its next bytes, as [`piece`](Self::piece) says, for whoever polls.
    ///
    /// # Errors
    ///
    /// As [`piece`](Self::piece) says.
    pub fn poll_piece(
        &mut self,
        context: &mut Context<'_>,
    ) -> Poll<Result<Option<Vec<u8>>, BodyError>> {
        if let Some(ended) = self.ended {
            return Poll::Ready(ended.map(|()| None));
        }
        let next = if self
            .announced
            .is_some_and(|announced| announced > self.most)
        {
            Err(BodyError::TooLarge { most: self.most })
        } else if self.arriving.late.as_mut().poll(context).is_ready() {
            Err(BodyError::Late)
        } else {
            match self.arriving.source.poll_piece(context) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(Some(Ok(piece))) => self.taken(piece).map(Some),
                Poll::Ready(Some(Err(unread))) => Err(unread.into()),
                Poll::Ready(None) => self.whole().map(|()| None),
            }
        };
        self.ended = match &next {
            Ok(Some(_)) => None,
            Ok(None) => Some(Ok(())),
            Err(fault) => Some(Err(*fault)),
        };
        Poll::Ready(next)
    }

    /// `piece`, counted, where it is within the bound and what was said.
    fn taken(&mut self, piece: Vec<u8>) -> Result<Vec<u8>, BodyError> {
        self.read = self.read.saturating_add(counted(&piece));
        if self.read > self.most {
            return Err(BodyError::TooLarge { most: self.most });
        }
        if self.announced.is_some_and(|said| self.read > said) {
            return Err(BodyError::Longer);
        }
        Ok(piece)
    }

    /// Whether as much was read as was said.
    fn whole(&self) -> Result<(), BodyError> {
        if self.announced.is_some_and(|said| self.read < said) {
            Err(BodyError::Shorter)
        } else {
            Ok(())
        }
    }

    /// What gives a request its body so.
    fn need() -> Need {
        Need::given::<Self>("its body piece by piece", "a host that streams")
    }
}

/// Where the body of a request is kept beside it until its handler takes it:
/// the `http` crate keeps a value there only where it can be cloned, so a
/// clone is the one body, which is taken once.
#[derive(Clone)]
pub(crate) struct Slot(Arc<Mutex<Option<BodyStream>>>);

impl Slot {
    /// Where `body` is kept.
    pub(crate) fn of(body: BodyStream) -> Self {
        Self(Arc::new(Mutex::new(Some(body))))
    }
}

impl<C> Extract<C> for BodyStream {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::of(Self::need())
    }

    /// The body, for the first of a handler's arguments that takes it: there
    /// is one, and a second is refused [`Refusal::Unwired`].
    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        let slot = incoming.extensions().get::<Slot>();
        slot.and_then(|slot| slot.0.lock().unwrap_or_else(PoisonError::into_inner).take())
            .ok_or_else(|| Refusal::Unwired { need: Self::need() })
    }
}

#[cfg(test)]
mod tests;
