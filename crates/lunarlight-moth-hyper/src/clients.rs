//! The places each client of a process holds, where the application bounds
//! them, by tokio's clock, and the line that says one was refused.

use std::sync::Arc;

use lunarlight_log::Level;
use lunarlight_moth::Peer;
use lunarlight_native::clients::{PerClient, Seat};
use tokio::time::Instant;

use crate::notes::Notes;

/// A client that may hold no more.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Crowding;

/// The clients that hold a place, and how many each holds.
pub(crate) struct Clients {
    places: Arc<lunarlight_native::clients::Clients>,
    /// The moment the time of a line is counted from.
    began: Instant,
}

impl Clients {
    /// No client yet, each to be held to `bounds`.
    pub(crate) fn new(bounds: PerClient) -> Self {
        Self {
            places: Arc::new(lunarlight_native::clients::Clients::new(bounds)),
            began: Instant::now(),
        }
    }

    /// A place more for `client`, or none where it holds as many as it may,
    /// which `notes` is told where a line is due.
    pub(crate) fn seat(&self, client: Peer, notes: &Notes) -> Result<Seat, Crowding> {
        let seat = self.places.seat(client.address(), self.began.elapsed());
        seat.map_err(|crowded| {
            if let Some(line) = crowded.line() {
                notes.write(Level::Warning, &line);
            }
            Crowding
        })
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use lunarlight_native::clients::Seldom;

    use super::*;
    use crate::testing::{redacted, said};

    #[tokio::test(start_paused = true)]
    async fn a_client_that_is_refused_is_told_of_once_a_while() {
        let clients = Clients::new(PerClient::new(NonZeroU32::MIN));
        let (notes, kept) = redacted();
        let at = |address: &str| Peer::new(address.parse().unwrap());
        let seat = clients.seat(at("2001:db8::1"), &notes).unwrap();
        assert_eq!(said(&kept), Vec::<String>::new());
        let refuse = || {
            assert_eq!(
                clients.seat(at("2001:db8::2"), &notes).err(),
                Some(Crowding)
            );
        };
        refuse();
        refuse();
        let full = |times: u32| {
            format!(
                "warning a client was refused a place: {times} since this was last said, the last 2001:db8::/64: it holds as many as one client may (1)"
            )
        };
        assert_eq!(said(&kept), [full(1)]);
        tokio::time::advance(Seldom::EVERY).await;
        refuse();
        assert_eq!(said(&kept), [full(1), full(2)]);
        drop(seat);
        assert!(clients.seat(at("2001:db8::2"), &notes).is_ok());
    }
}
