//! A breaker kept in memory, by a store that can be told to fail.

use lunarlight_pace::{Breaker, Kept, KeptError};

use crate::awaited::awaited;
use crate::held::Held;

/// A [`Kept`] in memory, which can be told to fail each read, fail each
/// write, or lose its next writes to another process: what a breaker kept
/// in a store meets, and the in-memory `Held` of `lunarlight-pace` never
/// does.
///
/// A write lands only where it holds what was read, as a conditional write
/// does. One lost to another fails, and finds the breaker the other wrote in
/// its place, even where that is the breaker it read.
#[derive(Debug, Default)]
pub struct FakeKept {
    held: Held<Keeping>,
}

#[derive(Default)]
struct Keeping {
    breaker: Breaker,
    unread: Option<KeptError>,
    unwritten: Option<KeptError>,
    /// How many of the next writes another process wins, and what it wrote.
    losing: usize,
    rival: Breaker,
    writes: usize,
}

impl FakeKept {
    /// A store that holds `breaker`.
    #[must_use]
    pub fn new(breaker: Breaker) -> Self {
        Self {
            held: Held::from(Keeping {
                breaker,
                ..Keeping::default()
            }),
        }
    }

    /// The breaker it holds.
    #[must_use]
    pub fn breaker(&self) -> Breaker {
        self.held.lock().breaker
    }

    /// Fails every read from now on with `error`, as a store that is down
    /// does.
    pub fn fail_reads(&self, error: KeptError) {
        self.held.lock().unread = Some(error);
    }

    /// Fails every write from now on with `error`, as a store that only
    /// reads does.
    pub fn fail_writes(&self, error: KeptError) {
        self.held.lock().unwritten = Some(error);
    }

    /// Loses the next `times` writes to another process, which writes
    /// `rival` before each of them lands.
    pub fn lose(&self, times: usize, rival: Breaker) {
        let mut held = self.held.lock();
        held.losing = times;
        held.rival = rival;
    }

    /// How many writes were asked for, landed or not.
    #[must_use]
    pub fn writes(&self) -> usize {
        self.held.lock().writes
    }

    fn read_now(&self) -> Result<Breaker, KeptError> {
        let held = self.held.lock();
        held.unread.clone().map_or(Ok(held.breaker), Err)
    }

    fn swap_now(&self, read: Breaker, now: Breaker) -> Result<bool, KeptError> {
        let mut held = self.held.lock();
        held.writes = held.writes.saturating_add(1);
        if let Some(error) = held.unwritten.clone() {
            return Err(error);
        }
        // A write another lands first is lost whatever the other wrote: a
        // versionstamp tells the two writes apart even where the breakers
        // are the same.
        if held.losing > 0 {
            held.losing = held.losing.saturating_sub(1);
            held.breaker = held.rival;
            return Ok(false);
        }
        let landed = held.breaker == read;
        if landed {
            held.breaker = now;
        }
        Ok(landed)
    }
}

impl Kept for FakeKept {
    async fn read(&self) -> Result<Breaker, KeptError> {
        awaited(|| self.read_now()).await
    }

    async fn swap(&self, read: Breaker, now: Breaker) -> Result<bool, KeptError> {
        awaited(|| self.swap_now(read, now)).await
    }
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;
    use lunarlight_pace::{Outcome, Trip};

    use super::*;
    use crate::testing::finished;

    /// A breaker that opened at 1970, and is half-open from its pause on.
    fn opened() -> Breaker {
        let trip = Trip {
            failures: 1,
            ..Trip::STANDARD
        };
        let mut breaker = Breaker::CLOSED;
        let admitted = breaker.admit(&trip, Timestamp::UNIX_EPOCH);
        let at = Timestamp::UNIX_EPOCH;
        breaker.settle(&trip, admitted, Outcome::Failed(None), at, None);
        breaker
    }

    #[test]
    fn a_write_lands_only_where_it_holds_what_was_read() {
        let kept = FakeKept::default();
        assert_eq!(finished(kept.read()), Ok(Breaker::CLOSED));
        assert_eq!(finished(kept.swap(opened(), Breaker::CLOSED)), Ok(false));
        assert_eq!(finished(kept.swap(Breaker::CLOSED, opened())), Ok(true));
        assert_eq!(kept.breaker(), opened());
        assert_eq!(kept.writes(), 2);
        assert_eq!(FakeKept::new(opened()).breaker(), opened());
    }

    #[test]
    fn a_write_lost_to_another_finds_what_the_other_wrote() {
        let same = FakeKept::default();
        same.lose(1, Breaker::CLOSED);
        assert_eq!(finished(same.swap(Breaker::CLOSED, opened())), Ok(false));
        assert_eq!(same.breaker(), Breaker::CLOSED);
        let kept = FakeKept::default();
        kept.lose(1, opened());
        assert_eq!(
            finished(kept.swap(Breaker::CLOSED, Breaker::CLOSED)),
            Ok(false)
        );
        assert_eq!(kept.breaker(), opened());
        assert_eq!(finished(kept.swap(opened(), Breaker::CLOSED)), Ok(true));
        assert_eq!(kept.breaker(), Breaker::CLOSED);
    }

    #[test]
    fn a_store_told_to_fail_fails_every_read_or_every_write() {
        let kept = FakeKept::default();
        kept.fail_writes(KeptError::new("read-only"));
        assert_eq!(finished(kept.read()), Ok(Breaker::CLOSED));
        for _ in 0..2 {
            let refused = finished(kept.swap(Breaker::CLOSED, opened()));
            assert_eq!(refused, Err(KeptError::new("read-only")));
        }
        kept.fail_reads(KeptError::new("down"));
        assert_eq!(finished(kept.read()), Err(KeptError::new("down")));
        assert_eq!(finished(kept.read()), Err(KeptError::new("down")));
        assert_eq!(kept.breaker(), Breaker::CLOSED);
        assert_eq!(format!("{kept:?}"), "FakeKept { held: .. }");
    }
}
