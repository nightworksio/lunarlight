//! A host in the test's own process.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr};

use http::Request;

use crate::{App, Hold, Peer, Response, StartError, Then, Unheld};

/// A host that runs an application in the test's own process, as every
/// real host runs it, with no runtime, no socket and no platform: the
/// ports are whatever the application's context was built with, such as
/// `lunarlight-testkit`'s fakes and a `lunarlight-cassette` replay of
/// recorded exchanges.
///
/// What it does is what every host does, so that what a test proves of the
/// application holds on a real host too: the start steps run once before
/// the first request; each request's body is read through [`Taken`](crate::Taken)
/// as far as the application reads one; a [`Peer`] is put beside each
/// request, loopback's unless the test names another or none; and the
/// work the application does after an answer is done, whole, before the
/// answer is handed back, as a host that may stop once it is done does it
/// ([`Then::Stops`]), so that a test sees what that work did.
///
/// A future made of fakes answers when it is first polled, so a test
/// polls each future here once, with `lunarlight-testkit`'s `answered`,
/// and needs no executor.
///
/// ```
/// use std::task::Poll;
///
/// use lunarlight_moth::{App, TestHost};
///
/// async fn hello() -> &'static str {
///     "hello"
/// }
///
/// let app = App::new(()).get("/hello", hello)?;
/// let Poll::Ready(host) = lunarlight_port::poll_once(TestHost::start(app)) else {
///     return Err("an application with no start steps starts when it is first polled".into());
/// };
/// let request = http::Request::get("/hello").header("host", "localhost").body(Vec::new())?;
/// let Poll::Ready(answer) = lunarlight_port::poll_once(host?.answer(request)) else {
///     return Err("a handler that answers at once answers when it is first polled".into());
/// };
/// assert_eq!(answer.status(), 200);
/// assert_eq!(answer.body(), b"hello");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct TestHost<C, K: Hold = Unheld> {
    app: App<C, K>,
    peer: Option<Peer>,
}

impl<C: Send + Sync + 'static, K: Hold> TestHost<C, K> {
    /// `app`, its start steps run, as a host runs them once before it
    /// hands the application a request; each request it answers comes
    /// from loopback's IPv4 address.
    ///
    /// # Errors
    ///
    /// [`StartError`] where a start step failed, as the application's
    /// [`App::start`] says.
    pub fn start(app: App<C, K>) -> impl Future<Output = Result<Self, StartError>> + Send {
        let started = app.start();
        async move {
            Ok(Self {
                app: started.await?,
                peer: Some(Peer::new(IpAddr::V4(Ipv4Addr::LOCALHOST))),
            })
        }
    }

    /// The same, each request it answers from `peer`, or with no client
    /// put beside it where `peer` is `None`: a host that cannot say where a
    /// request came from.
    #[must_use]
    pub fn peer(mut self, peer: Option<Peer>) -> Self {
        self.peer = peer;
        self
    }

    /// The application it runs, whose context the test reads its ports
    /// back from, and whose jobs it fires with [`App::fire`].
    #[must_use]
    pub const fn app(&self) -> &App<C, K> {
        &self.app
    }

    /// The answer to `request`: its body read as far as the application
    /// reads one, its client put beside it, answered by the application,
    /// and the work the application does after an answer done before the
    /// answer is handed back.
    pub fn answer(&self, request: Request<Vec<u8>>) -> impl Future<Output = Response> + Send + '_ {
        let (mut parts, body) = request.into_parts();
        let mut taken = self.app.taken(&parts.headers);
        taken.took(&body);
        if let Some(peer) = self.peer {
            parts.extensions.insert(peer);
        }
        let request = Request::from_parts(parts, taken.into_body());
        async move {
            let answer = self.app.answer(request).await;
            if let Some(after) = self.app.afterwards(Then::Stops) {
                after.await;
            }
            answer
        }
    }
}

/// The application, and the client each request comes from; the
/// application's `Debug` says nothing of its context's ports.
impl<C, K: Hold> fmt::Debug for TestHost<C, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TestHost")
            .field("app", &self.app)
            .field("peer", &self.peer)
            .finish()
    }
}

#[cfg(test)]
mod tests;
