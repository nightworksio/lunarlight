//! How a native process holds the connections its clients make: a number,
//! a time and a way of speaking for each, all of them with a default, so
//! that a server nobody tuned is a bounded one.

use std::num::NonZeroU32;
use std::time::Duration;

/// How long a listener that could not accept rests, unless it is told.
const REST: Duration = Duration::from_millis(100);

/// Whether a connection carries one request after another, unless it is
/// told.
const KEPT: bool = true;

/// What a connection may speak, unless it is told.
const PROTOCOLS: Protocols = Protocols::One;

/// How the connections of a native process are held.
///
/// Made with [`Connections::new`], and each field set after. They are the
/// application's numbers and not its platform's, so they are written in its
/// code and read from no variable of the environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Connections {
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

/// What a connection to a native process may speak, always in plain text:
/// TLS is the proxy's in front of the process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Protocols {
    /// HTTP/1.1 alone, in which a connection carries one request at a time,
    /// so that a bound on connections is one on requests too. A client that
    /// opens in HTTP/2 has its connection closed.
    ///
    /// It is what a proxy speaks to the process behind it unless it is told
    /// otherwise. A browser speaks HTTP/2 over TLS alone, so to the proxy.
    One,
    /// HTTP/1.1 or HTTP/2, as a connection's first bytes say: for a proxy
    /// that speaks HTTP/2 to the process.
    OneAndTwo {
        /// How many requests one connection of HTTP/2 may have under way at
        /// a time. A bound on connections is one on this many requests
        /// each, every one with its body in memory, so it has no default.
        streams: NonZeroU32,
    },
}

/// What a process holds each of its connections to.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Terms {
    /// The bounds the application set.
    pub(crate) connections: Connections,
    /// How long work under way is given to finish once it is told to stop.
    pub(crate) grace: Duration,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_nobody_tuned_is_bounded() {
        let connections = Connections::new();
        assert_eq!(connections.rest, Duration::from_millis(100));
        assert!(connections.kept);
        assert_eq!(connections.protocols, Protocols::One);
        assert_eq!(Connections::default(), connections);
    }
}
