//! A lock for each key, kept only while it is held or waited for.

use std::collections::BTreeMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};

use crate::limits::Limits;
use crate::queue::Queue;

/// A lock for each key: one holder at a time for a key, the others
/// waiting for it in the order they came, and no key waiting for another.
///
/// It holds no value. What a key stands for is the caller's: a file, an
/// account, a row. A key is kept from the moment it is first asked for
/// until nobody holds it and nobody waits for it, so the keys nobody asks
/// about take no memory, and the keys kept at once are held to its
/// [`Limits`].
///
/// Keys are kept in their order, so one needs no hash, and a host with no
/// source of randomness to seed one keeps them as well as any other.
///
/// It is `Send` and `Sync` where its keys are `Send`. It prints how many
/// keys it keeps and none of them: a key may name a person or carry a
/// credential.
pub struct Keyed<K> {
    limits: Limits,
    lines: Mutex<BTreeMap<K, Queue>>,
}

impl<K> Keyed<K> {
    /// A lock for each key, nobody holding any, within its own
    /// [`Limits`].
    #[must_use]
    pub const fn new() -> Self {
        Self::within(Limits::new())
    }

    /// A lock for each key, nobody holding any, within `limits`.
    #[must_use]
    pub const fn within(limits: Limits) -> Self {
        Self {
            limits,
            lines: Mutex::new(BTreeMap::new()),
        }
    }

    /// The limits it keeps its keys within.
    #[must_use]
    pub const fn limits(&self) -> Limits {
        self.limits
    }

    /// How many keys are held or waited for.
    #[must_use]
    pub fn keys(&self) -> usize {
        self.lines().len()
    }

    /// The line of each key that is kept, locked. A line is left whole
    /// before anything that may panic, so one locked by a holder that
    /// panicked is read as it is.
    fn lines(&self) -> MutexGuard<'_, BTreeMap<K, Queue>> {
        self.lines.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<K: Ord + Clone> Keyed<K> {
    /// Waits for the turn of `key`, behind every wait for it that was
    /// polled before this one, and answers the guard that holds it.
    ///
    /// Nothing is asked for until the wait is polled. Dropped before it
    /// answers, it gives up its place, and the next in line is woken where
    /// it had been woken for the turn.
    ///
    /// # Errors
    ///
    /// The wait answers [`TooManyKeys`] where `key` is neither held nor
    /// waited for and as many keys as the limits allow already are. It is
    /// refused when it is polled, and nothing is kept of it.
    pub fn lock(&self, key: K) -> impl Future<Output = Result<KeyGuard<'_, K>, TooManyKeys>> + Send
    where
        K: Send,
    {
        KeyWait {
            keyed: self,
            key,
            ticket: None,
        }
    }

    /// Takes the turn of `key` where nobody holds it and nobody waits for
    /// it, and answers nothing otherwise: it never waits, and never goes
    /// before a wait.
    ///
    /// # Errors
    ///
    /// [`TooManyKeys`] where `key` is neither held nor waited for and as
    /// many keys as the limits allow already are.
    pub fn try_lock(&self, key: K) -> Result<Option<KeyGuard<'_, K>>, TooManyKeys> {
        let taken = self.enter(&key, Queue::take)?;
        Ok(if taken {
            Some(KeyGuard { keyed: self, key })
        } else {
            None
        })
    }

    /// What `act` answers of the line of `key`, where the key is kept or
    /// the limits have room for one more: for the step that asks for a
    /// turn, which is the one that may bring a key in.
    fn enter<R>(&self, key: &K, act: impl FnOnce(&mut Queue) -> R) -> Result<R, TooManyKeys> {
        let mut lines = self.lines();
        let most = self.limits.most_keys();
        if !lines.contains_key(key) && lines.len() >= most {
            return Err(TooManyKeys { most });
        }
        Ok(Self::on(&mut lines, key, act))
    }

    /// What `act` answers of the line of `key`: for the steps that let go
    /// of a turn or of a place, whose key is kept already.
    fn line<R>(&self, key: &K, act: impl FnOnce(&mut Queue) -> R) -> R {
        let mut lines = self.lines();
        Self::on(&mut lines, key, act)
    }

    /// What `act` answers of the line of `key` among `lines`, and the line
    /// forgotten where `act` leaves it idle: every step goes through here,
    /// so a key is kept exactly while it is held or waited for.
    fn on<R>(lines: &mut BTreeMap<K, Queue>, key: &K, act: impl FnOnce(&mut Queue) -> R) -> R {
        let answer = act(lines.entry(key.clone()).or_insert_with(Queue::single));
        if lines.get(key).is_some_and(Queue::idle) {
            lines.remove(key);
        }
        answer
    }
}

impl<K> Default for Keyed<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K> fmt::Debug for Keyed<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Keyed")
            .field("keys", &self.keys())
            .finish_non_exhaustive()
    }
}

/// The turn of one key of a [`Keyed`], which is let go of as this is
/// dropped: the wait at the head of the key's line is woken to take it,
/// and the key is forgotten where there is none.
///
/// It is held across a wait where the work it guards waits, and is `Send`
/// where the key is. It prints as its name alone, without its key.
#[must_use = "the turn is let go of as soon as its guard is dropped"]
pub struct KeyGuard<'a, K: Ord + Clone> {
    keyed: &'a Keyed<K>,
    key: K,
}

impl<K: Ord + Clone> Drop for KeyGuard<'_, K> {
    fn drop(&mut self) {
        self.keyed.line(&self.key, Queue::pass).settle();
    }
}

impl<K: Ord + Clone> fmt::Debug for KeyGuard<'_, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeyGuard").finish_non_exhaustive()
    }
}

/// A wait for the turn of one key of a [`Keyed`].
struct KeyWait<'a, K: Ord + Clone> {
    keyed: &'a Keyed<K>,
    key: K,
    /// Where it stands: nothing before it is polled and once it holds the
    /// turn, its ticket in the key's line in between.
    ticket: Option<u64>,
}

// Nothing of a wait is pinned in place: it is polled through its fields,
// and its key is moved nowhere while it stands in line.
impl<K: Ord + Clone> Unpin for KeyWait<'_, K> {}

impl<'a, K: Ord + Clone> Future for KeyWait<'a, K> {
    type Output = Result<KeyGuard<'a, K>, TooManyKeys>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let wait = self.get_mut();
        let asked = wait.keyed.enter(&wait.key, |queue| {
            queue.ask(&mut wait.ticket, context.waker())
        });
        let (taken, after) = match asked {
            Ok(asked) => asked,
            Err(refused) => return Poll::Ready(Err(refused)),
        };
        after.settle();
        if taken {
            Poll::Ready(Ok(KeyGuard {
                keyed: wait.keyed,
                key: wait.key.clone(),
            }))
        } else {
            Poll::Pending
        }
    }
}

impl<K: Ord + Clone> Drop for KeyWait<'_, K> {
    fn drop(&mut self) {
        if let Some(ticket) = self.ticket {
            self.keyed
                .line(&self.key, |queue| queue.leave(ticket))
                .settle();
        }
    }
}

/// More keys were asked for than a [`Keyed`] keeps at once.
///
/// It says the bound and not the key that was one too many: a key may name
/// a person or carry a credential, and an error is what gets logged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TooManyKeys {
    most: usize,
}

impl TooManyKeys {
    /// The word for this refusal, `too_many_keys`, the one a caller
    /// matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "too_many_keys"
    }

    /// The most keys the lock keeps at once.
    #[must_use]
    pub const fn most(&self) -> usize {
        self.most
    }
}

impl fmt::Display for TooManyKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "no more keys are held or waited for at once than {}",
            self.most
        )
    }
}

impl std::error::Error for TooManyKeys {}

#[cfg(test)]
mod tests;
