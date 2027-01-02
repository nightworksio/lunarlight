//! An answer's body as its handler writes it: a piece at a time.

use std::convert::Infallible;
use std::fmt;
use std::future::{Future, poll_fn};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};

use http::header::{CONTENT_LENGTH, CONTENT_TYPE};
use http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use lunarlight_clock::Timer;
use lunarlight_http::media;
use lunarlight_port::Boxed;

use super::piece::Piece;
use super::{BodyError, StreamBounds, counted};
use crate::answer::{Answer, Answered, Response, empty};
use crate::extract::Extract;
use crate::held::{self, Connection};
use crate::incoming::Incoming;
use crate::log::Logger;
use crate::panics::caught;
use crate::pipe::{Reader, Stuck, Writer, pipe};
use crate::refusal::Refusal;
use crate::wiring::{Need, Wiring};

/// The means to answer with a body written piece by piece, which a handler
/// takes as an argument.
///
/// An answer of any other kind is held whole before it is sent. This one is
/// sent as it is written: its client is sent each piece once it took those
/// before it, and what writes it waits meanwhile, so an export of a million
/// lines holds a few of them.
///
/// It is held to the application's
/// [`Limits::writing`](crate::Limits::writing). The head is sent before the
/// first piece is written, so what goes wrong after is no refusal: the answer
/// breaks off, which its client sees and a line of the request's says, and is
/// never cut to look whole.
///
/// Its answer is given to one request, so a route of a group whose answers
/// are kept to be given again takes none, nor does a host that sends an
/// answer whole, as AWS Lambda does: an application that takes one there does
/// not start.
///
/// ```
/// use std::task::Poll;
///
/// use lunarlight_moth::{AnswerStream, App, Pieces, TestHost};
///
/// async fn numbers(answer: AnswerStream) -> Pieces {
///     answer.produced(4, |mut writer| async move {
///         for number in 1..=3 {
///             writer.send(format!("{number}\n")).await?;
///         }
///         writer.end()
///     })
/// }
///
/// let app = App::new(()).get("/numbers", numbers)?;
/// let Poll::Ready(host) = lunarlight_port::poll_once(TestHost::start(app)) else {
///     return Err("an application with no start steps starts when it is first polled".into());
/// };
/// host?.get("/numbers").answer()?.status(200)?.text("1\n2\n3\n")?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct AnswerStream {
    bounds: StreamBounds,
    /// The request's, which says why its answer broke off, as the answer
    /// itself cannot once its head is sent.
    logger: Logger,
}

impl fmt::Debug for AnswerStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AnswerStream")
            .field("bounds", &self.bounds)
            .finish_non_exhaustive()
    }
}

impl<C> Extract<C> for AnswerStream {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::of(Need::given::<Self>(
            "an answer written piece by piece",
            "a host that streams",
        ))
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        Ok(Self {
            bounds: incoming.limits().most_written(),
            logger: incoming.logger().clone(),
        })
    }
}

/// The means to answer piece by piece where the request's host sends an
/// answer as it is written, and none where it sends one whole, as AWS Lambda
/// does, or where the answer is kept whole to be given again: for a handler
/// that answers either way, as one that serves a file from memory does.
///
/// It needs nothing, so an application that takes it starts on any host.
impl<C> Extract<C> for Option<AnswerStream> {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, context: &Arc<C>) -> Result<Self, Infallible> {
        let streamed = incoming.extensions().get::<Streamed>().is_some();
        Ok(streamed
            .then(|| AnswerStream::extract(incoming, context).ok())
            .flatten())
    }
}

/// What the pipeline puts beside a request whose host sends its answer as
/// it is written.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Streamed;

impl AnswerStream {
    /// The most bytes of it, as the application's
    /// [`Limits::writing`](crate::Limits::writing) say.
    #[must_use]
    pub const fn most(&self) -> u64 {
        self.bounds.most()
    }

    /// The answer, and what its pieces are written to: for a body whose
    /// pieces come from elsewhere. It keeps `capacity` pieces its client has
    /// not taken at most, one at least.
    #[must_use]
    pub fn channel(self, capacity: usize) -> (PieceWriter, Pieces) {
        let (writer, reader) = pipe(capacity);
        let whole = Arc::new(AtomicBool::new(false));
        let writer = PieceWriter {
            pipe: writer,
            whole: Arc::clone(&whole),
            written: 0,
            most: self.bounds.most(),
            length: None,
        };
        let pieces = Pieces {
            pipe: reader,
            producer: None,
            whole,
            bounds: self.bounds,
            logger: Box::new(self.logger),
            status: StatusCode::OK,
            headers: HeaderMap::from_iter([(
                CONTENT_TYPE,
                HeaderValue::from_static(media::OCTET_STREAM),
            )]),
        };
        (writer, pieces)
    }

    /// The answer whose pieces `produce` writes, as it runs beside the answer
    /// for as long as that is sent: what a handler that makes them itself
    /// answers with. A client that goes away drops it.
    ///
    /// It is whole where `produce` ended its writer, and breaks off where it
    /// is done without, by a fault it hands on or a panic.
    #[must_use]
    pub fn produced<F, Fut>(self, capacity: usize, produce: F) -> Pieces
    where
        F: FnOnce(PieceWriter) -> Fut,
        Fut: Future<Output = Result<(), BodyError>> + Send + 'static,
    {
        self.made(capacity, None, produce)
    }

    /// The same, of a body of `length` bytes, which its head says in a
    /// `Content-Length`: a writer that writes more, or ends before, is told,
    /// and the answer breaks off.
    #[must_use]
    pub fn sized<F, Fut>(self, capacity: usize, length: u64, produce: F) -> Pieces
    where
        F: FnOnce(PieceWriter) -> Fut,
        Fut: Future<Output = Result<(), BodyError>> + Send + 'static,
    {
        self.made(capacity, Some(length), produce)
    }

    /// The answer whose body is `piece`, there already: a file an
    /// application keeps in memory, which it answers from where it is kept,
    /// and copies for no request.
    ///
    /// Its head says how long it is, and it is held to
    /// [`most`](Self::most) as any other: a piece longer breaks off.
    #[must_use]
    pub fn whole(self, piece: Piece) -> Pieces {
        let length = counted(&piece);
        self.sized(1, length, |mut writer| async move {
            // An empty body is ended at once: no host is sent a piece of
            // nothing.
            if !piece.is_empty() {
                writer.send_piece(piece).await?;
            }
            writer.end()
        })
    }

    /// The answer `produce` writes, of `length` bytes where one is said.
    fn made<F, Fut>(self, capacity: usize, length: Option<u64>, produce: F) -> Pieces
    where
        F: FnOnce(PieceWriter) -> Fut,
        Fut: Future<Output = Result<(), BodyError>> + Send + 'static,
    {
        let (mut writer, mut pieces) = self.channel(capacity);
        writer.length = length;
        if let Some(length) = length {
            let length = HeaderValue::from(length);
            pieces.headers.insert(CONTENT_LENGTH, length);
        }
        let producing = produce(writer);
        // A fault is seen by the answer that was not ended.
        pieces.producer = Some(Box::pin(async move {
            caught(producing).await.ok();
        }));
        pieces
    }
}

/// What the pieces of an answer are written to.
///
/// It is ended by [`end`](Self::end), and by nothing else: dropped before,
/// the answer breaks off, so that no part of a body is taken for the whole.
pub struct PieceWriter {
    pipe: Writer<Piece>,
    /// Whether it was ended.
    whole: Arc<AtomicBool>,
    written: u64,
    most: u64,
    /// How long its answer said it is, where it did.
    length: Option<u64>,
}

/// How much was written, and none of it.
impl fmt::Debug for PieceWriter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PieceWriter")
            .field("written", &self.written)
            .field("length", &self.length)
            .finish_non_exhaustive()
    }
}

impl PieceWriter {
    /// Writes `piece`, once there is room for it: a client that reads slowly
    /// holds back what writes to it.
    ///
    /// # Errors
    ///
    /// [`BodyError::Gone`] where the client went, [`BodyError::TooLarge`]
    /// where the answer would be longer than its bound, and
    /// [`BodyError::Longer`] where it would be longer than it said. The piece
    /// is not written then.
    pub fn send(
        &mut self,
        piece: impl Into<Vec<u8>>,
    ) -> impl Future<Output = Result<(), BodyError>> + Send + '_ {
        self.send_piece(Piece::from(piece.into()))
    }

    /// Writes `piece` as [`send`](Self::send) does: for bytes it shares with
    /// others, which are sent as they are and copied by nothing here.
    ///
    /// # Errors
    ///
    /// As [`send`](Self::send).
    pub fn send_piece(
        &mut self,
        piece: Piece,
    ) -> impl Future<Output = Result<(), BodyError>> + Send + '_ {
        let mut waiting = Some(piece);
        poll_fn(move |context| {
            let Some(piece) = waiting.take() else {
                return Poll::Ready(Ok(()));
            };
            let written = self.written.saturating_add(counted(&piece));
            if self.length.is_some_and(|length| written > length) {
                return Poll::Ready(Err(BodyError::Longer));
            }
            if written > self.most {
                return Poll::Ready(Err(BodyError::TooLarge { most: self.most }));
            }
            match self.pipe.put(piece, Some(context.waker())) {
                Ok(()) => {
                    self.written = written;
                    Poll::Ready(Ok(()))
                }
                Err((piece, Stuck::Full)) => {
                    waiting = Some(piece);
                    Poll::Pending
                }
                Err((_, Stuck::Gone)) => Poll::Ready(Err(BodyError::Gone)),
            }
        })
    }

    /// How many bytes are left of the length its answer said, where it said
    /// one: none once every one of them is written.
    #[must_use]
    pub fn left(&self) -> Option<u64> {
        self.length
            .map(|length| length.saturating_sub(self.written))
    }

    /// Whether the client went, so that nothing more is read.
    #[must_use]
    pub fn is_gone(&self) -> bool {
        self.pipe.is_gone()
    }

    /// Ends the answer, whole.
    ///
    /// # Errors
    ///
    /// [`BodyError::Shorter`] where less was written than the answer said it
    /// is long, which then breaks off.
    pub fn end(self) -> Result<(), BodyError> {
        if self.length.is_some_and(|length| self.written < length) {
            return Err(BodyError::Shorter);
        }
        self.whole.store(true, Ordering::Release);
        Ok(())
    }
}

/// An answer whose body is written piece by piece, which an [`AnswerStream`]
/// makes: `200` unless [`status`](Self::status) says otherwise, as
/// `application/octet-stream` unless [`media`](Self::media) says what it is.
///
/// It is sent as it is written, and so packed by nobody here: a handler that
/// wants it packed writes the bytes of `lunarlight-gzip`'s `Packer` and says
/// so in a `Content-Encoding`.
pub struct Pieces {
    pipe: Reader<Piece>,
    /// What writes it, run beside it.
    producer: Option<Boxed<'static, ()>>,
    /// Whether its writer ended it.
    whole: Arc<AtomicBool>,
    bounds: StreamBounds,
    logger: Box<Logger>,
    status: StatusCode,
    headers: HeaderMap,
}

/// How many pieces wait: nothing of what they are.
impl fmt::Debug for Pieces {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pieces")
            .field("waiting", &self.pipe.waiting())
            .field("produced", &self.producer.is_some())
            .finish_non_exhaustive()
    }
}

impl Pieces {
    /// The same answer, of `status`: a `206` of a part of a file, say.
    #[must_use]
    pub const fn status(mut self, status: StatusCode) -> Self {
        self.status = status;
        self
    }

    /// The same answer, said to be `media`.
    #[must_use]
    pub fn media(self, media: HeaderValue) -> Self {
        self.header(CONTENT_TYPE, media)
    }

    /// The same answer, with the header `name` of `value`, in place of any of
    /// its name.
    #[must_use]
    pub fn header(mut self, name: HeaderName, value: HeaderValue) -> Self {
        self.headers.insert(name, value);
        self
    }

    /// The bytes its host sends, whole within its time by `timer`, the
    /// host's.
    #[must_use]
    pub fn writing<T: Timer + Send + 'static>(self, timer: T) -> PiecesWriting {
        let within = self.bounds.within();
        PiecesWriting {
            pieces: self,
            late: Box::pin(async move { timer.sleep(within).await }),
            ended: false,
        }
    }
}

impl Pieces {
    /// The response whose body it is.
    pub(crate) fn response(mut self) -> Response {
        let mut response = empty(self.status);
        *response.headers_mut() = std::mem::take(&mut self.headers);
        held::hold(&mut response, Connection::Body(self));
        response
    }
}

impl Answer for Pieces {
    fn answer(self) -> Answered {
        self.response().answer()
    }
}

/// The bytes an answer's host sends, each piece once its client may be sent
/// it.
pub struct PiecesWriting {
    pieces: Pieces,
    late: Boxed<'static, ()>,
    ended: bool,
}

impl fmt::Debug for PiecesWriting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PiecesWriting")
            .field("pieces", &self.pieces)
            .finish_non_exhaustive()
    }
}

impl PiecesWriting {
    /// The next bytes to send, once there are any; nothing once the answer
    /// ended whole, and after a fault; and the fault it broke off by, after
    /// which its host breaks the connection off, so that its client does not
    /// take what it has for the whole.
    pub fn poll_piece(
        &mut self,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Piece, BodyError>>> {
        if self.ended {
            return Poll::Ready(None);
        }
        if let Poll::Ready(late) = self.poll_late(context) {
            return Poll::Ready(Some(Err(late)));
        }
        if let Some(producer) = &mut self.pieces.producer
            && producer.as_mut().poll(context).is_ready()
        {
            // Its writer is dropped with it, so the answer ends once what it
            // wrote is sent.
            self.pieces.producer = None;
        }
        match self.pieces.pipe.poll_next(context) {
            Poll::Ready(Some(piece)) => Poll::Ready(Some(Ok(piece))),
            Poll::Ready(None) if self.pieces.whole.load(Ordering::Acquire) => {
                self.ended = true;
                Poll::Ready(None)
            }
            Poll::Ready(None) => {
                self.broken(BodyError::Broken);
                Poll::Ready(Some(Err(BodyError::Broken)))
            }
            Poll::Pending => Poll::Pending,
        }
    }

    /// The fault of an answer whose time is over, once it is: what a host
    /// waits for beside a client that takes nothing, which would hold the
    /// answer for as long as it likes otherwise. The answer has ended then,
    /// as at any fault.
    ///
    /// A host polls it before [`poll_piece`](Self::poll_piece) answered an
    /// end or a fault, and not after.
    pub fn poll_late(&mut self, context: &mut Context<'_>) -> Poll<BodyError> {
        self.late.as_mut().poll(context).map(|()| {
            self.broken(BodyError::Late);
            BodyError::Late
        })
    }

    /// Ends in `fault`, which a line of the request's says.
    fn broken(&mut self, fault: BodyError) {
        self.ended = true;
        let logger = &self.pieces.logger;
        logger.warning(&format!("the answer broke off: {fault}"));
    }

    /// The next bytes to send, as [`poll_piece`](Self::poll_piece) says.
    pub fn piece(&mut self) -> impl Future<Output = Option<Result<Piece, BodyError>>> + Send + '_ {
        poll_fn(move |context| self.poll_piece(context))
    }
}

#[cfg(test)]
mod tests;
