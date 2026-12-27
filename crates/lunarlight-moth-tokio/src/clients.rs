//! The places each client of a process holds, where the application bounds
//! them.

use std::collections::BTreeMap;
use std::fmt;
use std::net::IpAddr;
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex, PoisonError};

use lunarlight_ip::{KEY_PREFIX_V6, Range, key};
use lunarlight_moth::{Level, Peer};

use crate::notes::{Notes, Seldom};

/// How many clients are remembered at a time, unless it is told.
const CLIENTS: NonZeroU32 = match NonZeroU32::new(16_384) {
    Some(clients) => clients,
    None => NonZeroU32::MIN,
};

/// How many places of a process one client may hold at a time, the
/// [`per_client`](crate::Connections::per_client) of its connections.
///
/// Made with [`PerClient::new`], and each field set after.
///
/// ```
/// use std::num::NonZeroU32;
///
/// use lunarlight_moth_tokio::{Connections, PerClient, Server};
///
/// let twenty = NonZeroU32::new(20).ok_or("twenty is not zero")?;
/// let mut connections = Connections::new();
/// connections.per_client = Some(PerClient::new(twenty));
/// let server = Server::new().connections(connections);
/// # drop(server);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// A client is the address that connects: an IPv4 address whole, and an IPv6
/// address by its [`network`](Self::network). What it holds is each of its
/// connections, one that carries a stream or a WebSocket among them. One more
/// is closed as soon as it is accepted, before a byte of it is read.
///
/// A connection of a proxy that `App::trusting` names is not counted, as it
/// carries the requests of many clients. Each request it carries is, for the
/// client the proxy names: until it is answered, and for as long as an answer
/// is written piece by piece, or its stream or its WebSocket is open. One
/// more is answered `429`, `lunarlight_moth::Unserved::Crowding`, before its
/// body is read. The time a client takes to read an answer is then the
/// proxy's to bound.
///
/// The log says at `warning` that a client was refused, once a while however
/// many were, with the last one's address, an IPv6 one's network: an operator
/// blocks a client by it. Who may read the log reads who the client was.
///
/// Requests a proxy passed on without a client that can be read, as where a
/// client wrote half a header, share the places of one, the proxy's. Those a
/// proxy sends for itself, with no such header, take none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct PerClient {
    /// How many it may hold. A browser opens six connections of HTTP/1.1 to
    /// one host, and an office or a mobile carrier may put many people behind
    /// one IPv4 address, so a few times six is little.
    pub most: NonZeroU32,
    /// How many leading bits of an IPv6 address are its client's, 64 unless
    /// it is set: a network is handed a `/64` at least, and each of its
    /// devices may draw any address in it. A provider that hands out a `/56`
    /// or a `/48` gives one client many of those, which a shorter length
    /// counts as one. A length past 128, which no address has, is read as 64.
    pub network: u8,
    /// How many clients are remembered at a time, 16,384 unless it is set. Only
    /// one that holds a place is, so there are never more of them than
    /// connections and, behind a proxy, requests under way. A client past them
    /// is refused as one that holds too many: set it no lower than
    /// [`Connections::most`](crate::Connections::most).
    pub clients: NonZeroU32,
}

impl PerClient {
    /// `most` places for each client, an IPv6 client being a `/64`.
    #[must_use]
    pub const fn new(most: NonZeroU32) -> Self {
        Self {
            most,
            network: KEY_PREFIX_V6,
            clients: CLIENTS,
        }
    }

    /// What `client` is counted by.
    fn counted(&self, client: Peer) -> Range {
        let address = client.address();
        match address {
            IpAddr::V4(_) => key(address),
            IpAddr::V6(_) => Range::around(address, self.network).unwrap_or_else(|_| key(address)),
        }
    }
}

/// A client that may hold no more.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Crowding;

/// Why a client is refused a place, as the host's line says it.
enum Full {
    /// It holds as many as one may.
    Client(NonZeroU32),
    /// As many clients as are remembered hold one.
    Clients(NonZeroU32),
}

impl fmt::Display for Full {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Client(most) => write!(f, "it holds as many as one client may ({most})"),
            Self::Clients(clients) => {
                write!(f, "as many clients as are remembered hold one ({clients})")
            }
        }
    }
}

/// The clients that hold a place, and how many each holds.
pub(crate) struct Clients {
    bounds: PerClient,
    holding: Mutex<BTreeMap<Range, u32>>,
    /// The line that says one was refused.
    refused: Seldom,
}

impl Clients {
    /// No client yet, each to be held to `bounds`.
    pub(crate) fn new(bounds: PerClient) -> Self {
        Self {
            bounds,
            holding: Mutex::default(),
            refused: Seldom::default(),
        }
    }

    /// A place more for `client`, or none where it holds as many as it may,
    /// which `notes` is told.
    pub(crate) fn seat(self: &Arc<Self>, client: Peer, notes: &Notes) -> Result<Seat, Crowding> {
        let client = self.bounds.counted(client);
        let Err(full) = self.take(client) else {
            return Ok(Seat {
                clients: Arc::clone(self),
                client,
            });
        };
        if let Some(refused) = self.refused.due() {
            notes.write(
                Level::Warning,
                &format!(
                    "a client was refused a place: {refused} since this was last said, the last {client}: {full}"
                ),
            );
        }
        Err(Crowding)
    }

    /// Counts a place more for `client`, where it may hold one. A client that
    /// is not remembered is only where there is room for it.
    fn take(&self, client: Range) -> Result<(), Full> {
        let mut holding = self.holding.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(held) = holding.get_mut(&client) {
            if *held >= self.bounds.most.get() {
                return Err(Full::Client(self.bounds.most));
            }
            *held = held.saturating_add(1);
            return Ok(());
        }
        let remembered = usize::try_from(self.bounds.clients.get()).unwrap_or(usize::MAX);
        if holding.len() >= remembered {
            return Err(Full::Clients(self.bounds.clients));
        }
        holding.insert(client, 1);
        Ok(())
    }

    /// Gives back a place of `client`, and forgets one that holds none.
    fn give_back(&self, client: Range) {
        let mut holding = self.holding.lock().unwrap_or_else(PoisonError::into_inner);
        let left = holding
            .get(&client)
            .map_or(0, |held| held.saturating_sub(1));
        if left == 0 {
            holding.remove(&client);
        } else {
            holding.insert(client, left);
        }
    }
}

/// A client's place, given back as this is dropped, however what holds it
/// ends.
pub(crate) struct Seat {
    clients: Arc<Clients>,
    client: Range,
}

impl fmt::Debug for Seat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Seat").finish_non_exhaustive()
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        self.clients.give_back(self.client);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::testing::{redacted, said};

    fn at(address: &str) -> Peer {
        Peer::new(address.parse().unwrap())
    }

    fn some(count: u32) -> NonZeroU32 {
        NonZeroU32::new(count).unwrap()
    }

    #[test]
    fn a_client_is_an_ipv4_address_or_a_network_of_ipv6_of_the_length_that_is_set() {
        let mut bounds = PerClient::new(some(1));
        let counted = |bounds: &PerClient, address| bounds.counted(at(address)).to_string();
        assert_eq!(counted(&bounds, "192.0.2.7"), "192.0.2.7/32");
        assert_eq!(counted(&bounds, "::ffff:192.0.2.7"), "192.0.2.7/32");
        assert_eq!(counted(&bounds, "2001:db8:1:2::7"), "2001:db8:1:2::/64");
        bounds.network = 48;
        assert_eq!(counted(&bounds, "2001:db8:1:2::7"), "2001:db8:1::/48");
        assert_eq!(counted(&bounds, "192.0.2.7"), "192.0.2.7/32");
        bounds.network = 129;
        assert_eq!(counted(&bounds, "2001:db8:1:2::7"), "2001:db8:1:2::/64");
    }

    #[tokio::test(start_paused = true)]
    async fn a_client_holds_as_many_as_it_may_and_is_told_of_once() {
        let clients = Arc::new(Clients::new(PerClient::new(some(2))));
        let (notes, kept) = redacted();
        let first = clients.seat(at("2001:db8::1"), &notes).unwrap();
        let second = clients.seat(at("2001:db8::2"), &notes).unwrap();
        assert_eq!(said(&kept), Vec::<String>::new());
        for _ in 0..2 {
            let refused = clients.seat(at("2001:db8::3"), &notes);
            assert_eq!(refused.unwrap_err(), Crowding);
        }
        let _other = clients.seat(at("192.0.2.7"), &notes).unwrap();
        let full = |times: u32| {
            format!(
                "warning a client was refused a place: {times} since this was last said, the last 2001:db8::/64: it holds as many as one client may (2)"
            )
        };
        assert_eq!(said(&kept), [full(1)], "it is said once");
        tokio::time::advance(Duration::from_mins(1)).await;
        assert!(clients.seat(at("2001:db8::3"), &notes).is_err());
        assert_eq!(said(&kept), [full(1), full(2)]);
        drop(first);
        let third = clients.seat(at("2001:db8::3"), &notes).unwrap();
        assert!(clients.seat(at("2001:db8::4"), &notes).is_err());
        drop((second, third));
        let left = clients.holding.lock().unwrap().len();
        assert_eq!(left, 1, "a client that holds none is forgotten");
    }

    #[tokio::test(start_paused = true)]
    async fn no_more_clients_are_remembered_than_may_be() {
        let mut bounds = PerClient::new(some(2));
        bounds.clients = some(1);
        let clients = Arc::new(Clients::new(bounds));
        let (notes, kept) = redacted();
        let one = clients.seat(at("192.0.2.7"), &notes).unwrap();
        assert!(clients.seat(at("192.0.2.8"), &notes).is_err());
        let again = clients.seat(at("192.0.2.7"), &notes).unwrap();
        assert_eq!(
            said(&kept),
            [
                "warning a client was refused a place: 1 since this was last said, the last 192.0.2.8/32: as many clients as are remembered hold one (1)"
            ]
        );
        drop((one, again));
        assert!(clients.seat(at("192.0.2.8"), &notes).is_ok());
    }
}
