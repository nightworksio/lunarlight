//! What is past its time removed, a page of the store at a time.
//!
//! The store keeps a record until it is removed, and most of what is kept
//! here is begun by whoever asks: a sign-in at a provider that nobody comes
//! back from, a reset asked for by an address with no account. Nothing
//! presents such a record again, so nothing but a sweep removes it.
//!
//! A sweep removes a record of a kind it knows whose time is up, and leaves
//! every other, counting one of no kind it keeps as foreign. A second factor
//! and the number a subject's sessions are begun under have no time: with
//! the one gone a password alone would sign in, and with the other gone each
//! session it ended would be one again.

use std::time::Duration;

use lunarlight_clock::{Clock, whole_second, whole_seconds};
use lunarlight_store::{
    Current, Cursor, Kv, Limit, Limiter, PageSize, Rate, RecordError, Stamped, Swept,
};

use crate::kept::{self, Place};
use crate::kind;
use crate::limited;
use crate::link::Link;
use crate::refused::{SignInRefusal, stored};
use crate::session::Sessions;

/// How long past its time a record is left: an hour, so that a sweep on a
/// host whose clock is ahead takes away nothing another host takes still.
pub const SWEPT_AFTER: Duration = Duration::from_hours(1);

/// How long past its time an access key is left, for its holder to see in
/// their list what became of it: thirty days.
pub const KEY_SWEPT_AFTER: Duration = Duration::from_hours(30 * 24);

impl Sessions {
    /// Removes what is past its time among the next `size` records kept
    /// below these sessions' prefix: those after the page that answered
    /// `after`, or the first.
    ///
    /// Everything this crate keeps there is looked at: sessions, links that
    /// reset, verify or sign in, the flows of a provider, a device, a passkey
    /// and a second factor, access keys, and the counts of the limits. Each
    /// is removed [`SWEPT_AFTER`] its time is up, an access key
    /// [`KEY_SWEPT_AFTER`] it, and a count once it holds nothing. A second
    /// factor, the number sessions are ended by and what this crate did not
    /// write are never removed.
    ///
    /// These are the application's sessions, set as they are where a
    /// request's is found, since their lifetimes say when one is over. An
    /// application that keeps its links or its flows below another prefix
    /// sweeps that as well, by these sessions with that
    /// [`prefix`](Self::prefix).
    ///
    /// It is asked on a schedule, page after page until [`Swept::next`] is
    /// none, each hour or each day: what it is late for takes room and opens
    /// nothing. It may run beside every request and beside another sweep, as
    /// a record is removed only where it is still what was read.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Store`] where the store did not answer. What was
    /// removed by then stays so, and the page may be swept again.
    pub async fn sweep<K, C>(
        &self,
        kv: &K,
        clock: &C,
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Swept, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        C: Clock + ?Sized,
    {
        let page = kv.page(&[self.below().to_owned()], after, size).await;
        let page = page.map_err(|error| stored(&error))?;
        let (mut removed, mut foreign) = (0_usize, 0_usize);
        for key in &page.keys {
            match self.swept(kv, clock, key).await? {
                Some(true) => removed = removed.saturating_add(1),
                Some(false) => {}
                None => foreign = foreign.saturating_add(1),
            }
        }
        Ok(Swept {
            removed,
            foreign,
            next: page.next,
        })
    }

    /// Whether the record at `key` was past its time, and is removed; none
    /// where it is of no kind this crate keeps.
    async fn swept<K, C>(
        &self,
        kv: &K,
        clock: &C,
        key: &[String],
    ) -> Result<Option<bool>, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        C: Clock + ?Sized,
    {
        let [_, kind, named, rest @ ..] = key else {
            return Ok(None);
        };
        let past = |after| whole_second(clock.now()).saturating_sub(whole_seconds(after));
        match kind.as_str() {
            kind::SESSION => {
                let at = past(SWEPT_AFTER);
                // The mark of a session begun again says when it ends itself.
                let removed =
                    removed_where(kv, key, |value| self.over(value, at) || ended(value, at));
                removed.await.map(Some)
            }
            kind::ENROLMENT
            | kind::HALF
            | kind::RESET
            | kind::VERIFY
            | kind::LINK
            | kind::PROVIDER
            | kind::DEVICE
            | kind::PASSKEY => {
                let at = past(SWEPT_AFTER);
                removed_where(kv, key, |value| ended(value, at))
                    .await
                    .map(Some)
            }
            kind::KEY => {
                let at = past(KEY_SWEPT_AFTER);
                removed_where(kv, key, |value| ended(value, at))
                    .await
                    .map(Some)
            }
            kind::KEY_OF => {
                let [hash] = rest else {
                    return Ok(None);
                };
                // A key is kept before it is listed, so one that is listed
                // and not kept is gone.
                let place = Place::new(self.below(), kind::KEY).named(hash);
                let kept = kept::read(kv, &place).await?.is_some();
                removed_where(kv, key, |_| !kept).await.map(Some)
            }
            kind::LIMIT => {
                let [subject] = rest else {
                    return Ok(None);
                };
                // Which rate it is held to says nothing of when it is full.
                let limit = Limit::new(named, Rate::every(SWEPT_AFTER));
                let limiter = Limiter::new(kv, clock, limited::below(self.below()));
                match limiter.sweep_subject(&limit, subject).await {
                    Ok(removed) => Ok(Some(removed)),
                    Err(RecordError::Store(error) | RecordError::Unsettled(error)) => {
                        Err(stored(&error))
                    }
                    // No count, or one that is counted on right now.
                    Err(_) => Ok(Some(false)),
                }
            }
            // Kept for good, as the crate's head says.
            kind::FACTOR | kind::EPOCH => Ok(Some(false)),
            _ => Ok(None),
        }
    }
}

/// Whether the record at `key` was one that `past` says is past its time,
/// and is removed as it was read.
async fn removed_where<K: Kv + Current + ?Sized>(
    kv: &K,
    key: &[String],
    past: impl Fn(&[u8]) -> bool + Send,
) -> Result<bool, SignInRefusal> {
    let Some(Stamped {
        value,
        versionstamp,
    }) = kept::read(kv, key).await?
    else {
        return Ok(false);
    };
    if !past(&value) {
        return Ok(false);
    }
    let removed = kv.delete_if(key, versionstamp).await;
    removed.map_err(|error| stored(&error))
}

/// Whether `value` is a record that ends, and did by the second `at`.
fn ended(value: &[u8], at: i64) -> bool {
    let written = std::str::from_utf8(value).ok();
    written.and_then(Link::ends).is_some_and(|end| end <= at)
}

#[cfg(test)]
mod tests;
