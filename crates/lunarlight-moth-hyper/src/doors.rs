//! The listeners of a process: the one it is told, and any beside it, each
//! with what is served through it.

use std::collections::VecDeque;
use std::fmt;
use std::future::poll_fn;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::task::{Context, Poll};

use http::{Request, Response};
use hyper::body::Incoming;
use lunarlight_clock::SystemClock;
use lunarlight_moth::{App, Runs, StartError};
use lunarlight_port::Boxed;
use lunarlight_rand::SystemRandom;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
#[cfg(feature = "tls")]
use tokio_rustls::TlsAcceptor;

use crate::ahead::Ahead;
use crate::body::{Carrying, Sent, respond};
use crate::connections::Protocols;
use crate::error::HostError;
use crate::redirecting::ToTls;
#[cfg(feature = "tls")]
use crate::tls::Tls;
use crate::wakes::Wakes;

/// What hands over the connections a process accepts.
pub(crate) trait Listener: Send + 'static {
    /// A connection.
    type Stream: AsyncRead + AsyncWrite + Unpin + Send + 'static;

    /// The next connection, once one is made, and the address of the
    /// client that made it, where the listener knows one. One it hands over
    /// is lost to nobody who stops asking before it did.
    fn poll_accept(
        &mut self,
        context: &mut Context<'_>,
    ) -> Poll<io::Result<(Self::Stream, Option<IpAddr>)>>;
}

impl Listener for TcpListener {
    type Stream = TcpStream;

    fn poll_accept(
        &mut self,
        context: &mut Context<'_>,
    ) -> Poll<io::Result<(TcpStream, Option<IpAddr>)>> {
        Self::poll_accept(self, context)
            .map(|accepted| accepted.map(|(stream, client)| (stream, Some(client.ip()))))
    }
}

/// An application of its own served beside the process's, its context's type
/// forgotten.
pub(crate) trait Aside: Send + Sync {
    /// The answer to `request`, over the connection `carrying` is of.
    fn asked(
        self: Arc<Self>,
        request: Request<Incoming>,
        carrying: Carrying,
    ) -> Boxed<'static, Response<Sent>>;
}

impl<C: Send + Sync + 'static> Aside for App<C> {
    fn asked(
        self: Arc<Self>,
        request: Request<Incoming>,
        mut carrying: Carrying,
    ) -> Boxed<'static, Response<Sent>> {
        // It starts with no job, and a job of the process's own application is
        // none of its to wake.
        carrying.wakes = Wakes::none();
        Box::pin(async move { respond(&self, request, &carrying).await })
    }
}

/// What is served through a listener.
#[derive(Clone)]
pub(crate) enum Through {
    /// The process's application, in plain text.
    App,
    /// The process's application in plain text, with what takes the
    /// platform's own calls before it.
    Ahead(Arc<dyn Ahead>),
    /// The process's application, over TLS the process ends.
    #[cfg(feature = "tls")]
    Tls(Arc<Secured>),
    /// A redirect to where it is served over TLS.
    Redirect(Arc<ToTls>),
    /// An application of its own.
    Aside(Arc<dyn Aside>),
}

/// The TLS of a listener: what makes a connection of it, and where its
/// certificate is from.
#[cfg(feature = "tls")]
pub(crate) struct Secured {
    pub(crate) acceptor: TlsAcceptor,
    pub(crate) tls: Tls,
}

impl Through {
    /// The process's application over `tls`, which offers `protocols`.
    #[cfg(feature = "tls")]
    pub(crate) fn over(tls: Tls, protocols: Protocols) -> Self {
        let acceptor = tls.acceptor(protocols);
        Self::Tls(Arc::new(Secured { acceptor, tls }))
    }

    /// What the host's line says it does, before the address it does it on.
    const fn said(&self) -> &'static str {
        match self {
            Self::App | Self::Ahead(_) => "listening on",
            #[cfg(feature = "tls")]
            Self::Tls(_) => "listening over TLS on",
            Self::Redirect(_) => "redirecting to TLS on",
            Self::Aside(_) => "serving an application beside it on",
        }
    }

    /// Whether it is another application than the process's, whose connections
    /// have places of their own.
    pub(crate) const fn is_aside(&self) -> bool {
        matches!(self, Self::Aside(_))
    }
}

/// A listener, and what is served through it.
pub struct Door<L> {
    pub(crate) listener: L,
    pub(crate) through: Through,
}

impl Door<TcpListener> {
    /// The line that says where it listens, where the system knows.
    pub(crate) fn said(&self) -> Option<String> {
        let address = self.listener.local_addr().ok()?;
        Some(format!("{} {address}", self.through.said()))
    }
}

/// Listeners whose connections share their places.
pub(crate) struct Doors<L>(VecDeque<Door<L>>);

impl<L: Listener> Doors<L> {
    /// `doors` parted: those the process's application is behind, and those of
    /// an application aside.
    pub(crate) fn parted(doors: Vec<Door<L>>) -> (Self, Self) {
        let (aside, own) = doors
            .into_iter()
            .partition::<VecDeque<_>, _>(|door| door.through.is_aside());
        (Self(own), Self(aside))
    }

    /// The next connection of whichever has one, what it is served through and
    /// its client's address where that is known.
    ///
    /// Each is asked in turn, the one that handed the last connection over
    /// after every other, so one that always has a next shuts out none.
    pub(crate) async fn accept(&mut self) -> io::Result<(L::Stream, Option<IpAddr>, Through)> {
        poll_fn(|context| {
            let mut asked = self.0.iter_mut().enumerate();
            let first = asked.find_map(|(at, door)| match door.listener.poll_accept(context) {
                Poll::Ready(accepted) => Some((at, accepted, door.through.clone())),
                Poll::Pending => None,
            });
            let Some((at, accepted, through)) = first else {
                return Poll::Pending;
            };
            self.0.rotate_left(at.saturating_add(1));
            Poll::Ready(accepted.map(|(stream, client)| (stream, client, through)))
        })
        .await
    }
}

/// Where a process listens beside its own address: an address, which it
/// listens on as it starts, or a listener that is there already, as one a
/// supervisor handed the process.
#[derive(Debug)]
pub enum At {
    /// An address of the machine.
    Address(SocketAddr),
    /// A listener.
    Listener(TcpListener),
}

impl From<SocketAddr> for At {
    fn from(address: SocketAddr) -> Self {
        Self::Address(address)
    }
}

impl From<TcpListener> for At {
    fn from(listener: TcpListener) -> Self {
        Self::Listener(listener)
    }
}

/// What starts an application served aside.
type Starting =
    Box<dyn FnOnce() -> Boxed<'static, Result<Arc<dyn Aside>, StartError>> + Send + Sync>;

/// What is to be served through a listener, before the process starts.
pub(crate) enum Serves {
    Through(Through),
    /// The process's application over TLS, which offers the protocols the
    /// process is told.
    #[cfg(feature = "tls")]
    Tls(Tls),
    Aside(Starting),
}

/// A listener beside the one a process serves its application on, and what is
/// served through it: what [`Server::beside`](crate::Server::beside) and a
/// native host's own `beside` take, as many as there are.
///
/// ```
/// use std::net::SocketAddr;
///
/// use lunarlight_moth::App;
/// use lunarlight_moth_hyper::{Beside, Server, ToTls};
///
/// // This machine's probes ask a port no client reaches.
/// let health = App::new(()).liveness("/livez")?;
/// let probes: SocketAddr = "127.0.0.1:9000".parse()?;
/// // Whoever comes in plain text is sent on to TLS.
/// let plain: SocketAddr = "0.0.0.0:80".parse()?;
/// let server = Server::new()
///     .beside(Beside::redirect(plain, ToTls::to("https://notes.example")?))
///     .beside(Beside::other(probes, health));
/// # drop(server);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// The process listens on each before its application starts, and serves
/// nothing where one of them cannot be listened on. As it stops it accepts no
/// connection of any, and gives those there are its grace.
pub struct Beside {
    at: At,
    serves: Serves,
}

/// Where it listens.
impl fmt::Debug for Beside {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Beside")
            .field("at", &self.at)
            .finish_non_exhaustive()
    }
}

impl Beside {
    /// The process's application in plain text at `at` as well, as on another
    /// address of the machine. Its connections share the places of the
    /// others.
    #[must_use]
    pub fn app(at: impl Into<At>) -> Self {
        Self::through(at, Through::App)
    }

    /// The process's application at `at` as well, over `tls`. Its connections
    /// share the places of the others.
    #[cfg(feature = "tls")]
    #[must_use]
    pub fn tls(at: impl Into<At>, tls: Tls) -> Self {
        Self {
            at: at.into(),
            serves: Serves::Tls(tls),
        }
    }

    /// A redirect at `at`, in plain text: each request is answered `308`, and
    /// sent on to the place it named at one of the origins of `to`. The
    /// application is handed none of them. Its connections share the places of
    /// the application's.
    #[must_use]
    pub fn redirect(at: impl Into<At>, to: ToTls) -> Self {
        Self::through(at, Through::Redirect(Arc::new(to)))
    }

    /// Another application at `at`, in plain text: the health routes alone, or
    /// what only an operator is to reach, on an address nobody else does.
    ///
    /// It is an application of its own: none of the process's routes, guards
    /// and limits are its, and it is started before the process's. It answers
    /// requests and holds no connection open, and one that keeps a job, a queue
    /// or work after its answers does not start.
    ///
    /// Sixteen connections to such listeners are served at a time, on places of
    /// their own, so that a probe is answered while clients hold every other
    /// place. [`per_client`](crate::Connections::per_client) does not count
    /// them.
    #[must_use]
    pub fn other<D: Send + Sync + 'static>(at: impl Into<At>, app: App<D>) -> Self {
        let starting: Starting = Box::new(move || {
            Box::pin(async move {
                let app = app.random(SystemRandom).clock(SystemClock);
                let app = app.start(Runs::nothing().streams()).await?;
                let app: Arc<dyn Aside> = Arc::new(app);
                Ok(app)
            })
        });
        Self {
            at: at.into(),
            serves: Serves::Aside(starting),
        }
    }

    fn through(at: impl Into<At>, through: Through) -> Self {
        Self {
            at: at.into(),
            serves: Serves::Through(through),
        }
    }

    /// It, listening, and its application started where it has one. TLS offers
    /// `protocols`.
    async fn opened(self, protocols: Protocols) -> Result<Door<TcpListener>, HostError> {
        // Nothing offers a protocol where no listener speaks TLS.
        #[cfg(not(feature = "tls"))]
        let _ = protocols;
        let listener = match self.at {
            At::Listener(listener) => listener,
            At::Address(address) => TcpListener::bind(address).await.map_err(HostError::Bind)?,
        };
        let through = match self.serves {
            Serves::Through(through) => through,
            #[cfg(feature = "tls")]
            Serves::Tls(tls) => Through::over(tls, protocols),
            Serves::Aside(starting) => Through::Aside(starting().await.map_err(HostError::Start)?),
        };
        Ok(Door { listener, through })
    }
}

/// What a process serves through its listeners, before it starts.
pub struct Opening {
    /// Through the one it is told.
    pub(crate) first: Serves,
    /// Those beside it.
    pub(crate) beside: Vec<Beside>,
}

impl Opening {
    /// The application in plain text, on one listener.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            first: Serves::Through(Through::App),
            beside: Vec::new(),
        }
    }

    /// The doors of a process told to listen on `listener`, each listening.
    /// TLS offers `protocols`.
    ///
    /// # Errors
    ///
    /// [`HostError::Bind`] and [`HostError::Start`], as each listener has them.
    pub async fn opened(
        self,
        listener: TcpListener,
        protocols: Protocols,
    ) -> Result<Vec<Door<TcpListener>>, HostError> {
        let first = Beside {
            at: At::Listener(listener),
            serves: self.first,
        };
        let mut doors = Vec::new();
        for beside in std::iter::once(first).chain(self.beside) {
            doors.push(beside.opened(protocols).await?);
        }
        Ok(doors)
    }

    /// Serves the application over `tls` through the listener it is told.
    #[cfg(feature = "tls")]
    pub fn tls(&mut self, tls: Tls) {
        self.first = Serves::Tls(tls);
    }

    /// Serves the application through the listener it is told, in plain
    /// text, with `ahead` taking the platform's own calls before it.
    pub fn ahead(&mut self, ahead: Arc<dyn Ahead>) {
        self.first = Serves::Through(Through::Ahead(ahead));
    }

    /// Serves what `beside` says on a listener of its own as well.
    pub fn beside(&mut self, beside: Beside) {
        self.beside.push(beside);
    }
}

impl Default for Opening {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use std::task::Waker;

    use super::*;

    /// A listener that hands over as many connections as it holds.
    struct Holding(u32);

    impl Listener for Holding {
        type Stream = tokio::io::DuplexStream;

        fn poll_accept(
            &mut self,
            _: &mut Context<'_>,
        ) -> Poll<io::Result<(Self::Stream, Option<IpAddr>)>> {
            let Some(left) = self.0.checked_sub(1) else {
                return Poll::Pending;
            };
            self.0 = left;
            Poll::Ready(Ok((tokio::io::duplex(1).0, None)))
        }
    }

    /// A listener that answers, each time it is asked, as a test gave it: with
    /// a connection, a failure or none yet, which is all it has in the end.
    struct Told(VecDeque<Option<io::Result<()>>>);

    impl Listener for Told {
        type Stream = tokio::io::DuplexStream;

        fn poll_accept(
            &mut self,
            _: &mut Context<'_>,
        ) -> Poll<io::Result<(Self::Stream, Option<IpAddr>)>> {
            let told = self.0.pop_front().flatten();
            told.map_or(Poll::Pending, |told| {
                Poll::Ready(told.map(|()| (tokio::io::duplex(1).0, None)))
            })
        }
    }

    /// What the next connection of `doors` is served through, or how it was
    /// not accepted; none where none has one, and whoever waited is gone.
    fn asked<L: Listener>(doors: &mut Doors<L>) -> Option<Result<&'static str, io::ErrorKind>> {
        let mut accepting = std::pin::pin!(doors.accept());
        match accepting
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Ready(Ok((_, _, through))) => Some(Ok(through.said())),
            Poll::Ready(Err(error)) => Some(Err(error.kind())),
            Poll::Pending => None,
        }
    }

    /// The same, where none fails.
    fn next(doors: &mut Doors<Holding>) -> Option<&'static str> {
        asked(doors).map(Result::unwrap)
    }

    /// A door that sends whoever comes through it to TLS.
    fn redirecting<L>(listener: L) -> Door<L> {
        let to = ToTls::to("https://notes.example").unwrap();
        let through = Through::Redirect(Arc::new(to));
        Door { listener, through }
    }

    #[test]
    fn a_listener_that_always_has_a_next_shuts_out_no_other() {
        let door = |listener, through| Door { listener, through };
        let (mut doors, mut aside) = Doors::parted(vec![
            door(Holding(3), Through::App),
            door(Holding(0), Through::App),
            redirecting(Holding(2)),
        ]);
        assert_eq!(next(&mut aside), None);
        let (app, redirect) = ("listening on", "redirecting to TLS on");
        let handed: Vec<_> = std::iter::from_fn(|| next(&mut doors)).collect();
        assert_eq!(handed, [app, redirect, app, redirect, app]);
    }

    #[test]
    fn a_listener_is_asked_after_every_other_once_it_answered_though_it_failed() {
        let there = || Some(Ok(()));
        let fails = Some(Err(io::ErrorKind::ConnectionAborted.into()));
        let own = Told(VecDeque::from([fails, there(), there(), None, there()]));
        let other = Told(VecDeque::from([None, there(), there(), None, there()]));
        let through = Through::App;
        let own = Door {
            listener: own,
            through,
        };
        let mut doors = Doors(VecDeque::from([own, redirecting(other)]));
        let (app, redirect) = (Some(Ok("listening on")), Some(Ok("redirecting to TLS on")));
        // The other had none yet, so the one that failed is asked again.
        assert_eq!(
            asked(&mut doors),
            Some(Err(io::ErrorKind::ConnectionAborted))
        );
        assert_eq!(asked(&mut doors), app);
        assert_eq!(
            [(); 3].map(|()| asked(&mut doors)),
            [redirect, app, redirect]
        );
        // Whoever waited for one stopped, and each has its turn still.
        assert_eq!(asked(&mut doors), None);
        assert_eq!([(); 2].map(|()| asked(&mut doors)), [app, redirect]);
        assert_eq!(asked(&mut doors), None);
    }

    #[test]
    fn an_application_aside_is_parted_from_the_process_s() {
        let aside = Through::Aside(Arc::new(App::new(())));
        let door = |through| Door {
            listener: Holding(1),
            through,
        };
        let (mut own, mut others) = Doors::parted(vec![door(aside), door(Through::App)]);
        assert_eq!(next(&mut own), Some("listening on"));
        assert_eq!(
            next(&mut others),
            Some("serving an application beside it on")
        );
        assert_eq!((next(&mut own), next(&mut others)), (None, None));
    }

    #[tokio::test]
    async fn a_listener_that_cannot_be_and_an_application_that_does_not_start_are_said() {
        let taken = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = taken.local_addr().unwrap();
        let refused = Beside::app(address)
            .opened(Protocols::One)
            .await
            .err()
            .unwrap();
        assert_eq!(refused.kind(), "bind");
        let failing = App::new(()).starting("cache", async {
            Err::<(), _>(io::Error::other("the cache refused"))
        });
        let free: SocketAddr = "127.0.0.1:0".parse().unwrap();
        let beside = Beside::other(free, failing);
        assert_eq!(
            format!("{beside:?}"),
            "Beside { at: Address(127.0.0.1:0), .. }"
        );
        assert_eq!(
            beside.opened(Protocols::One).await.err().unwrap().kind(),
            "start"
        );
        let door = Beside::app(taken).opened(Protocols::One).await.unwrap();
        assert_eq!(door.said().unwrap(), format!("listening on {address}"));
    }
}
