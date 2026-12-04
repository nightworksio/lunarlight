//! The port a request is sent through, and the same port as a trait object.

use std::future::Future;
use std::sync::Arc;

pub use lunarlight_secret::Boxed;

use crate::error::HttpError;
use crate::request::Request;
use crate::response::Response;

/// One request, one response.
///
/// A plain trait whose method returns a `Send` future, with no `async-trait`
/// and no runtime named, so one implementation serves a threaded server, a
/// Worker and a Spin component alike (ADR-0002). Whatever stands between a
/// component and the network is one of these too, around another: a policy,
/// a recorder, something that tries again.
///
/// An implementation keeps what the request says of itself. It reads no more
/// than `most` bytes of a body, and answers without the body where there are
/// more. It connects to none but the `addresses` the request is held to. It
/// follows no redirect on such a request, because the next host was not
/// checked.
pub trait Http: Sync {
    /// The response to `request`.
    ///
    /// # Errors
    ///
    /// When nothing answered. A status code, a refusal among them, is a
    /// [`Response`] and never an error.
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send;
}

/// [`Http`] as a trait object: every `Http` is one.
///
/// `Http` itself cannot be made into an object, because its method returns a
/// future of a type of its own. This is the same port with the future boxed,
/// for the caller that chooses a client at run time. The port never boxes;
/// only the caller that asks for an object pays for one.
pub trait DynHttp: Sync {
    /// The response to `request`.
    ///
    /// # Errors
    ///
    /// When nothing answered, as [`Http::send`] says.
    fn send_boxed(&self, request: Request) -> Boxed<'_, Result<Response, HttpError>>;
}

impl<H: Http> DynHttp for H {
    fn send_boxed(&self, request: Request) -> Boxed<'_, Result<Response, HttpError>> {
        Box::pin(self.send(request))
    }
}

/// A trait object answers as the port it erases, so code generic over
/// [`Http`] takes a `&dyn DynHttp` or a `Box<dyn DynHttp>` as it takes any
/// other client, through the impls for references and boxes below.
impl Http for dyn DynHttp + '_ {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        self.send_boxed(request)
    }
}

/// The same for an object that may also be sent to another thread, which is
/// a type of its own.
impl Http for dyn DynHttp + Send + '_ {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        self.send_boxed(request)
    }
}

/// A borrowed client is a client.
impl<H: Http + ?Sized> Http for &H {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        (**self).send(request)
    }
}

/// An owned client is a client: `Box<dyn DynHttp>` is how a host hands over
/// the one it chose.
impl<H: Http + ?Sized> Http for Box<H> {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        (**self).send(request)
    }
}

/// A shared client is a client. What wraps one takes what it wraps, and by
/// then the client is usually behind a handle already. It asks `Send` of
/// what it shares because an `Arc` is `Sync`, as a port must be, only where
/// its content is both.
impl<H: Http + Send + ?Sized> Http for Arc<H> {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        (**self).send(request)
    }
}

#[cfg(test)]
mod tests;
