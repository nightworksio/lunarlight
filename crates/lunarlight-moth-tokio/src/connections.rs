//! How a native process holds the connections its clients make: a number,
//! a time and a way of speaking for each, all of them with a default, so
//! that a server nobody tuned is a bounded one.

use std::time::Duration;

/// How long a listener that could not accept rests, unless it is told.
const REST: Duration = Duration::from_millis(100);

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
}

impl Connections {
    /// The connections a native process has unless it is told otherwise.
    #[must_use]
    pub const fn new() -> Self {
        Self { rest: REST }
    }
}

impl Default for Connections {
    fn default() -> Self {
        Self::new()
    }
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
        assert_eq!(Connections::default(), connections);
    }
}
