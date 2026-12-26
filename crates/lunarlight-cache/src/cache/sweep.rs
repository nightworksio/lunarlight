//! Removing what is past its time, which nothing else does.

use lunarlight_clock::Clock;
use lunarlight_store::{Cursor, Kv, Lease, PageSize, StoreError, Taken};

use super::turn::TURN;
use super::{Cache, ENTRY};
use crate::entry::read;

/// What the sweep takes a lapsed lease as, so it is never mistaken for a
/// process that works a value out.
const SWEEPER: &str = "sweep";

/// What a page of a sweep came to, as [`Cache::sweep`] answers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Swept {
    /// How many entries, marks and leases past their time were removed.
    pub removed: usize,
    /// How many keys hold what no cache wrote, and were left alone.
    pub foreign: usize,
    /// What the next page is swept with, or nothing where this was the last.
    pub next: Option<Cursor>,
}

/// What became of one key.
enum Fate {
    /// It was removed.
    Removed,
    /// It is not past its time, or somebody wrote it in between.
    Stays,
    /// It holds what no cache wrote.
    Foreign,
}

impl Fate {
    /// The fate of a key that was `removed`, or that somebody wrote first.
    const fn of(removed: bool) -> Self {
        if removed { Self::Removed } else { Self::Stays }
    }
}

impl<K: Kv, C: Clock, T, R> Cache<K, C, T, R> {
    /// Removes what is past its time among the next `size` keys of the
    /// cache: those after the page that answered `after`, or the first.
    ///
    /// A store has no expiry of its own, so this is what removes an entry
    /// nobody asks for again. The application calls it on a schedule, page
    /// after page until [`Swept::next`] is nothing. It may run beside every
    /// reader and beside another sweep: each key is removed only as it was
    /// read.
    ///
    /// ```
    /// use lunarlight_cache::Cache;
    /// use lunarlight_clock::Clock;
    /// use lunarlight_store::{Kv, PageSize, StoreError};
    ///
    /// /// Sweeps the whole cache, a hundred keys at a time.
    /// async fn swept<K: Kv, C: Clock, T, R>(
    ///     cache: &Cache<K, C, T, R>,
    /// ) -> Result<usize, StoreError> {
    ///     let size = PageSize::new(100).map_err(StoreError::refused)?;
    ///     let (mut removed, mut after) = (0, None);
    ///     loop {
    ///         let page = cache.sweep(size, after).await?;
    ///         removed += page.removed;
    ///         after = page.next;
    ///         if after.is_none() {
    ///             return Ok(removed);
    ///         }
    ///     }
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says. What was removed by then
    /// stays removed, and the page may be swept again.
    pub async fn sweep(&self, size: PageSize, after: Option<Cursor>) -> Result<Swept, StoreError> {
        let page = self.kv.page(&self.prefix, after, size).await?;
        let mut swept = Swept {
            removed: 0,
            foreign: 0,
            next: page.next,
        };
        for key in page.keys {
            let fate = match key.get(self.prefix.len()).map(String::as_str) {
                Some(ENTRY) => self.sweep_entry(&key).await?,
                Some(TURN) => self.sweep_turn(key).await?,
                _ => Fate::Foreign,
            };
            match fate {
                Fate::Removed => swept.removed = swept.removed.saturating_add(1),
                Fate::Foreign => swept.foreign = swept.foreign.saturating_add(1),
                Fate::Stays => {}
            }
        }
        Ok(swept)
    }

    /// Removes the entry at `key` where its last lifetime is over.
    async fn sweep_entry(&self, key: &[String]) -> Result<Fate, StoreError> {
        let Some(held) = self.kv.get(key).await? else {
            return Ok(Fate::Stays);
        };
        let Some(entry) = read(&held.value) else {
            return Ok(Fate::Foreign);
        };
        if self.clock.now() < entry.end() {
            return Ok(Fate::Stays);
        }
        Ok(Fate::of(self.kv.delete_if(key, held.versionstamp).await?))
    }

    /// Removes the lease at `key` where its holder let it lapse, by taking
    /// it over and letting it go.
    async fn sweep_turn(&self, key: Vec<String>) -> Result<Fate, StoreError> {
        let Ok(lease) = Lease::new(&self.kv, &self.clock, key, self.limits.longest_turn()) else {
            return Ok(Fate::Stays);
        };
        match lease.take(SWEEPER).await? {
            Taken::Held(held) => Ok(Fate::of(lease.release(held).await?)),
            Taken::Busy { .. } | Taken::Lost => Ok(Fate::Stays),
            Taken::Foreign => Ok(Fate::Foreign),
        }
    }
}
