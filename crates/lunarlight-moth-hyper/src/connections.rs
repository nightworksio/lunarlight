//! How a native process holds the connections its clients make: a number,
//! a time and a way of speaking for each, all of them with a default, so
//! that a server nobody tuned is a bounded one.

use std::num::NonZeroU32;
use std::time::Duration;

use lunarlight_native::clients::PerClient;

/// How many connections a process serves at a time, unless it is told: half
/// of the 1,024 files a process may usually have open, which leaves the
/// other half to its database, its files and the connections it makes.
const MOST_CONNECTIONS: NonZeroU32 = match NonZeroU32::new(512) {
    Some(most) => most,
    None => NonZeroU32::MIN,
};

/// How many of those a stream or a WebSocket may hold, unless it is told:
/// half of them.
const HELD: u32 = MOST_CONNECTIONS.get() / 2;

/// How long a client has to send a request's head, unless it is told.
const HEAD: Duration = Duration::from_secs(30);

/// How long a client has to send a request's body, unless it is told.
const BODY: Duration = Duration::from_secs(30);

/// How long a write may make no progress, unless it is told.
const STALLED: Duration = Duration::from_secs(30);

/// How long a message of a WebSocket may take to be written, unless it is told:
/// a mebibyte in it asks for 9 kilobytes a second, which a phone on a poor
/// connection reads.
const MESSAGE: Duration = Duration::from_mins(2);

/// How long a connection is kept, unless it is told.
const LIFE: Duration = Duration::from_mins(5);

/// How long a listener that could not accept rests, unless it is told.
const REST: Duration = Duration::from_millis(100);

/// Whether a connection carries one request after another, unless it is
/// told.
const KEPT: bool = true;

/// What becomes of a connection that finds no place, unless it is told.
const FULL: Full = Full::Waits;

/// What a connection may speak, unless it is told.
const PROTOCOLS: Protocols = Protocols::One;

/// How long work under way is given to finish as a process stops, unless it
/// is told.
pub const GRACE: Duration = Duration::from_secs(20);

/// How the connections of a native process are held.
///
/// Made with [`Connections::new`], and each field set after. They are the
/// application's numbers and not its platform's, so they are written in its
/// code and read from no variable of the environment.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_moth_hyper::{Connections, Server};
///
/// let mut connections = Connections::new();
/// connections.held = 400;
/// connections.body = Duration::from_secs(120);
/// let server = Server::new().connections(connections);
/// ```
///
/// Together they let go of a client that is slow, silent or gone, and none of
/// them stops one client that keeps connecting from taking every place. A
/// process on the internet with no proxy in front sets
/// [`per_client`](Self::per_client), and [`Full::Closes`] where whoever runs it
/// asks it from the machine itself. One behind a proxy has the proxy limit
/// each client, which refuses it before it costs this process anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Connections {
    /// How many connections are served at a time: 512 unless it is set, for
    /// a process that may have 1,024 files open. A stream or a WebSocket is
    /// one of them for as long as it is open.
    ///
    /// The next connection waits for a place and is not refused, unless
    /// [`full`](Self::full) says otherwise: its client is connected by the
    /// operating system, and its answer is late. The host says so, once a
    /// minute at most.
    ///
    /// Each request may hold its body in memory, so the most the process
    /// holds for its clients is this many of `Limits::body`, times
    /// [`Protocols::OneAndTwo`]'s `streams` where HTTP/2 is spoken.
    pub most: NonZeroU32,
    /// What becomes of a connection made while every place is taken: it waits,
    /// [`Full::Waits`], unless it is set.
    pub full: Full,
    /// How many may be open at a time, a stream of events or a WebSocket: 256
    /// unless it is set, half of `most`. One of them lasts for hours and a
    /// request for moments, so without a bound of their own they could fill
    /// the process, its health checks shut out with the rest.
    ///
    /// One more is answered `503`, `lunarlight_moth::Unserved::Crowded`, in
    /// place of the application's answer, and the host says so, once a
    /// minute at most. An application whose every client holds a WebSocket
    /// raises it, and `most` with it.
    pub held: u32,
    /// How many places one client may hold at a time: as many as there are,
    /// unless it is set. It is off by default because an address is not
    /// always one client's: behind a proxy that `App::trusting` does not name
    /// every client has the proxy's, and all of them would be held to one's
    /// places.
    ///
    /// ```
    /// use std::num::NonZeroU32;
    ///
    /// use lunarlight_moth_hyper::{Connections, Server};
    /// use lunarlight_native::clients::PerClient;
    ///
    /// let twenty = NonZeroU32::new(20).ok_or("twenty is not zero")?;
    /// let mut connections = Connections::new();
    /// connections.per_client = Some(PerClient::new(twenty));
    /// let server = Server::new().connections(connections);
    /// # drop(server);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// A client is the address that connects, and what it holds is each of its
    /// connections, one that carries a stream or a WebSocket among them. One
    /// more is closed as soon as it is accepted, before a byte of it is read.
    /// [`PerClient::clients`] is set no lower than [`most`](Self::most).
    ///
    /// A connection of a proxy that `App::trusting` names is not counted, as
    /// it carries the requests of many clients. Each request it carries is,
    /// for the client the proxy names: until it is answered, and for as long
    /// as an answer is written piece by piece, or its stream or its WebSocket
    /// is open. One more is answered `429`,
    /// `lunarlight_moth::Unserved::Crowding`, before its body is read. The
    /// time a client takes to read an answer is then the proxy's to bound.
    ///
    /// Requests a proxy passed on without a client that can be read, as where
    /// a client wrote half a header, share the places of one, the proxy's.
    /// Those a proxy sends for itself, with no such header, take none.
    ///
    /// The log says at `warning` that a client was refused, once a minute
    /// however many were, with the last one's address, an IPv6 one's network:
    /// an operator blocks a client by it. Who may read the log reads who the
    /// client was.
    pub per_client: Option<PerClient>,
    /// How long a client has to send a request's head, from when the
    /// connection could carry one to the head's last byte: thirty seconds
    /// unless it is set. A connection that has not sent one by then is
    /// closed with no answer.
    ///
    /// It is one time for both, so it is the longest a connection stays
    /// idle between two requests too. A proxy that keeps its connections
    /// idle for longer meets a closed one as it sends the next request:
    /// set this above the proxy's own time. A connection of HTTP/2 is held
    /// to it until its client's first bytes.
    ///
    /// Where the process ends TLS itself, a client has as long again to finish
    /// the handshake before it.
    pub head: Duration,
    /// How long a client has to send a request's body, from its head to its
    /// last byte: thirty seconds unless it is set. A body that has not
    /// arrived by then is the application's to refuse, `408`, and an
    /// HTTP/1.1 connection is closed after that answer.
    ///
    /// It is the whole body's time and not a read's, so a client that sends
    /// a byte now and then does not make it longer. The application's
    /// default limit of a mebibyte asks for 35 kilobytes a second: one that
    /// raises `Limits::body` raises this with it.
    pub body: Duration,
    /// How long a write to a client may make no progress before its
    /// connection is closed: thirty seconds unless it is set. A client that
    /// stops reading its answer, a stream or a WebSocket would keep its
    /// place for ever otherwise; one that reads slowly is written to for as
    /// long as it reads at all, but for a WebSocket's
    /// [`message`](Self::message).
    pub stalled: Duration,
    /// How long a message of a WebSocket may take to be written, from its first
    /// byte to its last, before the socket is broken off: two minutes unless it
    /// is set. The work that sent it is told so.
    ///
    /// It is the whole message's time and not a write's, so a client that reads
    /// a byte now and then, which [`stalled`](Self::stalled) lets go on, does
    /// not hold the work and what it sends for as long as it likes. Two minutes
    /// write a mebibyte to a phone that reads 9 kilobytes a second: an
    /// application that sends more at once to such clients raises it.
    ///
    /// Once the process stops, what is being written has five seconds more,
    /// `lunarlight_moth::CLOSING`.
    pub message: Duration,
    /// How long a connection is kept: five minutes unless it is set, long
    /// enough for a slow handler and short enough that no client keeps a
    /// place for good. Then it is stopped as the process stops one: the
    /// request under way is answered, no other begins, and what is still
    /// under way once the process's grace is over as well is cut.
    ///
    /// A stream of events or a WebSocket lasts as long as its work does.
    /// While a connection holds one it is neither stopped nor cut for its
    /// age: `stalled`, the stream's heartbeat and the socket's pings find a
    /// client that is gone. A body its handler reads or writes piece by piece
    /// is waited for as well, for as long as its `Limits` let it take.
    pub life: Duration,
    /// How long the listener rests after it could not accept a connection,
    /// before it tries again: a tenth of a second unless it is set. A
    /// process out of file descriptors fails each accept until a connection
    /// closes, and trying again at once would only spin. A connection its
    /// own client gave up on is no reason to rest.
    pub rest: Duration,
    /// Whether a connection of HTTP/1.1 is kept for another request once
    /// one is answered: it is, unless this is set to `false`, and each
    /// answer then says `Connection: close`. A WebSocket is held open and
    /// a connection of HTTP/2 kept all the same.
    pub kept: bool,
    /// What a connection may speak: HTTP/1.1 alone, [`Protocols::One`],
    /// unless it is set.
    pub protocols: Protocols,
}

impl Connections {
    /// The connections a native process has unless it is told otherwise.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            most: MOST_CONNECTIONS,
            full: FULL,
            held: HELD,
            per_client: None,
            head: HEAD,
            body: BODY,
            stalled: STALLED,
            message: MESSAGE,
            life: LIFE,
            rest: REST,
            kept: KEPT,
            protocols: PROTOCOLS,
        }
    }
}

impl Default for Connections {
    fn default() -> Self {
        Self::new()
    }
}

/// What a process does with a connection made while each of its places is taken.
///
/// ```
/// use std::num::NonZeroU32;
///
/// use lunarlight_moth_hyper::{Connections, Full, Server};
/// use lunarlight_native::clients::PerClient;
///
/// let twenty = NonZeroU32::new(20).ok_or("twenty is not zero")?;
/// let mut connections = Connections::new();
/// connections.per_client = Some(PerClient::new(twenty));
/// connections.full = Full::Closes { loopback: 8 };
/// let server = Server::new().connections(connections);
/// # drop(server);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Full {
    /// It is not accepted until a place is free, and every other waits behind it
    /// in the order they came, whoever made them: a burst is answered late and not
    /// refused.
    Waits,
    /// It is closed as soon as it is accepted, before a byte of it is read or TLS
    /// begins, and the next is seen to at once. The host says so, once a minute
    /// at most, with how many were.
    ///
    /// It is for a process whose clients reach it themselves, and that somebody is
    /// to reach whatever those clients do: a few that hold every place would
    /// otherwise have whoever runs it wait with the rest.
    Closes {
        /// How many places are kept for connections from the machine the process
        /// runs on, beside [`Connections::most`]: none where it is 0. So a process
        /// may have this many files more open.
        ///
        /// Such a connection takes a place kept for it, or one of the others where
        /// each of those is taken: it may hold more than these while there is room for
        /// anybody, and others then have as many fewer. It is held to neither
        /// [`Connections::per_client`] nor [`Connections::held`], so its streams
        /// and its `WebSocket`s are opened however many others are. An application
        /// served beside the process's keeps as many of its own.
        ///
        /// It is told by the address that connects, as the socket says it: one of
        /// `127.0.0.0/8` or `::1`. No header a client writes makes it one.
        ///
        /// # A proxy on the same machine
        ///
        /// Each of its connections comes from the machine, whoever it is for. One
        /// that `App::trusting` names is a proxy and not whoever runs the process,
        /// and has none of these places. One it does not name takes them for
        /// every client it has, and is bounded for none of them: so name it, or keep
        /// no places.
        loopback: u32,
    },
}

/// What a connection to a native process may speak, in plain text or over the
/// process's own TLS, which offers a client these and no other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Protocols {
    /// HTTP/1.1 alone, in which a connection carries one request at a time,
    /// so that a bound on connections is one on requests too. A client that
    /// opens in HTTP/2 has its connection closed.
    ///
    /// It is what a proxy speaks to the process behind it unless it is told
    /// otherwise. A browser speaks HTTP/2 over TLS alone, so to whatever ends
    /// it: the proxy, or a process that has none.
    One,
    /// HTTP/1.1 or HTTP/2, as a connection's first bytes say: for a proxy
    /// that speaks HTTP/2 to the process, and for browsers where the process
    /// ends TLS itself.
    OneAndTwo {
        /// How many requests one connection of HTTP/2 may have under way at
        /// a time. A bound on connections is one on this many requests
        /// each, every one with its body in memory, so it has no default.
        streams: NonZeroU32,
    },
}

/// What a process holds each of its connections to.
#[derive(Debug, Clone, Copy)]
pub struct Terms {
    /// The bounds the application set.
    pub connections: Connections,
    /// How long work under way is given to finish once it is told to stop.
    pub grace: Duration,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_nobody_tuned_is_bounded() {
        let connections = Connections::new();
        assert_eq!(connections.most.get(), 512);
        assert_eq!(connections.full, Full::Waits);
        assert_eq!(connections.held, 256);
        assert_eq!(connections.per_client, None);
        assert_eq!(connections.head, Duration::from_secs(30));
        assert_eq!(connections.body, Duration::from_secs(30));
        assert_eq!(connections.stalled, Duration::from_secs(30));
        assert_eq!(connections.message, Duration::from_secs(120));
        assert_eq!(connections.life, Duration::from_secs(300));
        assert_eq!(connections.rest, Duration::from_millis(100));
        assert!(connections.kept);
        assert_eq!(connections.protocols, Protocols::One);
        assert_eq!(Connections::default(), connections);
    }
}
