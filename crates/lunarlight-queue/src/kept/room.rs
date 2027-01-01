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
use crate::table::{UNREADABLE, later};
use crate::tries::{Aside, AsideKind};

/// How many bytes of a value are kept free of the message: the longest line
/// told of it, of 109, and a reason of a few hundred characters beside it.
pub(super) const ROOM: usize = 512;

/// Why a message whose next claim its store has no room for is listed as one
/// set aside.
const UNCOUNTED: &str = "its store has no room to count another try of it, so no claim takes it";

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

    /// `row` as its next claim counts it, with no body: due again at the end
    /// of the claim's while from this moment on.
    pub(super) fn next(&self, row: &Row) -> Row {
        Row {
            state: State::Waiting(later(self.now(), self.visibility)),
            attempts: row.attempts.saturating_add(1),
            claims: row.claims.saturating_add(1),
            sent_at: row.sent_at,
            body: String::new(),
        }
    }

    /// The instant `row` is due at, where it is due and its next claim is
    /// more than a value of the store holds, so that no claim takes it: one
    /// that was sent with no room beside it, and tried often.
    pub(super) fn stuck_since(&self, row: &Row) -> Option<i64> {
        let State::Waiting(due) = row.state else {
            return None;
        };
        let next = self.next(row).written().len();
        let is_over = next.saturating_add(row.body.len()) > self.kv.most_value();
        (is_over && due <= self.now()).then_some(due)
    }

    /// What `value`, kept as the message `id` of `queue`, is listed as among
    /// those set aside, and its instant there: none for a message that waits
    /// for a claim, or is done.
    pub(super) fn letter(
        &self,
        queue: &QueueName,
        id: MessageId,
        value: &[u8],
    ) -> Option<(i64, DeadLetter)> {
        let Some(row) = Row::read(value) else {
            // A value that is no message has no instant, and is told of first:
            // no claim takes it up, and it waits for whoever reads it to let go
            // of it.
            let aside = Aside::new(AsideKind::Unreadable, UNREADABLE);
            return Some((i64::MIN, DeadLetter::new(queue.clone(), id, None, 0, aside)));
        };
        let stuck = self.stuck_since(&row);
        let Row {
            state,
            attempts,
            body,
            ..
        } = row;
        let (at, aside) = match state {
            State::Aside(at, aside) => (at, aside),
            State::Waiting(_) | State::Done(_) => {
                (stuck?, Aside::new(AsideKind::Unreadable, UNCOUNTED))
            }
        };
        Some((
            at,
            DeadLetter::new(queue.clone(), id, Some(body), attempts, aside),
        ))
    }

    /// Whether `row` waits for whoever reads it: it is set aside, or no claim
    /// takes it.
    pub(super) fn is_aside(&self, row: &Row) -> bool {
        matches!(row.state, State::Aside(..)) || self.stuck_since(row).is_some()
    }
}
