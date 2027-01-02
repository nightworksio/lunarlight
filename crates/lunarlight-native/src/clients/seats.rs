//! The clients that hold a place, and how many each may.

use std::collections::BTreeMap;
use std::fmt;
use std::net::IpAddr;
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use lunarlight_ip::{KEY_PREFIX_V6, Range, key};

use super::seldom::Seldom;

/// How many clients are remembered at a time, unless it is told.
const CLIENTS: NonZeroU32 = match NonZeroU32::new(16_384) {
    Some(clients) => clients,
    None => NonZeroU32::MIN,
};

/// How many places one client may hold at a time, and how a client is
/// told apart: a caller's bounds, in the one shape a `Limits` has, each set
/// by a method named after it and answered by a method of its own.
///
/// Made with [`PerClient::new`], which takes the places, as there is no
/// count of them that suits every server: one that clients reach
/// themselves chooses its own. A client is the address it is counted by:
/// an IPv4 address whole, whichever form it is written in, and an IPv6
/// address by its [`network`](Self::network).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerClient {
    places: NonZeroU32,
    network: u8,
    clients: NonZeroU32,
}

impl PerClient {
    /// `places` places for each client, an IPv6 client being a `/64`, and
    /// 16,384 clients remembered.
    #[must_use]
    pub const fn new(places: NonZeroU32) -> Self {
        Self {
            places,
            network: KEY_PREFIX_V6,
            clients: CLIENTS,
        }
    }

    /// The same, `places` places for each client. An office or a mobile
    /// carrier may put many people behind one IPv4 address, and a browser
    /// opens six connections to one host, so a few times six is little.
    #[must_use]
    pub const fn places(mut self, places: NonZeroU32) -> Self {
        self.places = places;
        self
    }

    /// The same, an IPv6 client being the network of its first `bits`
    /// bits, or nothing past 128, which no address has.
    ///
    /// A network is handed a `/64` at least, and each of its devices may
    /// draw any address in it. A provider that hands out a `/56` or a `/48`
    /// gives one client many of those, which a shorter length counts as
    /// one.
    #[must_use]
    pub const fn network(mut self, bits: u8) -> Option<Self> {
        if bits > 128 {
            return None;
        }
        self.network = bits;
        Some(self)
    }

    /// The same, `clients` clients remembered at a time. Only one that
    /// holds a place is, so there are never more of them than places. A
    /// client past them is refused as one that holds too many: set it no
    /// lower than the places there are.
    #[must_use]
    pub const fn clients(mut self, clients: NonZeroU32) -> Self {
        self.clients = clients;
        self
    }

    /// The most places one client may hold.
    #[must_use]
    pub const fn most_places(self) -> NonZeroU32 {
        self.places
    }

    /// How many leading bits of an IPv6 address are its client's.
    #[must_use]
    pub const fn network_bits(self) -> u8 {
        self.network
    }

    /// The most clients remembered at a time.
    #[must_use]
    pub const fn most_clients(self) -> NonZeroU32 {
        self.clients
    }

    /// What the client at `address` is counted by.
    fn counted(&self, address: IpAddr) -> Range {
        let one = key(address);
        match one.first() {
            IpAddr::V4(_) => one,
            IpAddr::V6(_) => Range::around(address, self.network).unwrap_or(one),
        }
    }
}

/// Why there is no place for a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Full {
    /// It holds as many as one client may, which is this many.
    Client(NonZeroU32),
    /// As many clients as are remembered hold one, which is this many.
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

/// A client that was refused a place.
///
/// It names the client by its address or its network, for the operator's
/// log, and is not what the client is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Crowded {
    /// The client, as it is counted.
    pub client: Range,
    /// Why there was no place for it.
    pub full: Full,
    /// How many refusals a line written now stands for, this one among them,
    /// where one is due, as [`Seldom`] says.
    pub due: Option<u64>,
}

impl Crowded {
    /// The line for the log, where one is due: how many were refused since
    /// the last one, which client was last, and why.
    #[must_use]
    pub fn line(&self) -> Option<String> {
        self.due.map(|refused| {
            format!(
                "a client was refused a place: {refused} since this was last said, the last {}: {}",
                self.client, self.full
            )
        })
    }
}

/// The clients that hold a place, and how many each holds.
pub struct Clients {
    bounds: PerClient,
    holding: Mutex<BTreeMap<Range, u32>>,
    /// The line that says one was refused.
    refused: Seldom,
}

impl Clients {
    /// No client yet, each to be held to `bounds`.
    #[must_use]
    pub fn new(bounds: PerClient) -> Self {
        Self {
            bounds,
            holding: Mutex::default(),
            refused: Seldom::default(),
        }
    }

    /// A place more for the client at `address`, given back as the answer is
    /// dropped. `now` is the time as [`Seldom::due`] takes it.
    ///
    /// # Errors
    ///
    /// Where the client holds as many as it may, or holds none and as many
    /// clients as are remembered do, as [`Crowded`] says.
    pub fn seat(self: &Arc<Self>, address: IpAddr, now: Duration) -> Result<Seat, Crowded> {
        let client = self.bounds.counted(address);
        match self.take(client) {
            Ok(()) => Ok(Seat {
                clients: Arc::clone(self),
                client,
            }),
            Err(full) => Err(Crowded {
                client,
                full,
                due: self.refused.due(now),
            }),
        }
    }

    /// Counts a place more for `client`, where it may hold one. A client that
    /// is not remembered is only where there is room for it.
    fn take(&self, client: Range) -> Result<(), Full> {
        let mut holding = self.holding.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(held) = holding.get_mut(&client) {
            if *held >= self.bounds.places.get() {
                return Err(Full::Client(self.bounds.places));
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

/// Its bounds, and no client.
impl fmt::Debug for Clients {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Clients")
            .field("bounds", &self.bounds)
            .finish_non_exhaustive()
    }
}

/// A client's place, given back as this is dropped, however what holds it
/// ends: done, failed, cut or panicked.
#[must_use = "the place is given back as this is dropped"]
pub struct Seat {
    clients: Arc<Clients>,
    client: Range,
}

/// Its name, and not whose it is.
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
mod tests;
