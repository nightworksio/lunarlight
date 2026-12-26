//! The places a process has, one for each connection it serves at a time.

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

    #[tokio::test]
    async fn there_may_be_as_many_places_as_can_be_counted() {
        let (notes, _) = redacted();
        assert!(Places::new(u32::MAX).next(&notes).await.is_some());
    }
}
