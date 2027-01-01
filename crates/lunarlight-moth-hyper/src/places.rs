//! The places a process has: one for each connection it serves at a time,
//! and of those, one for each stream or WebSocket it holds open.

use std::sync::Arc;

use lunarlight_moth::Level;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::connections::Full;
use crate::notes::{Notes, Seldom};

/// A place, given back as this is dropped: as the work that holds it is
/// done, fails, panics or is cut, so that no way out of it has to count.
pub(crate) type Place = OwnedSemaphorePermit;

/// A number of places, each held for as long as what takes it lasts.
pub(crate) struct Places {
    free: Arc<Semaphore>,
    /// How many there are.
    most: u32,
    /// The line that says each is taken.
    full: Seldom,
}

impl Places {
    /// `most` places, each free.
    pub(crate) fn new(most: u32) -> Self {
        let free = usize::try_from(most).unwrap_or(usize::MAX);
        Self {
            free: Arc::new(Semaphore::new(free.min(Semaphore::MAX_PERMITS))),
            most,
            full: Seldom::default(),
        }
    }

    /// The next place that is free, waited for where none is, which `notes`
    /// is told.
    pub(crate) async fn next(&self, notes: &Notes) -> Option<Place> {
        if self.free.available_permits() == 0 && self.full.due().is_some() {
            notes.write(
                Level::Warning,
                &format!(
                    "every place is taken ({}): the next connection waits",
                    self.most
                ),
            );
        }
        // The places are never closed, so one is always given.
        Arc::clone(&self.free).acquire_owned().await.ok()
    }

    /// A place, where one is free.
    fn free(&self) -> Option<Place> {
        Arc::clone(&self.free).try_acquire_owned().ok()
    }

    /// A place for what would hold it open, where one is free: there is no
    /// saying when the next one will be, so none is waited for. Where none
    /// is, `notes` is told.
    pub(crate) fn held(&self, notes: &Notes) -> Option<Place> {
        let place = self.free();
        if place.is_none()
            && let Some(refused) = self.full.due()
        {
            notes.write(
                Level::Warning,
                &format!(
                    "every place a stream or a WebSocket may hold is taken ({}): refused since this was last said: {refused}",
                    self.most
                ),
            );
        }
        place
    }
}

/// The places the connections of a listener are accepted into, and what becomes of
/// one that finds none.
pub(crate) struct Room {
    places: Places,
    /// Those kept for connections from this machine, where one that finds none is
    /// closed.
    kept: Option<Places>,
}

impl Room {
    /// `most` places, which a connection that finds none is dealt with at as `full`
    /// says.
    pub(crate) fn new(most: u32, full: Full) -> Self {
        let kept = match full {
            Full::Waits => None,
            Full::Closes { loopback } => Some(Places::new(loopback)),
        };
        Self {
            places: Places::new(most),
            kept,
        }
    }

    /// The place of a connection not yet accepted, waited for where none is free:
    /// so one there is no place for waits where it costs the process nothing. None
    /// where a connection is accepted first, for its address to say which it takes.
    pub(crate) async fn ahead(&self, notes: &Notes) -> Option<Place> {
        match &self.kept {
            None => self.places.next(notes).await,
            Some(_) => None,
        }
    }

    /// The place of a connection that was accepted, from this machine where it is
    /// `here`: none where it is to be closed, which `notes` is told.
    pub(crate) fn now(&self, here: bool, notes: &Notes) -> Option<Place> {
        let kept = self.kept.as_ref().filter(|_| here).and_then(Places::free);
        let place = kept.or_else(|| self.places.free());
        if place.is_none()
            && let Some(closed) = self.places.full.due()
        {
            notes.write(
                Level::Warning,
                &format!(
                    "every place is taken ({}): connections closed since this was last said: {closed}",
                    self.places.most
                ),
            );
        }
        place
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_port::poll_once;

    use super::*;
    use crate::testing::{redacted, said};

    #[tokio::test(start_paused = true)]
    async fn a_place_is_waited_for_until_one_is_given_back() {
        let places = Places::new(2);
        let (notes, kept) = redacted();
        let first = places.next(&notes).await.unwrap();
        let _second = places.next(&notes).await.unwrap();
        assert_eq!(said(&kept), Vec::<String>::new());
        assert!(poll_once(places.next(&notes)).is_pending());
        assert!(poll_once(places.next(&notes)).is_pending());
        let full = "warning every place is taken (2): the next connection waits";
        assert_eq!(said(&kept), [full], "it is said once");
        drop(first);
        assert!(places.next(&notes).await.is_some());
    }

    #[tokio::test(start_paused = true)]
    async fn a_place_to_hold_open_is_given_at_once_or_refused() {
        let places = Places::new(1);
        let (notes, kept) = redacted();
        let one = places.held(&notes);
        assert!(one.is_some());
        assert_eq!(said(&kept), Vec::<String>::new());
        assert!(places.held(&notes).is_none());
        assert!(places.held(&notes).is_none());
        let full = |refused: u32| {
            format!(
                "warning every place a stream or a WebSocket may hold is taken (1): refused since this was last said: {refused}"
            )
        };
        assert_eq!(said(&kept), [full(1)]);
        tokio::time::advance(std::time::Duration::from_mins(1)).await;
        assert!(places.held(&notes).is_none());
        assert_eq!(said(&kept), [full(1), full(2)]);
        drop(one);
        assert!(places.held(&notes).is_some());
    }

    #[tokio::test(start_paused = true)]
    async fn a_room_that_closes_keeps_places_for_this_machine_and_says_how_many_it_closed() {
        let room = Room::new(1, Full::Closes { loopback: 1 });
        let (notes, kept) = redacted();
        assert!(room.ahead(&notes).await.is_none(), "it accepts first");
        let _device = room.now(false, &notes).unwrap();
        assert!(room.now(false, &notes).is_none());
        let here = room.now(true, &notes).unwrap();
        assert!(room.now(true, &notes).is_none());
        let full = |closed: u32| {
            format!(
                "warning every place is taken (1): connections closed since this was last said: {closed}"
            )
        };
        assert_eq!(said(&kept), [full(1)]);
        tokio::time::advance(std::time::Duration::from_mins(1)).await;
        drop(here);
        assert!(room.now(false, &notes).is_none(), "it is kept");
        assert_eq!(said(&kept), [full(1), full(2)]);
        assert!(room.now(true, &notes).is_some());
    }

    #[tokio::test]
    async fn this_machine_holds_more_than_are_kept_for_it_while_there_is_room() {
        let room = Room::new(2, Full::Closes { loopback: 1 });
        let (notes, _) = redacted();
        let here: Vec<_> = (0..3).map(|_| room.now(true, &notes)).collect();
        assert!(here.iter().all(Option::is_some));
        assert!(room.now(true, &notes).is_none());
        assert!(
            room.now(false, &notes).is_none(),
            "it took those of anybody"
        );
    }

    #[tokio::test]
    async fn a_connection_from_this_machine_takes_any_place_once_those_kept_are_taken() {
        let room = Room::new(1, Full::Closes { loopback: 0 });
        let (notes, _) = redacted();
        let here = room.now(true, &notes);
        assert!(here.is_some());
        assert!(room.now(false, &notes).is_none());
    }

    #[tokio::test]
    async fn there_may_be_as_many_places_as_can_be_counted() {
        let (notes, _) = redacted();
        assert!(Places::new(u32::MAX).next(&notes).await.is_some());
    }
}
