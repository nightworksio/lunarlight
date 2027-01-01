//! A response whose body is read as it arrives, and the port it comes
//! through.
//!
//! [`Http`](crate::Http) holds a whole body before it answers, which is
//! right for a document and wrong for a film or an export. A
//! [`StreamedHttp`] answers once the head is there and hands the body over a
//! piece at a time. Every rule of a whole body holds: a [`Streamed`] counts
//! what arrives against the most bytes its request reads, and refuses the
//! piece that would pass it, so no adapter counts for itself.

use std::fmt;
use std::future::ready;

use crate::capped::TooLong;
use crate::error::HttpError;
use crate::request::Request;
use crate::response::Response;

lunarlight_port::port! {
    /// The pieces of one response's body, in the order they arrive.
    ///
    /// An adapter writes one and hands it to [`Streamed::new`], which is
    /// what a caller reads from. Dropping it gives the rest of the body up,
    /// and the connection it came over with it.
    pub trait BodyPieces: Send {
        /// The next piece, or nothing once the body has ended.
        ///
        /// A piece may be empty, which is passed over. A call given up on
        /// before it answers loses nothing: what arrived meanwhile is the
        /// answer to the next one. It is not called again once it answered
        /// with the end or with an error.
        ///
        /// # Errors
        ///
        /// Where the body broke off, or nothing more came in the time the
        /// client gives it.
        fn piece(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, HttpError>> + Send => piece_boxed;
    }

    /// [`BodyPieces`] as a trait object: every `BodyPieces` is one.
    pub trait DynBodyPieces;
}

lunarlight_port::port! {
    /// One request, and a response whose body is read as it arrives.
    ///
    /// It is a port beside [`Http`](crate::Http), and not a method of it, so
    /// that a client whose host hands over nothing but whole bodies is not
    /// one: that is told where the code is built, and not as it runs.
    ///
    /// An implementation keeps what [`Http`](crate::Http) asks of one, to the
    /// end of the body: the most bytes, the addresses, no redirect of its
    /// own, and the times its policy sets, each of which runs on while the
    /// body is read.
    pub trait StreamedHttp: Sync {
        /// The response to `request`, once its head is there.
        ///
        /// # Errors
        ///
        /// When nothing answered. A failure after the head is the body's, and
        /// [`Streamed::piece`] says it.
        fn stream(&self, request: Request) -> impl Future<Output = Result<Streamed, HttpError>> + Send => stream_boxed;
    }

    /// [`StreamedHttp`] as a trait object: every `StreamedHttp` is one.
    pub trait DynStreamedHttp;
}

/// A response whose body is still arriving.
///
/// Its `Debug` shows the head and how much of the body was read, and none of
/// it.
pub struct Streamed {
    /// The head, with an empty body, and the most bytes that are read.
    head: Response,
    read: usize,
    rest: Rest,
}

/// What is left of a body.
enum Rest {
    Coming(Box<dyn DynBodyPieces>),
    Ended,
    TooLong,
    Failed(HttpError),
}

impl Streamed {
    /// The response `head`, its body in `pieces`, of which at most the
    /// head's [`most`](Response::most) bytes are read.
    ///
    /// For an adapter, which makes the head as it makes one of a whole
    /// response, [`within`](Response::within) what its request
    /// [`reads`](Request::reads). A body the head announces as longer is not
    /// read at all: the pieces are let go of, and the first one asked for is
    /// refused. The answer to a request that
    /// [is answered with none](crate::Method::answered_with_body) is
    /// [`bare`](Self::bare).
    #[must_use]
    pub fn new(head: Response, pieces: impl BodyPieces + 'static) -> Self {
        let most = u64::try_from(head.most).unwrap_or(u64::MAX);
        let long = head.announced_length().is_some_and(|length| length > most);
        let rest = if long {
            Rest::TooLong
        } else {
            Rest::Coming(Box::new(pieces))
        };
        Self::of(head, rest)
    }

    /// The response `head`, which has no body: a `HEAD`'s, whatever length it
    /// announces.
    #[must_use]
    pub fn bare(head: Response) -> Self {
        Self::of(head, Rest::Ended)
    }

    fn of(head: Response, rest: Rest) -> Self {
        Self {
            head: Response {
                body: Some(Vec::new()),
                ..head
            },
            read: 0,
            rest,
        }
    }

    /// The same response, its pieces handed on by what `wrap` makes of them:
    /// for what stands before a client and holds the body to a rule of its
    /// own, as a policy's deadline is. What is counted stays counted.
    #[must_use]
    pub fn around<P: BodyPieces + 'static>(
        self,
        wrap: impl FnOnce(Box<dyn DynBodyPieces>) -> P,
    ) -> Self {
        let rest = match self.rest {
            Rest::Coming(pieces) => Rest::Coming(Box::new(wrap(pieces))),
            rest => rest,
        };
        Self { rest, ..self }
    }

    /// The status, the headers and all they say, with an empty body in the
    /// place of the one still arriving.
    #[must_use]
    pub const fn head(&self) -> &Response {
        &self.head
    }

    /// How many bytes of the body were handed over.
    #[must_use]
    pub const fn read(&self) -> usize {
        self.read
    }

    /// The next piece of the body, never an empty one, or nothing once it has
    /// ended.
    ///
    /// Half a body may be all there is, so nothing read is used as a whole
    /// until this has answered with the end. The end is final, and so is an
    /// error: each call after it answers the same. A call given up on before
    /// it answers loses nothing.
    ///
    /// # Errors
    ///
    /// [`PieceError::TooLong`] in place of the piece that would pass the
    /// most bytes that are read, and [`PieceError::Unanswered`] where the
    /// body broke off or took too long.
    pub async fn piece(&mut self) -> Result<Option<Vec<u8>>, PieceError> {
        loop {
            let arrived = match &mut self.rest {
                Rest::Coming(pieces) => pieces.piece().await,
                Rest::Ended => return Ok(None),
                Rest::TooLong => return Err(PieceError::TooLong(TooLong::new(self.head.most))),
                Rest::Failed(error) => return Err(PieceError::Unanswered(error.clone())),
            };
            // What was coming is dropped as soon as no more of it is wanted,
            // and its connection with it.
            match arrived {
                Ok(Some(piece)) if piece.is_empty() => {}
                Ok(Some(piece)) if piece.len() > self.head.most.saturating_sub(self.read) => {
                    self.rest = Rest::TooLong;
                }
                Ok(Some(piece)) => {
                    self.read = self.read.saturating_add(piece.len());
                    return Ok(Some(piece));
                }
                Ok(None) => self.rest = Rest::Ended,
                Err(error) => self.rest = Rest::Failed(error),
            }
        }
    }

    /// The response with what is left of its body, read to its end, as
    /// [`Http::send`](crate::Http::send) answers one: without its body where
    /// that is longer than is read.
    ///
    /// # Errors
    ///
    /// Where the body broke off or took too long.
    pub async fn whole(mut self) -> Result<Response, HttpError> {
        let mut body = Vec::new();
        let body = loop {
            match self.piece().await {
                Ok(Some(piece)) => body.extend_from_slice(&piece),
                Ok(None) => break Some(body),
                Err(PieceError::TooLong(_)) => break None,
                Err(PieceError::Unanswered(error)) => return Err(error),
            }
        };
        Ok(Response { body, ..self.head })
    }
}

/// A whole response as one that arrives, its body in one piece: for a fake,
/// and for a recorded answer. One without its body was too long, and is
/// still.
impl From<Response> for Streamed {
    fn from(mut response: Response) -> Self {
        let rest = match response.body.take() {
            Some(body) => Rest::Coming(Box::new(Held(Some(body)))),
            None => Rest::TooLong,
        };
        Self::of(response, rest)
    }
}

/// A body held whole.
struct Held(Option<Vec<u8>>);

impl BodyPieces for Held {
    fn piece(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, HttpError>> + Send {
        ready(Ok(self.0.take()))
    }
}

impl fmt::Debug for Streamed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Streamed")
            .field("status", &self.head.status)
            .field("headers", &self.head.headers)
            .field("read", &self.read)
            .finish_non_exhaustive()
    }
}

/// Why there is no next piece of a body.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PieceError {
    /// The body is longer than is read. It is no failure of the request, and
    /// what was handed over is the start of the body.
    TooLong(TooLong),
    /// The body broke off, or took too long.
    Unanswered(HttpError),
}

impl PieceError {
    /// The kind of the error, in `snake_case`: `too_long`, or how far the
    /// request got, as [`HttpError::kind`] names it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::TooLong(long) => long.kind(),
            Self::Unanswered(error) => error.kind(),
        }
    }
}

impl fmt::Display for PieceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong(long) => long.fmt(f),
            Self::Unanswered(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for PieceError {}

#[cfg(test)]
mod tests;
