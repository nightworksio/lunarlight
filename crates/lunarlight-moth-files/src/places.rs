//! The places of the uploads under way at once.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use lunarlight_crypto::Digest;

use crate::FileRefused;

/// How many uploads are under way at once unless the application says: half
/// a gibibyte of files half written, where each is as long as an application
/// reads one that was not told, and 64 MiB of the parts a bucket is sent, held
/// in memory a part to each.
const AT_ONCE: usize = 8;

/// How many of them one grant has, unless the application says: an upload, and
/// the one its client begins again while the server has not seen the first
/// break off.
const OF_A_GRANT: usize = 2;

/// A grant as it is counted: its SHA-256, as the grant is a credential. A
/// grant has one spelling, or it is not let in.
type Counted = [u8; 32];

/// The places, and who has them.
#[derive(Debug)]
pub(crate) struct Places {
    /// How many there are.
    pub(crate) at_once: usize,
    /// How many of them one grant may have.
    pub(crate) of_a_grant: usize,
    /// How many each grant has that has one.
    taken: Mutex<BTreeMap<Counted, usize>>,
}

impl Places {
    /// As many places as an application has that says nothing of them.
    pub(crate) const fn new() -> Self {
        Self {
            at_once: AT_ONCE,
            of_a_grant: OF_A_GRANT,
            taken: Mutex::new(BTreeMap::new()),
        }
    }

    /// A place for an upload by `grant`, held until what this answers is
    /// dropped, however the upload ends: by its answer, or by a panic or a
    /// client that is gone, whose work is dropped where it stands.
    ///
    /// One grant leaves a place for another wherever there are two, whatever
    /// it was said to have.
    pub(crate) fn take(&self, grant: &str) -> Result<Place<'_>, FileRefused> {
        let counted = *Digest::of(grant).as_bytes();
        let mut taken = self.taken();
        let own = taken.get(&counted).copied().unwrap_or_default();
        if taken.values().sum::<usize>() >= self.at_once {
            return Err(FileRefused::Crowded("every_place_is_taken"));
        }
        if own >= self.of_a_grant.min(self.at_once.saturating_sub(1).max(1)) {
            return Err(FileRefused::Crowded("its_grant_has_no_place_left"));
        }
        taken.insert(counted, own.saturating_add(1));
        Ok(Place {
            places: self,
            counted,
        })
    }

    /// Who has a place, locked. Nothing panics while it is, so it is whole
    /// whoever held it last.
    fn taken(&self) -> MutexGuard<'_, BTreeMap<Counted, usize>> {
        self.taken.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The place of one upload, given back as this is dropped.
#[derive(Debug)]
#[must_use = "the place is given back as soon as this is dropped"]
pub(crate) struct Place<'a> {
    places: &'a Places,
    counted: Counted,
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        let mut taken = self.places.taken();
        // A grant with no upload under way is not kept.
        if let Some(own) = taken.remove(&self.counted)
            && own > 1
        {
            taken.insert(self.counted, own.saturating_sub(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The places of `at_once`, one grant having `of_a_grant`.
    fn places(at_once: usize, of_a_grant: usize) -> Places {
        Places {
            at_once,
            of_a_grant,
            ..Places::new()
        }
    }

    /// Why `grant` is given none of `places`, where it is not.
    fn refused(places: &Places, grant: &str) -> Option<FileRefused> {
        places.take(grant).err()
    }

    /// The refusal where no place is left at all.
    const FULL: Option<FileRefused> = Some(FileRefused::Crowded("every_place_is_taken"));

    /// The refusal where the grant has as many as one may.
    const ITS_OWN: Option<FileRefused> = Some(FileRefused::Crowded("its_grant_has_no_place_left"));

    #[test]
    fn as_many_as_there_are_have_a_place_and_each_is_given_back() {
        let places = places(2, 9);
        let first = places.take("a").unwrap();
        let second = places.take("b").unwrap();
        assert_eq!(refused(&places, "c"), FULL);
        drop(first);
        let third = places.take("c").unwrap();
        assert_eq!(refused(&places, "a"), FULL);
        drop((second, third));
        assert!(places.taken().is_empty());
    }

    #[test]
    fn a_grant_has_no_more_than_its_own_and_another_has_the_rest() {
        let places = places(4, 2);
        let (first, second) = (places.take("a").unwrap(), places.take("a").unwrap());
        assert_eq!(refused(&places, "a"), ITS_OWN);
        let other = places.take("b").unwrap();
        drop(first);
        let again = places.take("a").unwrap();
        assert_eq!(refused(&places, "a"), ITS_OWN);
        drop((second, other, again));
        assert!(places.taken().is_empty());
    }

    #[test]
    fn a_grant_never_has_every_place_unless_there_is_one() {
        let three = places(3, 9);
        let held = (three.take("a").unwrap(), three.take("a").unwrap());
        assert_eq!(refused(&three, "a"), ITS_OWN);
        assert!(three.take("b").is_ok());
        drop(held);
        let one = places(1, 9);
        let held = one.take("a").unwrap();
        assert_eq!(refused(&one, "b"), FULL);
        drop(held);
        assert!(one.take("b").is_ok());
    }

    #[test]
    fn with_no_places_or_none_for_a_grant_no_upload_is_let_in() {
        assert_eq!(refused(&places(0, 2), "a"), FULL);
        let none = places(2, 0);
        assert_eq!(refused(&none, "a"), ITS_OWN);
    }

    #[test]
    fn a_place_outlives_no_panic_and_no_grant_is_kept() {
        let places = places(1, 1);
        let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _held = places.take("a").unwrap();
            panic!("the upload fails");
        }));
        assert!(ended.is_err());
        assert!(places.take("a").is_ok());
        assert!(!format!("{places:?}").contains("\"a\""));
    }

    #[test]
    fn what_an_application_has_that_says_nothing_is_small() {
        let places = Places::new();
        assert_eq!((places.at_once, places.of_a_grant), (8, 2));
    }
}
