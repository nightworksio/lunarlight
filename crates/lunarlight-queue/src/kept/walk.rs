//! A queue's values read in turn, and the first of them by their instants.

use lunarlight_store::{Cursor, Kv, PageSize, Stamped, StoreError};

use super::PAGE;
use super::written::only_id;
use crate::name::MessageId;

/// The values under a prefix, read a page of keys at a time and each value by
/// itself, so that a queue of any length is never held whole.
pub(super) struct Walk<'k, K> {
    pub(super) kv: &'k K,
    pub(super) under: Vec<String>,
    pub(super) after: Option<Cursor>,
}

impl<K: Kv> Walk<'_, K> {
    /// The next page's messages, each its id and its value, and the walk from
    /// there on, or none once every page was read. A message deleted since its
    /// key was read is left out, and so is a key that is no message's.
    pub(super) async fn read(
        self,
    ) -> Result<(Vec<(MessageId, Stamped)>, Option<Self>), StoreError> {
        let Self { kv, under, after } = self;
        let size = PageSize::new(PAGE).map_err(StoreError::refused)?;
        let page = kv.page(&under, after, size).await?;
        let mut read = Vec::with_capacity(page.keys.len());
        for key in page.keys {
            let Some(id) = only_id(&under, &key) else {
                continue;
            };
            if let Some(stamped) = kv.get(&key).await? {
                read.push((id, stamped));
            }
        }
        let after = page.next;
        let next = after.is_some().then_some(Self { kv, under, after });
        Ok((read, next))
    }
}

/// The first `most` of what it is handed, in the order of their instants and
/// then of their ids, and no more held than that.
pub(super) struct Firsts<T> {
    pub(super) most: usize,
    pub(super) id: fn(&T) -> &MessageId,
    pub(super) held: Vec<(i64, i64, T)>,
}

impl<T> Firsts<T> {
    /// None yet, of at most `most`, each told from another by its `id`.
    pub(super) fn new(most: u32, id: fn(&T) -> &MessageId) -> Self {
        Self {
            id,
            most: usize::try_from(most).unwrap_or(usize::MAX),
            held: Vec::new(),
        }
    }

    /// Takes `one`, whose instant is `at` and which was sent at `sent`.
    pub(super) fn take(&mut self, at: i64, sent: i64, one: T) {
        let id = self.id;
        let placed = self.held.binary_search_by(|(held_at, held_sent, held)| {
            (*held_at, *held_sent, id(held).as_str()).cmp(&(at, sent, id(&one).as_str()))
        });
        let (Ok(place) | Err(place)) = placed;
        self.held.insert(place, (at, sent, one));
        self.held.truncate(self.most);
    }
}
