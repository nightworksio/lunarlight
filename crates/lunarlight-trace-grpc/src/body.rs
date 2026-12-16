//! The body of a request, sent whole in one frame, and an answer's read
//! with its trailers.

use std::convert::Infallible;
use std::future::poll_fn;
use std::pin::Pin;
use std::task::{Context, Poll};

use bytes::Bytes;
use hyper::HeaderMap;
use hyper::body::{Body, Frame, Incoming, SizeHint};

/// A body held whole, sent as one frame of data.
pub(crate) struct Whole(Option<Bytes>);

impl Whole {
    /// The body of `bytes`.
    pub(crate) fn new(bytes: Vec<u8>) -> Self {
        Self(Some(Bytes::from(bytes)))
    }
}

impl Body for Whole {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        Poll::Ready(self.0.take().map(|bytes| Ok(Frame::data(bytes))))
    }

    fn is_end_stream(&self) -> bool {
        self.0.is_none()
    }

    fn size_hint(&self) -> SizeHint {
        let length = self.0.as_ref().map_or(0, Bytes::len);
        SizeHint::with_exact(u64::try_from(length).unwrap_or(u64::MAX))
    }
}

/// What an answer's body held: its bytes, none where there were more than
/// were read, and its trailers.
pub(crate) struct Read {
    pub(crate) bytes: Option<Vec<u8>>,
    pub(crate) trailers: HeaderMap,
}

/// The body `incoming`, read to its end, and its trailers, which gRPC says
/// its status in; neither where it holds more than `most` bytes, as no
/// more of it is read.
///
/// # Errors
///
/// Where the connection broke off before the body ended.
pub(crate) async fn read(mut incoming: Incoming, most: usize) -> Result<Read, hyper::Error> {
    let mut bytes = Vec::new();
    let mut trailers = HeaderMap::new();
    while let Some(frame) = poll_fn(|context| Pin::new(&mut incoming).poll_frame(context)).await {
        let frame = frame?;
        match frame.into_data() {
            Ok(data) => {
                if bytes.len().saturating_add(data.len()) > most {
                    // Longer than what is read: the rest is left unread,
                    // and the answer is handed back without its body, or
                    // its trailers, which come after it.
                    return Ok(Read {
                        bytes: None,
                        trailers: HeaderMap::new(),
                    });
                }
                bytes.extend_from_slice(&data);
            }
            Err(frame) => {
                if let Ok(more) = frame.into_trailers() {
                    trailers.extend(more);
                }
            }
        }
    }
    Ok(Read {
        bytes: Some(bytes),
        trailers,
    })
}

#[cfg(test)]
mod tests;
