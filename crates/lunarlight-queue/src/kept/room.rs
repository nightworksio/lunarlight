//! The room a store's largest value leaves beside a message, for what is told
//! of it: its instants, its counts, and the reason it is set aside for.
//!
//! A store holds a value of so many bytes, and a message is one value with all
//! that is told of it. One that only just fits as it is sent has no room for
//! the reason it is set aside for, nor for a count that grew by a digit, and a
//! write that is refused is refused at each try after. So a message is sent
//! only where it leaves [`ROOM`], and a reason is cut to what is left.

use lunarlight_clock::Clock;
use lunarlight_store::{Kv, StoreError};

use super::KvQueue;
use super::written::{Row, State};
use crate::message::DeadLetter;
use crate::name::{MessageId, QueueName};
use crate::table::UNREADABLE;
use crate::tries::{Aside, AsideKind};

/// How many bytes of a value are kept free of the message: the longest line
/// told of it, of 109, and a reason of a few hundred characters beside it.
pub(super) const ROOM: usize = 512;

/// Why a message whose next claim its store refuses is set aside.
pub(super) const UNCOUNTED: &str = "its store refused to count another try of it";

impl Row {
    /// Its value, of at most `most` bytes where cutting the reason it was set
    /// aside for makes it so: the end of the reason goes, and no more of it
    /// than is over.
    ///
    /// The reason's credentials were withheld before it was kept, so what is
    /// left of it shows nothing the whole did not, and it is not withheld
    /// again, which could make it longer than what is left.
    pub(super) fn fitted(&self, most: usize) -> Vec<u8> {
        let reason = self.reason();
        let over = self.written().len().saturating_sub(most);
        let end = reason.floor_char_boundary(reason.len().saturating_sub(over));
        self.saying(reason.get(..end).unwrap_or_default())
    }
}

impl<K: Kv, C: Clock> KvQueue<K, C> {
    /// Whether a message whose event is `body` leaves room in a value of the
    /// store for what is told of it.
    pub(super) fn has_room(&self, body: &str) -> bool {
        body.len().saturating_add(ROOM) <= self.kv.most_value()
    }

    /// Why a message that leaves no room is not sent.
    pub(super) fn roomless(&self) -> StoreError {
        let most = self.kv.most_value().saturating_sub(ROOM);
        StoreError::refused(format_args!(
            "the message is larger than the {most} bytes the queue keeps of one in its store"
        ))
    }

    /// Whether the message `id` was sent to `queue` before, and waits, is set
    /// aside, or is remembered as done.
    pub(super) async fn is_known(
        &self,
        queue: &QueueName,
        id: &MessageId,
    ) -> Result<bool, StoreError> {
        Ok(self.held(queue, id).await?.is_some() || self.is_done(queue, id).await?)
    }
}

/// What `value`, kept as the message `id` of `queue`, is listed as among those
/// set aside, and its instant there: none for a message that waits, or is done.
pub(super) fn letter(queue: &QueueName, id: MessageId, value: &[u8]) -> Option<(i64, DeadLetter)> {
    let Some(row) = Row::read(value) else {
        // A value that is no message has no instant, and is told of first: no
        // claim takes it up, and it waits for whoever reads it to let go of it.
        let aside = Aside::new(AsideKind::Unreadable, UNREADABLE);
        return Some((i64::MIN, DeadLetter::new(queue.clone(), id, None, 0, aside)));
    };
    let State::Aside(at, aside) = row.state else {
        return None;
    };
    let letter = DeadLetter::new(queue.clone(), id, Some(row.body), row.attempts, aside);
    Some((at, letter))
}
