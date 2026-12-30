//! What answers a platform's own calls on the port its clients' requests
//! arrive on, before the application does: a platform that hands a process
//! work that is no client's request, such as a trigger's invocation, over
//! the one port the process listens on.

use http::{Method, Request, Response};
use lunarlight_port::Boxed;

/// What takes some of the requests of a process before its application
/// does, which [`Opening::ahead`](crate::Opening::ahead) serves.
///
/// A request it takes is read as the application reads one, no further than
/// a byte past the application's limit and within the time a body is given,
/// and handed over whole. One that cannot be read is refused as the
/// application refuses it, and never reaches it. Each is counted among the
/// places of the process, and none among a client's, as it comes from the
/// platform and not from a client the application bounds.
///
/// It sees the request before the application's guards and routes, so what
/// it takes is what no client can send: a platform's calls reach a path no
/// route of its clients is forwarded to.
pub trait Ahead: Send + Sync + 'static {
    /// Whether the request of `method` to `path` is its own.
    fn takes(&self, method: &Method, path: &str) -> bool;

    /// The answer to `request`, which it takes, its body whole.
    fn answer(&self, request: Request<Vec<u8>>) -> Boxed<'_, Response<Vec<u8>>>;
}
