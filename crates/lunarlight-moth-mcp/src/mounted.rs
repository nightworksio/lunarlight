//! An application that serves its tools at a route.

use std::convert::Infallible;
use std::sync::Arc;

use http::Method;
use lunarlight_moth::{App, Extract, Held, Hold, Incoming, RouteError, Wiring};

use crate::endpoint::Endpoint;
use crate::progress::Progress;
use crate::server::Mcp;

/// The guard of a server anyone may call: one whose tools read what is
/// public, or that listens on its user's own machine alone.
///
/// It is named where the server is mounted, so that a server open to
/// everyone says it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anyone;

impl<C> Extract<C> for Anyone {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(_: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(Self)
    }
}

/// An application whose tools an assistant calls.
///
/// It is a trait of its own, so that the core names no feature crate; it is
/// over the application's context, `C`, as the guard and the tools are.
pub trait Mounted<C>: Sized {
    /// The application, with a `POST` of `template` that `mcp` answers, each
    /// with JSON, to a request the guard `G` lets past. `/mcp` is the usual
    /// path. Any host serves it.
    ///
    /// `G` is an extractor the application chooses, such as the one its
    /// admission of access tokens gives, and a request it refuses is
    /// answered with its refusal, a `401` with its challenge, before the
    /// body is read. [`Anyone`] is the guard of a server that has none. What
    /// one caller may do and another may not, a tool's own extractors say.
    ///
    /// A tool that takes a `Progress` has nobody to tell here, and the
    /// application does not start.
    ///
    /// # Errors
    ///
    /// As `App::route` says.
    fn mcp<G>(self, template: &str, mcp: Mcp<C>) -> Result<Self, RouteError>
    where
        G: Extract<C> + 'static;

    /// The application as [`mcp`](Self::mcp) has it, but that a call whose
    /// client asks to be told of its progress is answered with a stream of
    /// events, its progress before its answer.
    ///
    /// The application holds a connection from then on, and is served by a
    /// host that can hold one alone.
    ///
    /// # Errors
    ///
    /// As `App::route` says.
    fn mcp_streamed<G>(self, template: &str, mcp: Mcp<C>) -> Result<App<C, Held>, RouteError>
    where
        G: Extract<C> + 'static;
}

impl<C: Send + Sync + 'static, K: Hold> Mounted<C> for App<C, K> {
    fn mcp<G>(self, template: &str, mcp: Mcp<C>) -> Result<Self, RouteError>
    where
        G: Extract<C> + 'static,
    {
        let (endpoint, wiring) = Endpoint::<C, G>::of(mcp);
        self.mounted::<_, (G,)>(Method::POST, template, wiring, endpoint)
    }

    fn mcp_streamed<G>(self, template: &str, mcp: Mcp<C>) -> Result<App<C, Held>, RouteError>
    where
        G: Extract<C> + 'static,
    {
        let (endpoint, wiring) = Endpoint::<C, G>::of(mcp);
        let wiring = wiring.giving::<Progress>();
        self.streamed::<_, (G,)>(Method::POST, template, wiring, endpoint.streaming())
    }
}
