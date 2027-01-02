//! A proxy that opens tunnels, HTTP's `CONNECT`, to where a policy lets
//! them go and nowhere else.
//!
//! What a client asks for is read and judged by `lunarlight-egress`; this
//! accepts the connections, dials the addresses that were judged and copies
//! each side to the other, each step within a bound of its own.

use std::fmt;
use std::future::{Future, poll_fn};
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::num::{NonZeroU32, NonZeroUsize};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use lunarlight_egress::outward::{InwardError, ends_at};
use lunarlight_egress::{Egress, OPENED, Policy, Resolver, Timeout, Tunnel, TunnelError, Tunnels};
use lunarlight_native::clients::{Clients, PerClient, given_up};
use lunarlight_native::{BuildError, Carrying, SystemResolver};
use lunarlight_port::{Raced, first};
use lunarlight_socket::Dial;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout};
use zeroize::Zeroizing;

use crate::native::TokioDialer;
use crate::wire::Wire;

mod copied;

use copied::{Moved, Stopped, copied};

/// How long the loop rests after an accept that failed for want of
/// something, as file handles are, so that it does not spin until there is
/// one.
const REST: Duration = Duration::from_millis(100);

/// How long, and how many bytes, a client that was refused may still send
/// before its connection is closed. A socket closed with bytes unread is
/// reset, and the client then loses the answer that says why.
const LINGER: Duration = Duration::from_secs(1);
const LINGERING: u64 = 64 * 1024;

/// How many of those bytes are read at a time.
const PASSED: usize = 4_096;

/// A port that a route is asked to. No packet is sent to it.
const DISCARD: u16 = 9;

/// What hands a proxy its clients' connections.
trait Accepts {
    /// The next connection, once one is made, and the address it is made from.
    fn poll_accept(
        &mut self,
        context: &mut Context<'_>,
    ) -> Poll<io::Result<(TcpStream, SocketAddr)>>;
}

impl Accepts for TcpListener {
    fn poll_accept(
        &mut self,
        context: &mut Context<'_>,
    ) -> Poll<io::Result<(TcpStream, SocketAddr)>> {
        Self::poll_accept(self, context)
    }
}

/// How a [`TunnelProxy`] holds its clients. Each bound has a default, so a
/// proxy nobody tuned is a bounded one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TunnelBounds {
    /// The most connections at a time, tunnels and those that ask for one:
    /// 512. The next one waits to be accepted.
    ///
    /// They are all clients' together: one that keeps connecting can take
    /// each place, unless [`per_client`](Self::per_client) is set.
    pub most: NonZeroU32,
    /// How many of those one client may hold, or as many as there are where
    /// it is not set, as by default.
    ///
    /// A client is the address that connects, an IPv6 one by its network. One
    /// connection more is closed as it is accepted, before a byte of it is
    /// read, and the application is told [`TunnelNote::Crowded`].
    pub per_client: Option<PerClient>,
    /// How long a client may take to send its request's head, and to take
    /// the answer: 10 seconds.
    pub head: Timeout,
    /// How long a tunnel may be open with no byte moved either way: 5
    /// minutes. A tunnel one side of which has ended is held to it too.
    pub quiet: Timeout,
    /// How long a tunnel may be open in all, or as long as its sides keep
    /// it where there is none, as by default.
    pub life: Option<Timeout>,
    /// How long the tunnels that are open are given once the proxy is told
    /// to stop, before they are cut: 10 seconds.
    pub grace: Duration,
}

impl TunnelBounds {
    /// The bounds where nothing says otherwise.
    pub const STANDARD: Self = Self {
        most: NonZeroU32::MIN.saturating_add(511),
        per_client: None,
        head: Timeout::seconds::<10>(),
        quiet: Timeout::seconds::<300>(),
        life: None,
        grace: Duration::from_secs(10),
    };
}

impl Default for TunnelBounds {
    fn default() -> Self {
        Self::STANDARD
    }
}

/// A proxy that opens the tunnels its clients ask for with HTTP's
/// `CONNECT`, held to a policy.
///
/// **It asks who its clients are only where its [`Tunnels`] do**, by the
/// logins in [`Admits::Logins`](lunarlight_egress::Admits::Logins). With
/// [`Admits::Anyone`](lunarlight_egress::Admits::Anyone), whoever reaches its
/// listener may open every tunnel the policy allows, so bind it where its
/// clients alone reach it: on loopback, or on a network that holds nobody
/// else.
///
/// A client that sends no login that is let in is refused before a name is
/// looked up or a connection made for it. It holds its place until it is
/// told so, as every client does, and the application is told of it by its
/// address. The listener has no TLS: a login is read by whoever reads the
/// network between a client and the proxy.
///
/// How many connections a client has at once is bounded, and how often it
/// tries a login is not: give out passwords that are drawn, which nobody
/// guesses.
///
/// Each client's head is read within a time and a size, and judged by
/// [`Egress::tunnelling`]. The host's name is looked up once, and the tunnel
/// is dialled to the addresses that were judged and to no other, through the
/// policy's own proxy where it names one. Then each side is copied to the
/// other, 16 KiB at a time each way, until both have ended: a side that has
/// said all it has to say still hears the other out.
///
/// **It never leads back to this machine**, whatever the policy allows,
/// unless the policy names the host ([`Policy::one_label`]), as `localhost`.
/// The addresses this machine has are asked of the system for each tunnel, so
/// nobody has to list them. An address that is this machine's only from
/// outside, as its public one behind a translator is, is known to nothing
/// here: [`Policy::own`] names it.
///
/// A policy that allows internal addresses opens each of them that is not
/// this machine's: every host of the network, and the address a cloud hands
/// its machines their credentials at, where its port is one of the
/// [`Tunnels`]. Name the hosts such a policy is for with [`Policy::only`].
///
/// ```no_run
/// use lunarlight_egress::{Admits, Hosts, Login, Policy, Tunnels};
/// use lunarlight_egress_tokio::TunnelProxy;
/// use lunarlight_secret::Secret;
///
/// # async fn run(user: String, password: String) -> Result<(), Box<dyn std::error::Error>> {
/// let policy = Policy::STANDARD.only(Hosts::new(["api.example.com"])?);
/// let login = Login::new(Secret::new(user), Secret::new(password))?;
/// let tunnels = Tunnels::https(Admits::Logins(vec![login]));
/// let proxy = TunnelProxy::new(policy, tunnels)?;
/// let listener = tokio::net::TcpListener::bind("127.0.0.1:3128").await?;
/// // Until the process ends; an application that stops hands its signal over.
/// let stop = std::future::pending();
/// proxy.serve(listener, stop, |note| println!("{note}")).await;
/// # Ok(())
/// # }
/// ```
pub struct TunnelProxy<R = SystemResolver> {
    egress: Egress<(), Arc<R>>,
    resolver: Arc<R>,
    native: TokioDialer,
    tunnels: Tunnels,
    bounds: TunnelBounds,
    answer: Answer,
}

/// What a client whose tunnel is refused is answered with.
type Answer = Box<dyn Fn(&TunnelError) -> Vec<u8> + Send + Sync>;

impl TunnelProxy {
    /// A proxy that opens `tunnels` where `policy` lets them go, looking
    /// names up as this machine does.
    ///
    /// # Errors
    ///
    /// When the policy leaves names unchecked, or its roots, its identity
    /// or its proxy cannot be read, as [`BuildError`] says.
    pub fn new(policy: Policy, tunnels: Tunnels) -> Result<Self, BuildError> {
        let resolver = SystemResolver::within(policy.connect.get());
        Self::resolving(resolver, policy, tunnels)
    }
}

impl<R: Resolver + Send + 'static> TunnelProxy<R> {
    /// A proxy that opens `tunnels` where `policy` lets them go, looking
    /// names up through `resolver`.
    ///
    /// # Errors
    ///
    /// As [`new`](TunnelProxy::new).
    pub fn resolving(resolver: R, policy: Policy, tunnels: Tunnels) -> Result<Self, BuildError> {
        let native = TokioDialer::new(&policy)?;
        let resolver = Arc::new(resolver);
        Ok(Self {
            egress: Egress::new((), Arc::clone(&resolver), policy),
            resolver,
            native,
            tunnels,
            bounds: TunnelBounds::STANDARD,
            answer: Box::new(TunnelError::answer),
        })
    }

    /// The same proxy, a client whose tunnel is refused answered with what
    /// `answer` writes: a whole HTTP/1.1 response, after which the connection
    /// is closed.
    ///
    /// By default it is [`TunnelError::answer`], which repeats nothing of the
    /// request. What `answer` writes is sent as it is, so what it repeats is
    /// its own to choose: a refusal holds the host of a port that was
    /// refused, and in an [`InwardError`] the internal address a name stands for
    /// or the resolver's words, which are for the proxy's log and tell a
    /// client of the network inside. [`TunnelError::answer_saying`] changes the
    /// words alone and keeps the status and the fields a client reads; an
    /// answer written whole keeps the `Proxy-Authenticate` of a `407`, or no
    /// client knows to send its login, and is never a `2xx`, which tells a
    /// client its tunnel is open.
    ///
    /// ```
    /// use lunarlight_egress::{Admits, Policy, TunnelError, Tunnels};
    /// use lunarlight_egress_tokio::TunnelProxy;
    ///
    /// let proxy = TunnelProxy::new(Policy::STANDARD, Tunnels::https(Admits::Anyone))?
    ///     .answering(|refused| match refused {
    ///         TunnelError::Login => refused.answer_saying("sign in to the proxy first"),
    ///         _ => refused.answer(),
    ///     });
    /// # drop(proxy);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn answering(
        self,
        answer: impl Fn(&TunnelError) -> Vec<u8> + Send + Sync + 'static,
    ) -> Self {
        Self {
            answer: Box::new(answer),
            ..self
        }
    }

    /// The same proxy, its clients held to `bounds`.
    #[must_use]
    pub fn bounded(self, bounds: TunnelBounds) -> Self {
        Self { bounds, ..self }
    }

    /// Opens the tunnels the clients of `listener` ask for, until `stop` is
    /// done; then accepts no other, gives the ones that are open
    /// [`grace`](TunnelBounds::grace) to end, and cuts what is left.
    ///
    /// `note` is told of every connection as it ends, and of every accept
    /// that failed: a line for the log, which holds no secret. It is called
    /// between a connection's end and its place being given back, so it
    /// should not wait. A connection cut at the end of the grace is not
    /// told of, and those closed for [`per_client`](TunnelBounds::per_client)
    /// are told of together, once a minute at most.
    pub async fn serve(
        self,
        listener: TcpListener,
        stop: impl Future<Output = ()>,
        note: impl Fn(TunnelNote) + Send + Sync + 'static,
    ) {
        Box::pin(self.serving(listener, stop, note)).await;
    }

    async fn serving(
        self,
        mut listener: impl Accepts,
        stop: impl Future<Output = ()>,
        note: impl Fn(TunnelNote) + Send + Sync + 'static,
    ) {
        let most = usize::try_from(self.bounds.most.get()).unwrap_or(usize::MAX);
        let places = Arc::new(Semaphore::new(most.min(Semaphore::MAX_PERMITS)));
        let clients = self.bounds.per_client.map(Clients::new).map(Arc::new);
        let began = Instant::now();
        let grace = self.bounds.grace;
        let (proxy, note) = (Arc::new(self), Arc::new(note));
        let mut open = JoinSet::new();
        let mut stop = pin!(stop);
        loop {
            // A place is taken before a connection is accepted, so one there
            // is no place for waits where it costs the process nothing.
            let taken = first(stop.as_mut(), Arc::clone(&places).acquire_owned()).await;
            let Raced::Other(Ok(place)) = taken else {
                break;
            };
            let accepted = first(
                stop.as_mut(),
                poll_fn(|context| listener.poll_accept(context)),
            )
            .await;
            match accepted {
                Raced::One(()) => break,
                Raced::Other(Ok((client, from))) => {
                    let seated = clients
                        .as_ref()
                        .map(|clients| clients.seat(from.ip(), began.elapsed()))
                        .transpose();
                    match seated {
                        Ok(seat) => {
                            let (proxy, note) = (Arc::clone(&proxy), Arc::clone(&note));
                            open.spawn(async move {
                                let end = proxy.carry(client, from).await;
                                note(TunnelNote::Ended(end));
                                drop((seat, place));
                            });
                        }
                        // The connection is closed as it is dropped here.
                        Err(crowded) => {
                            if let Some(line) = crowded.line() {
                                note(TunnelNote::Crowded(line));
                            }
                        }
                    }
                }
                // One its own client gave up on says nothing of the next.
                Raced::Other(Err(error)) if given_up(&error) => {}
                Raced::Other(Err(error)) => {
                    note(TunnelNote::Unaccepted(error.to_string()));
                    let rested = first(stop.as_mut(), tokio::time::sleep(REST)).await;
                    if let Raced::One(()) = rested {
                        break;
                    }
                }
            }
            // The connections that ended are let go of as the proxy runs.
            while open.try_join_next().is_some() {}
        }
        drop(listener);
        let ended = async { while open.join_next().await.is_some() {} };
        // What is still open is cut as the set is dropped.
        timeout(grace, ended).await.unwrap_or_default();
    }

    /// Answers the one connection `client`, made from `from`: opens the
    /// tunnel it asks for and copies each side to the other, or tells it why
    /// not. It is what [`serve`](Self::serve) does with each it accepts, for
    /// an application that accepts them itself, which then bounds how many
    /// there are, and how many of one client, itself.
    pub async fn carry(&self, client: TcpStream, from: SocketAddr) -> TunnelEnd {
        // Bytes are handed on as they come. A socket that will not be told
        // so carries them all the same.
        client.set_nodelay(true).unwrap_or_default();
        Box::pin(self.carried(client, from)).await
    }

    async fn carried<S>(&self, mut client: S, from: SocketAddr) -> TunnelEnd
    where
        S: AsyncRead + AsyncWrite + Unpin + Send,
    {
        let mut end = TunnelEnd {
            client: from.ip(),
            to: None,
            how: TunnelHow::Broken,
            sent: 0,
            received: 0,
        };
        let opened = self.opened(&mut client, &mut end.to).await;
        let (host, ahead) = match opened {
            Ok(opened) => opened,
            Err(refused) => {
                if let TunnelError::UnlistedPort { host, port } = &refused {
                    end.to = Some((host.clone(), *port));
                }
                let answer = (self.answer)(&refused);
                let told = timeout(self.bounds.head.get(), told(&mut client, &answer));
                // A client that is gone, or takes no answer, is told nothing.
                told.await.unwrap_or(Ok(())).unwrap_or_default();
                end.how = TunnelHow::Refused(refused);
                return end;
            }
        };
        let answered = timeout(self.bounds.head.get(), written(&mut client, OPENED)).await;
        if !matches!(answered, Ok(Ok(()))) {
            return end;
        }
        let moved = Moved::default();
        let copying = copied(client, ahead, host, &moved, self.bounds.quiet.get());
        let stopped = match self.bounds.life {
            Some(life) => timeout(life.get(), copying).await.unwrap_or(Stopped::Over),
            None => copying.await,
        };
        end.how = match stopped {
            Stopped::Ended => TunnelHow::Closed,
            Stopped::Quiet => TunnelHow::Quiet,
            Stopped::Over => TunnelHow::Over,
            Stopped::Broken => TunnelHow::Broken,
        };
        end.sent = moved.sent();
        end.received = moved.received();
        end
    }

    /// The host `client` asks for a tunnel to, connected, and the bytes the
    /// client sent after its request; `to` is where it asked to go, once
    /// that is known.
    async fn opened<S>(
        &self,
        client: &mut S,
        to: &mut Option<(String, u16)>,
    ) -> Result<(Wire, Zeroizing<Vec<u8>>), TunnelError>
    where
        S: AsyncRead + Unpin + Send,
    {
        let head = timeout(self.bounds.head.get(), self.head(client)).await;
        let (tunnel, ahead) = head.unwrap_or(Err(TunnelError::Late))?;
        *to = Some((tunnel.dial().host().to_owned(), tunnel.dial().port()));
        // The lookup and the connection are within `connect` together. They
        // are on the heap, as a client's future holds them.
        let dialled = Box::pin(async {
            let dial = self.judged(tunnel).await?;
            let wire = self.native.wire(&dial, Carrying::Https).await;
            wire.map_err(|error| TunnelError::unreached(&error))
        });
        let connect = self.egress.policy().connect.get();
        let host = timeout(connect, dialled).await;
        Ok((host.unwrap_or(Err(TunnelError::TimedOut))?, ahead))
    }

    /// The tunnel `client` asks for, and what it sent after its request.
    ///
    /// The bytes are read into a buffer as long as a head may be, made once
    /// and wiped, since a head may carry a credential for the proxy.
    async fn head<S>(&self, client: &mut S) -> Result<(Tunnel, Zeroizing<Vec<u8>>), TunnelError>
    where
        S: AsyncRead + Unpin + Send,
    {
        let mut received = Zeroizing::new(vec![0; self.tunnels.most()]);
        let mut held = 0_usize;
        loop {
            let so_far = received.get(..held).unwrap_or_default();
            if let Some(tunnel) = self.tunnels.read(so_far)? {
                let ahead = so_far.get(tunnel.head()..).unwrap_or_default();
                let ahead = Zeroizing::new(ahead.to_vec());
                return Ok((tunnel, ahead));
            }
            // A head as long as it may be is refused above, so there is room.
            let room = received.get_mut(held..).unwrap_or_default();
            match client.read(room).await {
                Ok(read) if read > 0 => held = held.saturating_add(read),
                _ => return Err(TunnelError::Cut),
            }
        }
    }

    /// The dial `tunnel` comes to, held to the addresses that were judged,
    /// none of them this machine's own unless the policy names the host.
    async fn judged(&self, tunnel: Tunnel) -> Result<Dial, TunnelError> {
        let mut dial = self.egress.tunnelling(tunnel).await?.dial().clone();
        if dial.addresses.is_none() {
            // A policy that allows internal addresses looks nothing up. The
            // host is looked up here then, once, so that what it stands for
            // is judged and dialled, and nothing it stands for later.
            let found = if let Some(written) = dial.address() {
                vec![written]
            } else {
                let found = self.resolver.addresses(dial.host()).await;
                found.map_err(|why| TunnelError::Inward(InwardError::Unresolved(why)))?
            };
            if found.is_empty() {
                return Err(TunnelError::Inward(InwardError::Nowhere));
            }
            dial.addresses = Some(found);
            dial = self
                .egress
                .dialing(dial)
                .await
                .map_err(TunnelError::Inward)?;
        }
        let named = self.egress.policy().one_label.names(dial.host());
        let mut addresses = dial.addresses.iter().flatten().copied();
        match addresses.find(|address| !named && here(*address)) {
            Some(own) => Err(TunnelError::Inward(InwardError::Own(own))),
            None => Ok(dial),
        }
    }
}

/// What it opens and how it holds its clients.
impl<R> fmt::Debug for TunnelProxy<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TunnelProxy")
            .field("tunnels", &self.tunnels)
            .field("bounds", &self.bounds)
            .finish_non_exhaustive()
    }
}

/// Whether a connection to `address` ends at this machine: it is loopback,
/// or no address, which a system connects to itself, or an address one of
/// its interfaces has.
///
/// Where the system says neither, as it has no handle left to be asked with,
/// it is taken for one that does: a tunnel is refused rather than let back in.
fn here(address: IpAddr) -> bool {
    here_or(ends_at(address), held)
}

/// Whether `address` is this machine's on any system, or one that is `held`.
/// A system need not let a socket take a loopback address: one without IPv6
/// has none.
fn here_or(address: IpAddr, held: impl FnOnce(IpAddr) -> bool) -> bool {
    address.is_loopback() || address.is_unspecified() || held(address)
}

/// Whether one of this machine's interfaces has `address`, which a system says
/// by letting a socket take it.
///
/// Where a connection to it would come from says less: to the second address
/// of an interface it comes from the first. It is asked only where a system is
/// set to let a socket take any address, as one that shares an address with
/// another machine may be.
fn held(address: IpAddr) -> bool {
    // An address of the documentation's, which no machine has.
    let nobody_s = match address {
        IpAddr::V4(_) => IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1)),
        IpAddr::V6(_) => IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1)),
    };
    let taken = |address: IpAddr| UdpSocket::bind((address, 0));
    match taken(address) {
        Ok(_) => taken(nobody_s).is_err() || leaves_from(address),
        Err(error) => unsaid(error.kind(), taken(Ipv4Addr::UNSPECIFIED.into()).is_ok()),
    }
}

/// Whether a socket that could not take an address for `why` leaves it unsaid
/// that this machine has it, where other sockets `can` still be made: a system
/// without IPv6 makes none for an IPv6 address, and has none.
fn unsaid(why: io::ErrorKind, can: bool) -> bool {
    why != io::ErrorKind::AddrNotAvailable && !can
}

/// Whether a connection to `address` would come from that same address, asked
/// of a datagram socket that is pointed at it, which sends nothing.
fn leaves_from(address: IpAddr) -> bool {
    let any = match address {
        IpAddr::V4(_) => IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        IpAddr::V6(_) => IpAddr::V6(Ipv6Addr::UNSPECIFIED),
    };
    let from = || {
        let socket = UdpSocket::bind((any, 0))?;
        socket.connect((address, DISCARD))?;
        socket.local_addr()
    };
    from().is_ok_and(|from: SocketAddr| from.ip() == address)
}

/// `bytes`, all of them written to `client`.
async fn written<S: AsyncWrite + Unpin>(client: &mut S, bytes: &[u8]) -> io::Result<()> {
    client.write_all(bytes).await?;
    client.flush().await
}

/// Why its tunnel was refused, told to `client` in `answer`, and what it
/// still sends read for a moment, so that it hears the answer out.
async fn told<S>(client: &mut S, answer: &[u8]) -> io::Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    written(client, answer).await?;
    client.shutdown().await?;
    let lingered = timeout(LINGER, passed_over(client.take(LINGERING))).await;
    lingered.unwrap_or(Ok(()))
}

/// Reads all that `from` still says and keeps none of it. What is left of a
/// head that was refused may carry a credential for the proxy, so the buffer
/// it goes by in is wiped as the head's own is.
async fn passed_over(mut from: impl AsyncRead + Unpin) -> io::Result<()> {
    let mut held = Zeroizing::new(vec![0; PASSED]);
    while NonZeroUsize::new(from.read(held.as_mut_slice()).await?).is_some() {}
    Ok(())
}

/// What a [`TunnelProxy`] tells its application of: each a line for the
/// log, written by its `Display`, which holds no secret.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TunnelNote {
    /// A connection ended.
    Ended(TunnelEnd),
    /// A connection could not be accepted, by the system's own words.
    Unaccepted(String),
    /// Connections were closed as their client holds as many as one may
    /// ([`TunnelBounds::per_client`]): how many since this was last said, and
    /// which client was last. It is said once a minute at most, so that no
    /// client fills the log.
    Crowded(String),
}

impl fmt::Display for TunnelNote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ended(end) => end.fmt(f),
            Self::Unaccepted(why) => write!(f, "a connection could not be accepted: {why}"),
            Self::Crowded(line) => f.write_str(line),
        }
    }
}

/// How one client's connection to a [`TunnelProxy`] went.
///
/// It says where the tunnel went by its host and its port, and holds
/// nothing else the client sent: no login in a target, which is refused, no
/// field of the head and no byte of the tunnel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TunnelEnd {
    /// The address the client connected from.
    pub client: IpAddr,
    /// The host and the port it asked for, where it asked for one that can
    /// be read. One that sent no login that is let in has none: where it
    /// asked to go is not read.
    pub to: Option<(String, u16)>,
    /// How it ended.
    pub how: TunnelHow,
    /// How many bytes of the tunnel the host was sent.
    pub sent: u64,
    /// How many bytes of the tunnel the client was sent.
    pub received: u64,
}

impl fmt::Display for TunnelEnd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "tunnel from {}", self.client)?;
        if let Some((host, port)) = &self.to {
            write!(f, " to {host} port {port}")?;
        }
        match &self.how {
            // By its kind: a refusal's own words may say what a resolver
            // said, and an address of this network.
            TunnelHow::Refused(why) => write!(f, " refused: {}", why.kind()),
            how => write!(
                f,
                " {}: {} bytes sent, {} received",
                how.kind(),
                self.sent,
                self.received
            ),
        }
    }
}

/// How a client's connection to a [`TunnelProxy`] ended.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TunnelHow {
    /// No tunnel was opened, and the client was told why.
    Refused(TunnelError),
    /// Both sides ended what they had to say.
    Closed,
    /// No byte moved either way for [`TunnelBounds::quiet`].
    Quiet,
    /// It was open for [`TunnelBounds::life`].
    Over,
    /// One side broke the connection off.
    Broken,
}

impl TunnelHow {
    /// The kind, in `snake_case`: a refusal's is `refused`, whose own kind
    /// says why.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Refused(_) => "refused",
            Self::Closed => "closed",
            Self::Quiet => "quiet",
            Self::Over => "over",
            Self::Broken => "broken",
        }
    }
}

#[cfg(test)]
mod tests;
