//! The port a request is sent through, and the same port as a trait object.

pub use lunarlight_port::Boxed;

use crate::error::HttpError;
use crate::request::Request;
use crate::response::Response;

lunarlight_port::port! {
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
    /// checked. One that opens its own connections holds the opening, and
    /// never the answer, to the request's `connect` where it carries one.
    ///
    /// A reference to a client, a `Box` of one and an `Arc` of one are each a
    /// client: `Box<dyn DynHttp>` is how a host hands over the one it chose,
    /// and what wraps a client usually holds it behind a handle already.
    pub trait Http: Sync {
        /// The response to `request`.
        ///
        /// # Errors
        ///
        /// When nothing answered. A status code, a refusal among them, is a
        /// [`Response`] and never an error.
        fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send => send_boxed;
    }

    /// [`Http`] as a trait object: every `Http` is one.
    ///
    /// `Http` itself cannot be made into an object, because its method returns a
    /// future of a type of its own. This is the same port with the future boxed,
    /// for the caller that chooses a client at run time. The port never boxes;
    /// only the caller that asks for an object pays for one.
    ///
    /// A `dyn DynHttp` is an [`Http`] again, so code generic over `Http` takes
    /// a `&dyn DynHttp` or a `Box<dyn DynHttp>` as it takes any other client.
    pub trait DynHttp;
}

#[cfg(test)]
mod tests;
