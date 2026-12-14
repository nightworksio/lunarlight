//! A request's body read within the application's limit, and a response's
//! body handed to `hyper` whole.

use std::convert::Infallible;
use std::future::poll_fn;
use std::pin::{Pin, pin};
use std::task::{Context, Poll};

use http::{Request, Response};
use hyper::body::{Body, Bytes, Frame, SizeHint};
use lunarlight_moth::{App, Taken, Unserved};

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
/// A body that cannot be read, cut short or written wrongly, is answered
/// as [`Unserved::Unread`], and the application never sees the request: a
/// handler handed half a body would act on what was never sent.
pub(crate) async fn respond<C, B>(app: &App<C>, request: Request<B>) -> Response<Whole>
where
    C: Send + Sync + 'static,
    B: Body<Data = Bytes>,
{
    let (parts, body) = request.into_parts();
    let taken = app.taken(&parts.headers);
    let response = match read(body, taken).await {
        Ok(bytes) => app.answer(Request::from_parts(parts, bytes)).await,
        Err(_) => Unserved::Unread.response(),
    };
    response.map(Whole::new)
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

/// A response's body, handed to `hyper` in one frame.
#[derive(Debug)]
pub(crate) struct Whole(Option<Bytes>);

impl Whole {
    /// The body `bytes`; none at all where they are empty.
    fn new(bytes: Vec<u8>) -> Self {
        Self((!bytes.is_empty()).then(|| Bytes::from(bytes)))
    }
}

impl Body for Whole {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        Poll::Ready(self.get_mut().0.take().map(|bytes| Ok(Frame::data(bytes))))
    }

    fn is_end_stream(&self) -> bool {
        self.0.is_none()
    }

    fn size_hint(&self) -> SizeHint {
        let length = self.0.as_ref().map_or(0, Bytes::len);
        SizeHint::with_exact(u64::try_from(length).unwrap_or(u64::MAX))
    }
}

#[cfg(test)]
mod tests;
