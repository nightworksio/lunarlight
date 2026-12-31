//! The ids a server took, kept in a key-value store every host that answers
//! shares.

use std::fmt;

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_crypto::{Framing, Parts};
use lunarlight_webhook::{Seen, SeenError};

use crate::error::StoreError;
use crate::kv::Kv;
use crate::page::{Cursor, PageSize, Swept};

/// The first line of every value kept here, which tells one from anything
/// else kept at its key, and its version from a later one.
const MARK: &str = "lunarlight-seen 1";

/// What the digest of an id is taken under.
const ID_TAG: &str = "lunarlight-seen/id/1";

/// The ids a [`Server`](super::Server) took, or any receiver of signed
/// deliveries, each kept until the end it is handed, in a [`Kv`] under a
/// prefix of its own.
///
/// A replay is sent to whichever host did not see the first, so the ids
/// are kept where every host reads them. An id is taken through the
/// store's conditional write alone, so of two copies that arrive at two
/// hosts together, one is new.
///
/// The key of an id is a SHA-256 of it, so an id of any length and any
/// characters is one part of a key, and the store holds no sender's words.
/// The prefix is this store's alone: [`sweep`](Self::sweep) reads every
/// key under it.
pub struct KvSeen<K, C> {
    kv: K,
    clock: C,
    prefix: Vec<String>,
}

/// Neither the store nor the clock shows anything, and the prefix may name
/// what is kept.
impl<K, C> fmt::Debug for KvSeen<K, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KvSeen").finish_non_exhaustive()
    }
}

impl<K: Kv, C: Clock> KvSeen<K, C> {
    /// The ids kept under `prefix` of `kv`, each ended by the instant
    /// `clock` answers.
    ///
    /// # Errors
    ///
    /// Refused where `kv` does not promise that of two writers that expect
    /// the same, one wins: over such a store a replay that arrives with the
    /// first is taken twice.
    pub fn new(kv: K, clock: C, prefix: Vec<String>) -> Result<Self, StoreError> {
        if !kv.one_wins() {
            return Err(StoreError::refused(
                "the store does not promise that one of two writers wins, so a replay could be taken twice",
            ));
        }
        Ok(Self { kv, clock, prefix })
    }

    /// Takes away the ids past their end of one page of `size` keys, the
    /// first where `after` is `None` and those after it where it is the
    /// cursor of the page before. A host sweeps page after page until
    /// [`Swept::next`] is `None`, as often as it likes: an id is kept after
    /// its end until it is swept or taken again.
    ///
    /// A key whose value is no id's is left as it is, and counted as
    /// foreign.
    ///
    /// # Errors
    ///
    /// Where the store could not be reached, as [`StoreError`] says, or
    /// `after` is a cursor of another prefix.
    pub async fn sweep(&self, after: Option<Cursor>, size: PageSize) -> Result<Swept, StoreError> {
        let page = self.kv.page(&self.prefix, after, size).await?;
        let now = self.clock.now();
        let (mut removed, mut foreign) = (0_usize, 0_usize);
        for at in &page.keys {
            let Some(stamped) = self.kv.get(at).await? else {
                continue;
            };
            let Some(end) = ends(&stamped.value) else {
                foreign = foreign.saturating_add(1);
                continue;
            };
            if end < now && self.kv.delete_if(at, stamped.versionstamp).await? {
                removed = removed.saturating_add(1);
            }
        }
        Ok(Swept {
            removed,
            foreign,
            next: page.next,
        })
    }

    /// The key `id` is kept at.
    fn key(&self, id: &str) -> Vec<String> {
        let digest = Parts::new(Framing::BigEndian, ID_TAG).part(id).digest();
        let mut at = self.prefix.clone();
        at.push(digest.hex());
        at
    }

    /// Whether `id` was new, kept until `until` if it was.
    async fn taken(&self, id: &str, until: Timestamp) -> Result<bool, StoreError> {
        let at = self.key(id);
        let expected = match self.kv.get(&at).await? {
            None => None,
            Some(stamped) => {
                let end = ends(&stamped.value).ok_or_else(|| {
                    StoreError::refused("the value at an id's key is not one an id is kept as")
                })?;
                // Kept up to and including its end.
                if self.clock.now() <= end {
                    return Ok(false);
                }
                Some(stamped.versionstamp)
            }
        };
        let written = self.kv.set_if(&at, kept(until), expected).await?;
        // Nothing written is another writer's taking of it in between.
        Ok(written.is_some())
    }

    /// Forgets `id`, where it is kept.
    async fn forgotten(&self, id: &str) -> Result<(), StoreError> {
        let at = self.key(id);
        if let Some(stamped) = self.kv.get(&at).await? {
            // One that was written in between is another taking of it, and
            // is kept.
            self.kv.delete_if(&at, stamped.versionstamp).await?;
        }
        Ok(())
    }
}

impl<K: Kv, C: Clock> Seen for KvSeen<K, C> {
    async fn insert(&self, id: &str, until: Timestamp) -> Result<bool, SeenError> {
        self.taken(id, until).await.map_err(|error| unkept(&error))
    }

    async fn release(&self, id: &str) -> Result<(), SeenError> {
        self.forgotten(id).await.map_err(|error| unkept(&error))
    }
}

/// The value an id is kept as: the mark and its end, a line each.
fn kept(until: Timestamp) -> Vec<u8> {
    format!("{MARK}\n{until}").into_bytes()
}

/// The end an id's value holds, or `None` where it is no id's.
fn ends(value: &[u8]) -> Option<Timestamp> {
    let text = std::str::from_utf8(value).ok()?;
    text.strip_prefix(MARK)?.strip_prefix('\n')?.parse().ok()
}

/// The store's failure, as the port says one. What it quotes is withheld
/// where it reads as a credential, by [`SeenError::new`].
fn unkept(error: &StoreError) -> SeenError {
    SeenError::new(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_end_is_read_back_as_it_was_kept() {
        let end = Timestamp::from_second(1_800_000_000).unwrap();
        assert_eq!(ends(&kept(end)), Some(end));
        assert_eq!(kept(end), b"lunarlight-seen 1\n2027-01-15T08:00:00Z");
        assert_eq!(ends(b"lunarlight-seen 2\n2027-01-15T08:00:00Z"), None);
        assert_eq!(ends(b"lunarlight-seen 1 2027-01-15T08:00:00Z"), None);
        assert_eq!(ends(b"lunarlight-seen 1\nnot a time"), None);
        assert_eq!(ends(&[0xff]), None);
    }
}
