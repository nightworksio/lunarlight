//! Connections a route holds open past its answer: a stream of server-sent
//! events, and a WebSocket. A host that can hold one carries it on after
//! the answer's head; a host that cannot is handed no application that
//! holds one, which the compiler checks. A body written piece by piece is
//! handed to its host beside them, and is held to an end.

#[cfg(any(feature = "sse", feature = "socket"))]
use std::any::TypeId;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

#[cfg(any(feature = "sse", feature = "socket"))]
use http::Method;

use crate::answer::Response;
#[cfg(any(feature = "sse", feature = "socket"))]
use crate::app::{App, Erased};
#[cfg(feature = "sse")]
use crate::events::{EventStream, Events};
#[cfg(any(feature = "sse", feature = "socket"))]
use crate::handler::Handler;
#[cfg(any(feature = "sse", feature = "socket"))]
use crate::router::RouteError;
use crate::stream::write::Pieces;
#[cfg(feature = "socket")]
use crate::upgrade::{Accepted, Upgrade};
#[cfg(any(feature = "sse", feature = "socket"))]
use crate::wiring::Wiring;
#[cfg(not(all(feature = "sse", feature = "socket")))]
use std::convert::Infallible;
#[cfg(not(all(feature = "sse", feature = "socket")))]
use std::marker::PhantomData;

/// What keeps a type outside this crate from saying it is a [`Hold`]: an
/// application holds a connection or it does not, and nothing else.
mod sealed {
    /// The one trait [`Hold`](super::Hold) is made of.
    pub trait Sealed {}
}

/// Whether an application holds a connection open past its answer, as its
/// type says: [`Unheld`] or [`Held`].
///
/// It is a type, and not a value, so that a host that holds no connection,
/// one that answers each request in a run of its own and lets go, says so
/// in its `serve`'s signature by taking an `App<C>`, which is an
/// `App<C, Unheld>`: an application that declared a stream or a socket is
/// an `App<C, Held>`, and does not build for it.
///
/// ```compile_fail
/// use lunarlight_moth::{App, EventStream, Events};
///
/// /// What a host that holds no connection serves.
/// fn serve<C: Send + Sync + 'static>(_: App<C>) {}
///
/// async fn feed(stream: EventStream) -> Events {
///     stream.channel(4).1
/// }
///
/// let app = App::new(()).events("/feed", feed).unwrap();
/// serve(app);
/// ```
pub trait Hold: sealed::Sealed + Send + Sync + 'static {}

/// An application whose every route answers its request and lets go: what
/// every host serves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unheld {}

/// An application one of whose routes holds a connection open past its
/// answer: what only a host that holds a connection serves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {}

impl sealed::Sealed for Unheld {}
impl Hold for Unheld {}
impl sealed::Sealed for Held {}
impl Hold for Held {}

/// A connection an answer holds open, which its host carries on once it has
/// sent the answer's head.
///
/// It is matched whole: a host names each kind it carries, so a kind added
/// here does not build in a host until the host carries it. Each kind is
/// here in every build, as Cargo turns a feature on for every crate of a
/// build once any one asks for it: a host built without `socket` that
/// names `Events` alone would break as soon as another crate turned
/// `socket` on. A feature decides only whether a kind can be made, and
/// without it the kind holds an [`Events`] or an [`Accepted`] that nothing
/// makes.
pub enum Connection {
    /// A stream of server-sent events, written as its host's timer paces
    /// it.
    Events(Events),
    /// A WebSocket, which its host runs once it has sent the `101`.
    Socket(Accepted),
    /// The rest of an answer that is written piece by piece, which its host
    /// sends as it is written. It ends with its answer and is held to a time,
    /// so an application that answers with one is no [`Held`]: a host that
    /// sends answers whole says so as it starts one, by leaving out
    /// [`Runs::streams`](crate::Runs::streams).
    Body(Pieces),
}

/// Its kind alone: what it carries is its client's.
impl fmt::Debug for Connection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.kind())
    }
}

impl Connection {
    /// Its kind's name: `Events`, `Socket` or `Body`.
    const fn kind(&self) -> &'static str {
        match *self {
            Self::Events(_) => "Events",
            Self::Socket(_) => "Socket",
            Self::Body(_) => "Body",
        }
    }

    /// The connection `response` holds, taken out of it, where it holds one:
    /// what a host that holds connections asks of each answer before it
    /// sends it.
    #[must_use]
    pub fn taken(response: &mut Response) -> Option<Self> {
        let slot = response.extensions_mut().remove::<Slot>()?;
        slot.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

impl Pieces {
    /// The body `response` is still to be written, taken out of it, where that
    /// is what it holds; any other connection is left where it is: what a host
    /// that holds no connection but such a body asks of each answer before it
    /// sends it.
    #[must_use]
    pub fn held_by(response: &Response) -> Option<Self> {
        let slot = response.extensions().get::<Slot>()?;
        let mut held = slot.0.lock().unwrap_or_else(PoisonError::into_inner);
        match held.take() {
            Some(Connection::Body(pieces)) => Some(pieces),
            other => {
                *held = other;
                None
            }
        }
    }
}

/// What makes a stand-in for a held connection as `Send`, and as little
/// else, as the connection it stands in for: a boxed `FnOnce` is neither
/// `Sync` nor unwind safe, as neither a stream nor a socket is. So nothing
/// that builds with the stand-in fails once the feature brings the
/// connection.
#[cfg(not(all(feature = "sse", feature = "socket")))]
type AsHeld = PhantomData<Box<dyn FnOnce() + Send>>;

/// A stream of server-sent events, in a build without the `sse` feature:
/// nothing makes one, and [`Connection::Events`] holds it so that a host's
/// match on a connection is the same whatever features a build turns on.
#[cfg(not(feature = "sse"))]
#[derive(Debug)]
pub struct Events(Infallible, AsHeld);

/// A WebSocket, in a build without the `socket` feature: nothing makes
/// one, and [`Connection::Socket`] holds it so that a host's match on a
/// connection is the same whatever features a build turns on.
#[cfg(not(feature = "socket"))]
#[derive(Debug)]
pub struct Accepted(Infallible, AsHeld);

/// Where an answer keeps the connection it holds, beside its response: the
/// `http` crate keeps a value there only where it can be cloned, so a clone
/// of a slot is the one connection, which one host takes once.
#[derive(Clone)]
pub(crate) struct Slot(Arc<Mutex<Option<Connection>>>);

/// Whether `response` holds a connection, and so has no body of its own.
#[cfg(feature = "caching")]
pub(crate) fn holds(response: &Response) -> bool {
    response.extensions().get::<Slot>().is_some()
}

/// `response`, holding `connection` for its host to carry on.
pub(crate) fn hold(response: &mut Response, connection: Connection) {
    response
        .extensions_mut()
        .insert(Slot(Arc::new(Mutex::new(Some(connection)))));
}

/// `response`, holding no connection: the answer to a `HEAD`, whose `GET`
/// would have held one.
pub(crate) fn let_go(response: &mut Response) {
    response.extensions_mut().remove::<Slot>();
}

/// The kind of connection a route was declared to hold, which the pipeline
/// puts beside each request it routes there: what an extractor that opens
/// one asks for, so that no other route opens one.
#[cfg(any(feature = "sse", feature = "socket"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Holds {
    /// A stream of events, declared with [`App::events`].
    #[cfg(feature = "sse")]
    Events,
    /// A WebSocket, declared with [`App::socket`].
    #[cfg(feature = "socket")]
    Socket,
}

#[cfg(any(feature = "sse", feature = "socket"))]
impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The application, with a `GET` of `template` that `handler` answers
    /// with a stream of server-sent events, which the route holds open: an
    /// [`EventStream`](crate::EventStream) the handler takes, made into
    /// [`Events`].
    ///
    /// The application holds a connection from then on, and is served by a
    /// host that can hold one alone. Every guard holds the request as it
    /// holds any other, before the handler sees it.
    ///
    /// # Errors
    ///
    /// As [`App::route`] says.
    #[cfg(feature = "sse")]
    pub fn events<F, Args>(self, template: &str, handler: F) -> Result<App<C, Held>, RouteError>
    where
        F: Handler<C, Args>,
    {
        self.streamed(Method::GET, template, Wiring::nothing(), handler)
    }

    /// The application, with `method` of `template` that `handler` may answer
    /// with a stream of server-sent events, as [`App::events`] has a `GET`
    /// answered, and wired to `wiring` as [`App::mounted`] says: for a
    /// protocol whose client posts a request and reads its answer as events.
    /// The handler may answer with anything else in the stream's place.
    ///
    /// # Errors
    ///
    /// As [`App::route`] says.
    #[cfg(feature = "sse")]
    pub fn streamed<F, Args>(
        self,
        method: Method,
        template: &str,
        wiring: Wiring,
        handler: F,
    ) -> Result<App<C, Held>, RouteError>
    where
        F: Handler<C, Args>,
    {
        self.holding::<Held>().held::<EventStream, _, _>(
            method,
            template,
            Holds::Events,
            wiring,
            handler,
        )
    }

    /// The application, with a `GET` of `template` that `handler` answers
    /// by upgrading it to a WebSocket, which the route holds open: an
    /// [`Upgrade`](crate::Upgrade) the handler takes, made into
    /// [`Upgraded`](crate::Upgraded).
    ///
    /// The application holds a connection from then on, and is served by a
    /// host that can hold one alone. Every guard holds the request as it
    /// holds any other, before the handler sees it: the `Origin` above all,
    /// as a browser opens a socket to any site a page asks it to, with that
    /// site's cookies.
    ///
    /// # Errors
    ///
    /// As [`App::route`] says.
    #[cfg(feature = "socket")]
    pub fn socket<F, Args>(self, template: &str, handler: F) -> Result<App<C, Held>, RouteError>
    where
        F: Handler<C, Args>,
    {
        self.holding::<Held>().held::<Upgrade, _, _>(
            Method::GET,
            template,
            Holds::Socket,
            Wiring::nothing(),
            handler,
        )
    }

    /// The application, with `method` of `template` answered by `handler`,
    /// wired to `wiring` too, each request it routes there carrying `holds`
    /// beside it, which gives the handler the `T` it opens the connection
    /// with.
    fn held<T, F, Args>(
        mut self,
        method: Method,
        template: &str,
        holds: Holds,
        wiring: Wiring,
        handler: F,
    ) -> Result<Self, RouteError>
    where
        T: 'static,
        F: Handler<C, Args>,
    {
        #[cfg(feature = "idempotency")]
        if self.scope.is_idempotent() {
            let written = template.to_owned();
            return Err(RouteError::Streamed { written });
        }
        let wiring = F::wiring().and(wiring).given(TypeId::of::<T>()).holding();
        let erased: Erased<C> = Box::new(move |mut incoming, context| {
            incoming.extensions_mut().insert(holds);
            handler.call(incoming, context)
        });
        self.add(method, template, wiring, erased)?;
        Ok(self)
    }
}

#[cfg(test)]
mod tests;
