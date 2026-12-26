//! The places a process has: one for each connection it serves at a time,
//! and of those, one for each stream or WebSocket it holds open.

use std::sync::Arc;

use lunarlight_moth::Level;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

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

    /// A place for what would hold it open, where one is free: there is no
    /// saying when the next one will be, so none is waited for. Where none
    /// is, `notes` is told.
    pub(crate) fn held(&self, notes: &Notes) -> Option<Place> {
        let place = Arc::clone(&self.free).try_acquire_owned().ok();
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

    #[tokio::test]
    async fn there_may_be_as_many_places_as_can_be_counted() {
        let (notes, _) = redacted();
        assert!(Places::new(u32::MAX).next(&notes).await.is_some());
    }
}
